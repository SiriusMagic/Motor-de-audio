//! Vídeo ajeno → `.mmpt5`: el trabajo sucio del convertidor.
//!
//! Quien llama decodifica el vídeo ajeno (en Stone, el decodificador del teléfono, solo durante la conversión) y
//! entrega cada imagen en I420 con su instante. Aquí se gira a su posición de verla, se reduce si hace falta
//! (lado mayor hasta [`MAX_LADO_SALIDA`]) y se codifica con el códec propio GSBV (`mmpt_core::video::gsbv`).
//! El resultado es un `.mmpt5` (perfil vídeo) con los mismos bloques de audio que un `.mmpt2` (HEAD, TRAK, AUDF,
//! SEEK…) más la pista `VIDF`. Todo se escribe por partes: un vídeo largo no tiene que caber en memoria.
//!
//! Un vídeo sin sonido lleva igualmente una pista de silencio (mono, 8 kHz) del largo del vídeo, para que el
//! reproductor tenga reloj y el archivo siga la misma forma.

use std::io::{Seek, Write};

use mmpt_core::escritor::Escritor;
use mmpt_core::gosbi::Pcm;
use mmpt_core::v2::{BLOCK_CRITICAL, PROFILE_VIDEO};
use mmpt_core::video::cuadro::Cuadro;
use mmpt_core::video::gsbv::{self, Ajustes};
use mmpt_core::video::vidf::{Cabecera, EscritorVidf};

use crate::mmpt::{Ficha, PartesAudio};

/// Lado mayor de la salida. Por encima, el vídeo se reduce (el teléfono decodifica GSBV sin ayuda de hardware).
pub const MAX_LADO_SALIDA: usize = 1280;

/// Cómo llega el vídeo ajeno.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fuente {
    /// Tamaño de las imágenes que se entregan (sin girar).
    pub ancho: usize,
    pub alto: usize,
    /// Giro para verlo derecho, en grados y en el sentido de las agujas del reloj (0, 90, 180, 270).
    pub giro: u32,
    /// Cuadros por segundo nominales (num / den).
    pub fps_num: u32,
    pub fps_den: u32,
}

/// Tamaño de salida: girado, reducido para que el lado mayor no pase de `max`, y par.
pub fn tamaño_salida(ancho: usize, alto: usize, giro: u32, max: usize) -> (usize, usize) {
    let (w, h) = if giro % 180 == 90 { (alto, ancho) } else { (ancho, alto) };
    let mayor = w.max(h).max(1);
    let (w, h) = if mayor > max { (w * max / mayor, h * max / mayor) } else { (w, h) };
    ((w & !1).max(2), (h & !1).max(2))
}

/// Gira 90/180/270 grados (sentido horario) un plano compacto de `w`x`h`. Devuelve el plano y su tamaño.
fn gira(p: &[u8], w: usize, h: usize, giro: u32) -> (Vec<u8>, usize, usize) {
    match giro {
        90 => {
            let mut o = vec![0u8; w * h];
            for y in 0..h {
                for x in 0..w {
                    o[x * h + (h - 1 - y)] = p[y * w + x];
                }
            }
            (o, h, w)
        }
        180 => {
            let mut o = p[..w * h].to_vec();
            o.reverse();
            (o, w, h)
        }
        270 => {
            let mut o = vec![0u8; w * h];
            for y in 0..h {
                for x in 0..w {
                    o[(w - 1 - x) * h + y] = p[y * w + x];
                }
            }
            (o, h, w)
        }
        _ => (p[..w * h].to_vec(), w, h),
    }
}

/// Reduce un plano: primero a la mitad (promedio de 2x2) mientras sobre el doble, luego bilineal hasta el tamaño final.
fn escala(mut p: Vec<u8>, mut w: usize, mut h: usize, ow: usize, oh: usize) -> Vec<u8> {
    while w >= ow * 2 && h >= oh * 2 && w >= 2 && h >= 2 {
        let (nw, nh) = (w / 2, h / 2);
        let mut o = vec![0u8; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let i = 2 * y * w + 2 * x;
                let s = p[i] as u32 + p[i + 1] as u32 + p[i + w] as u32 + p[i + w + 1] as u32;
                o[y * nw + x] = ((s + 2) / 4) as u8;
            }
        }
        (p, w, h) = (o, nw, nh);
    }
    if (w, h) == (ow, oh) {
        return p;
    }
    // Bilineal con 8 bits de fracción, muestreando en los centros de los píxeles.
    let mut o = vec![0u8; ow * oh];
    let fx = |x: usize| ((((2 * x + 1) * w * 256) / (2 * ow)) as i64 - 128).max(0) as usize;
    let fy = |y: usize| ((((2 * y + 1) * h * 256) / (2 * oh)) as i64 - 128).max(0) as usize;
    for y in 0..oh {
        let sy = fy(y);
        let (y0, wy) = ((sy >> 8).min(h - 1), (sy & 255) as u32);
        let y1 = (y0 + 1).min(h - 1);
        for x in 0..ow {
            let sx = fx(x);
            let (x0, wx) = ((sx >> 8).min(w - 1), (sx & 255) as u32);
            let x1 = (x0 + 1).min(w - 1);
            let a = p[y0 * w + x0] as u32 * (256 - wx) + p[y0 * w + x1] as u32 * wx;
            let b = p[y1 * w + x0] as u32 * (256 - wx) + p[y1 * w + x1] as u32 * wx;
            o[y * ow + x] = ((a * (256 - wy) + b * wy + 32768) >> 16) as u8;
        }
    }
    o
}

/// Imagen I420 compacta de la fuente → cuadro girado y escalado al tamaño de salida.
pub fn prepara(i420: &[u8], fuente: &Fuente, salida: (usize, usize)) -> Option<Cuadro> {
    let (w, h) = (fuente.ancho, fuente.alto);
    if w == 0 || h == 0 || w % 2 != 0 || h % 2 != 0 || i420.len() < w * h * 3 / 2 {
        return None;
    }
    let (cw, ch) = (w / 2, h / 2);
    let (ow, oh) = salida;
    let mut out = Vec::with_capacity(ow * oh * 3 / 2);
    for (inicio, pw, ph, sw, sh) in [(0, w, h, ow, oh), (w * h, cw, ch, ow / 2, oh / 2), (w * h + cw * ch, cw, ch, ow / 2, oh / 2)] {
        let (g, gw, gh) = gira(&i420[inicio..inicio + pw * ph], pw, ph, fuente.giro);
        out.extend_from_slice(&escala(g, gw, gh, sw, sh));
    }
    Cuadro::desde_i420(ow, oh, &out)
}

/// Silencio mono a 8 kHz de `ms` milisegundos (pista de reloj para vídeos sin sonido).
pub fn silencio(ms: u64) -> Pcm {
    let n = (ms.min(48 * 3_600_000) * 8).max(1) as usize;
    Pcm { sample_rate: 8000, channels: 1, bits: 16, samples: vec![0; n] }
}

/// Escribe un `.mmpt5` por partes.
pub struct EscritorMmpt5<W: Write + Seek> {
    esc: Escritor<W>,
    vidf: EscritorVidf,
    cod: gsbv::Codificador,
    fuente: Fuente,
    salida: (usize, usize),
}

impl<W: Write + Seek> EscritorMmpt5<W> {
    /// Escribe el audio y la ficha, y abre la pista de vídeo.
    pub fn empieza(w: W, pcm: &Pcm, ficha: &Ficha, fuente: Fuente, ajustes: Ajustes) -> Result<Self, String> {
        if fuente.ancho == 0 || fuente.alto == 0 || fuente.ancho % 2 != 0 || fuente.alto % 2 != 0 || fuente.giro % 90 != 0 {
            return Err(format!("tamaño de vídeo no admitido: {}x{} girado {}", fuente.ancho, fuente.alto, fuente.giro));
        }
        let salida = tamaño_salida(fuente.ancho, fuente.alto, fuente.giro % 360, MAX_LADO_SALIDA);
        let cod = gsbv::Codificador::new(salida.0, salida.1, ajustes).map_err(|e| e.to_string())?;
        let partes = PartesAudio::de(pcm, ficha)?;
        let io = |e: std::io::Error| format!("no se pudo escribir: {e}");
        let mut esc = Escritor::new(w, PROFILE_VIDEO).map_err(io)?;
        for b in partes.bloques() {
            esc.bloque(&b).map_err(io)?;
        }
        let cabecera = Cabecera {
            ancho: salida.0 as u16,
            alto: salida.1 as u16,
            giro: 0,
            fps_num: fuente.fps_num.max(1),
            fps_den: fuente.fps_den.max(1),
        };
        let (vidf, bytes) = EscritorVidf::new(&cabecera);
        esc.abre(*b"VIDF", BLOCK_CRITICAL, 1).map_err(io)?;
        esc.escribe(&bytes).map_err(io)?;
        Ok(EscritorMmpt5 { esc, vidf, cod, fuente: Fuente { giro: fuente.giro % 360, ..fuente }, salida })
    }

    /// Tamaño del vídeo que se escribe.
    pub fn tamaño(&self) -> (usize, usize) {
        self.salida
    }

    /// Cuadros escritos.
    pub fn cuadros(&self) -> u32 {
        self.vidf.cuadros()
    }

    /// Codifica y escribe una imagen I420 compacta de la fuente, con su instante en µs (orden de presentación).
    pub fn cuadro(&mut self, i420: &[u8], instante_us: i64) -> Result<(), String> {
        let c = prepara(i420, &self.fuente, self.salida).ok_or("imagen de vídeo con tamaño inesperado")?;
        self.cuadro_listo(&c, instante_us)
    }

    /// Igual que [`EscritorMmpt5::cuadro`] con un cuadro ya del tamaño de salida.
    pub fn cuadro_listo(&mut self, c: &Cuadro, instante_us: i64) -> Result<(), String> {
        let (bytes, clave) = self.cod.codifica(c, self.vidf.cuadros() == 0).map_err(|e| e.to_string())?;
        self.vidf.cuadro(bytes.len(), clave, instante_us.max(0)).map_err(|e| e.to_string())?;
        self.esc.escribe(&bytes).map_err(|e| format!("no se pudo escribir: {e}"))
    }

    /// Cierra la pista y el archivo. Falla si no se escribió ningún cuadro.
    pub fn termina(mut self) -> Result<W, String> {
        if self.vidf.cuadros() == 0 {
            return Err("el vídeo no tiene ninguna imagen".into());
        }
        let io = |e: std::io::Error| format!("no se pudo escribir: {e}");
        let cola = self.vidf.termina();
        self.esc.escribe(&cola).map_err(io)?;
        self.esc.cierra().map_err(io)?;
        self.esc.termina().map_err(io)
    }
}

/// Ajustes del códec para una fuente: un cuadro clave cada dos segundos, y `qp` según el tamaño de salida.
pub fn ajustes_para(fuente: &Fuente) -> Ajustes {
    let fps = (fuente.fps_num.max(1) as f64 / fuente.fps_den.max(1) as f64).clamp(1.0, 240.0);
    Ajustes { qp: 26, gop: (fps * 2.0).round() as u32 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamaños_de_salida() {
        assert_eq!(tamaño_salida(1920, 1080, 0, 1280), (1280, 720));
        assert_eq!(tamaño_salida(1920, 1080, 90, 1280), (720, 1280));
        assert_eq!(tamaño_salida(640, 360, 0, 1280), (640, 360));
        assert_eq!(tamaño_salida(1918, 1078, 0, 1280), (1280, 718));
        assert_eq!(tamaño_salida(2, 4000, 0, 1280), (2, 1280));
    }

    #[test]
    fn girar_y_volver() {
        let p: Vec<u8> = (0..12).collect(); // 4x3
        let (g, w, h) = gira(&p, 4, 3, 90);
        assert_eq!((w, h), (3, 4));
        // La esquina de abajo a la izquierda pasa arriba a la izquierda.
        assert_eq!(g[0], p[8]);
        let (g2, w2, h2) = gira(&g, w, h, 270);
        assert_eq!((g2, w2, h2), (p.clone(), 4, 3));
        assert_eq!(gira(&p, 4, 3, 180).0, p.iter().rev().copied().collect::<Vec<_>>());
    }

    #[test]
    fn escalar_un_plano_liso_lo_deja_liso() {
        let p = vec![77u8; 1920 * 1080];
        let o = escala(p, 1920, 1080, 1280, 720);
        assert_eq!(o.len(), 1280 * 720);
        assert!(o.iter().all(|&v| v == 77));
        let d = escala(vec![10u8; 64 * 64], 64, 64, 16, 16);
        assert!(d.iter().all(|&v| v == 10));
    }

    #[test]
    fn preparar_rechaza_imagenes_cortas() {
        let f = Fuente { ancho: 64, alto: 32, giro: 0, fps_num: 30, fps_den: 1 };
        assert!(prepara(&[0; 10], &f, (64, 32)).is_none());
        let c = prepara(&vec![50; 64 * 32 * 3 / 2], &f, (64, 32)).unwrap();
        assert_eq!((c.ancho, c.alto), (64, 32));
        let g = Fuente { giro: 90, ..f };
        let c = prepara(&vec![50; 64 * 32 * 3 / 2], &g, tamaño_salida(64, 32, 90, 1280)).unwrap();
        assert_eq!((c.ancho, c.alto), (32, 64));
    }
}
