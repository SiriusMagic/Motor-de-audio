//! Bloque `VIDF` de un `.mmpt5`: pista de vídeo GSBV con su índice de cuadros.
//!
//! ```text
//! [cabecera 32 B]  "GSBV" · versión 1 · banderas · ancho u16 · alto u16 · giro u16 (0, 90, 180, 270)
//!                  · cuadros por segundo nominales (num u32 / den u32) · reservado (12 B a cero)
//! [cuadros]        datos de cada cuadro, uno tras otro, en orden de presentación
//! [índice]         por cuadro 24 B: desplazamiento u64 (desde el inicio de la carga) · longitud u32
//!                  · banderas u8 (bit 0: cuadro clave) · 3 B a cero · instante en µs i64
//! [pie 16 B]       "GVIX" · número de cuadros u32 · desplazamiento del índice u64
//! ```
//!
//! El índice va al final para poder escribir el bloque por partes. Un lector desde disco lee la cabecera, el
//! pie y el índice, y luego cada cuadro por su desplazamiento. Todo se comprueba contra el tamaño de la carga.

use super::gsbv::MAX_LADO;

pub const MAGIA: &[u8; 4] = b"GSBV";
pub const MAGIA_INDICE: &[u8; 4] = b"GVIX";
pub const VERSION: u8 = 1;
pub const LARGO_CABECERA: usize = 32;
pub const LARGO_ENTRADA: usize = 24;
pub const LARGO_PIE: usize = 16;
/// Bandera de entrada: cuadro clave (I).
pub const CLAVE: u8 = 1;
/// Cuadros como máximo (unas 13 horas a 60 cuadros por segundo).
pub const MAX_CUADROS: u32 = 3_000_000;

/// Errores al leer un VIDF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorVidf {
    Magia,
    Version(u8),
    Tamaño,
    Pie,
    Indice(&'static str),
}

impl std::fmt::Display for ErrorVidf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorVidf::Magia => write!(f, "no es una pista GSBV"),
            ErrorVidf::Version(v) => write!(f, "versión {v} de GSBV no soportada"),
            ErrorVidf::Tamaño => write!(f, "tamaño de vídeo no válido"),
            ErrorVidf::Pie => write!(f, "pie del índice de vídeo no válido"),
            ErrorVidf::Indice(m) => write!(f, "índice de vídeo no válido: {m}"),
        }
    }
}

impl std::error::Error for ErrorVidf {}

/// Cabecera de la pista.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cabecera {
    pub ancho: u16,
    pub alto: u16,
    pub giro: u16,
    pub fps_num: u32,
    pub fps_den: u32,
}

impl Cabecera {
    pub fn codifica(&self) -> [u8; LARGO_CABECERA] {
        let mut b = [0u8; LARGO_CABECERA];
        b[..4].copy_from_slice(MAGIA);
        b[4] = VERSION;
        b[6..8].copy_from_slice(&self.ancho.to_le_bytes());
        b[8..10].copy_from_slice(&self.alto.to_le_bytes());
        b[10..12].copy_from_slice(&self.giro.to_le_bytes());
        b[12..16].copy_from_slice(&self.fps_num.to_le_bytes());
        b[16..20].copy_from_slice(&self.fps_den.to_le_bytes());
        b
    }

    pub fn lee(b: &[u8]) -> Result<Self, ErrorVidf> {
        if b.len() < LARGO_CABECERA || &b[..4] != MAGIA {
            return Err(ErrorVidf::Magia);
        }
        if b[4] != VERSION {
            return Err(ErrorVidf::Version(b[4]));
        }
        let c = Cabecera {
            ancho: u16::from_le_bytes([b[6], b[7]]),
            alto: u16::from_le_bytes([b[8], b[9]]),
            giro: u16::from_le_bytes([b[10], b[11]]),
            fps_num: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
            fps_den: u32::from_le_bytes([b[16], b[17], b[18], b[19]]),
        };
        let (w, h) = (c.ancho as usize, c.alto as usize);
        if w == 0 || h == 0 || w % 2 != 0 || h % 2 != 0 || w > MAX_LADO || h > MAX_LADO || c.giro % 90 != 0 || c.giro >= 360 {
            return Err(ErrorVidf::Tamaño);
        }
        Ok(c)
    }
}

/// Una entrada del índice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entrada {
    pub desplazamiento: u64,
    pub largo: u32,
    pub clave: bool,
    pub instante_us: i64,
}

/// Pie: cuántos cuadros y dónde está el índice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pie {
    pub cuadros: u32,
    pub indice: u64,
}

impl Pie {
    pub fn codifica(&self) -> [u8; LARGO_PIE] {
        let mut b = [0u8; LARGO_PIE];
        b[..4].copy_from_slice(MAGIA_INDICE);
        b[4..8].copy_from_slice(&self.cuadros.to_le_bytes());
        b[8..16].copy_from_slice(&self.indice.to_le_bytes());
        b
    }

    /// Lee el pie y lo comprueba contra el largo de la carga.
    pub fn lee(b: &[u8], largo_carga: u64) -> Result<Self, ErrorVidf> {
        if b.len() < LARGO_PIE || &b[..4] != MAGIA_INDICE {
            return Err(ErrorVidf::Pie);
        }
        let p = Pie {
            cuadros: u32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            indice: u64::from_le_bytes([b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]]),
        };
        let fin = (p.cuadros as u64)
            .checked_mul(LARGO_ENTRADA as u64)
            .and_then(|l| l.checked_add(p.indice))
            .and_then(|l| l.checked_add(LARGO_PIE as u64));
        if p.cuadros > MAX_CUADROS || p.indice < LARGO_CABECERA as u64 || fin != Some(largo_carga) {
            return Err(ErrorVidf::Pie);
        }
        Ok(p)
    }
}

/// Lee el índice (`pie.cuadros` entradas) y comprueba que cada cuadro cae entre la cabecera y el índice, en
/// orden y sin solaparse, y que los instantes no retroceden.
pub fn lee_indice(b: &[u8], pie: &Pie) -> Result<Vec<Entrada>, ErrorVidf> {
    let n = pie.cuadros as usize;
    if b.len() < n * LARGO_ENTRADA {
        return Err(ErrorVidf::Indice("truncado"));
    }
    let mut v = Vec::with_capacity(n);
    let mut fin_anterior = LARGO_CABECERA as u64;
    let mut instante_anterior = i64::MIN;
    for e in b[..n * LARGO_ENTRADA].chunks_exact(LARGO_ENTRADA) {
        let ent = Entrada {
            desplazamiento: u64::from_le_bytes(e[..8].try_into().unwrap_or([0; 8])),
            largo: u32::from_le_bytes([e[8], e[9], e[10], e[11]]),
            clave: e[12] & CLAVE != 0,
            instante_us: i64::from_le_bytes(e[16..24].try_into().unwrap_or([0; 8])),
        };
        let fin = ent.desplazamiento.checked_add(ent.largo as u64).ok_or(ErrorVidf::Indice("desbordamiento"))?;
        if ent.desplazamiento < fin_anterior || fin > pie.indice {
            return Err(ErrorVidf::Indice("cuadro fuera de su sitio"));
        }
        if ent.instante_us < instante_anterior {
            return Err(ErrorVidf::Indice("instantes que retroceden"));
        }
        if v.is_empty() && !ent.clave {
            return Err(ErrorVidf::Indice("el primer cuadro no es clave"));
        }
        fin_anterior = fin;
        instante_anterior = ent.instante_us;
        v.push(ent);
    }
    Ok(v)
}

/// Pista completa leída de una carga en memoria.
#[derive(Debug, Clone)]
pub struct Vidf<'a> {
    pub cabecera: Cabecera,
    pub indice: Vec<Entrada>,
    carga: &'a [u8],
}

impl<'a> Vidf<'a> {
    pub fn abre(carga: &'a [u8]) -> Result<Self, ErrorVidf> {
        let cabecera = Cabecera::lee(carga)?;
        if carga.len() < LARGO_CABECERA + LARGO_PIE {
            return Err(ErrorVidf::Pie);
        }
        let pie = Pie::lee(&carga[carga.len() - LARGO_PIE..], carga.len() as u64)?;
        let indice = lee_indice(&carga[pie.indice as usize..], &pie)?;
        Ok(Vidf { cabecera, indice, carga })
    }

    /// Datos del cuadro `i`.
    pub fn cuadro(&self, i: usize) -> Option<&'a [u8]> {
        let e = self.indice.get(i)?;
        let ini = e.desplazamiento as usize;
        self.carga.get(ini..ini + e.largo as usize)
    }
}

/// Cuadro clave en o antes del instante dado (para saltar). `None` si el índice está vacío.
pub fn clave_antes(indice: &[Entrada], instante_us: i64) -> Option<usize> {
    let hasta = indice.partition_point(|e| e.instante_us <= instante_us);
    (0..hasta.max(1).min(indice.len())).rev().find(|&i| indice[i].clave)
}

/// Escritor de la carga de un VIDF por partes: da los bytes de la cabecera, de cada cuadro y, al final, del
/// índice y el pie, para pasarlos a [`crate::escritor::Escritor::escribe`].
#[derive(Debug, Default)]
pub struct EscritorVidf {
    pos: u64,
    indice: Vec<u8>,
    cuadros: u32,
    instante_anterior: Option<i64>,
}

impl EscritorVidf {
    /// Empieza la pista y devuelve los bytes de su cabecera.
    pub fn new(cabecera: &Cabecera) -> (Self, [u8; LARGO_CABECERA]) {
        (EscritorVidf { pos: LARGO_CABECERA as u64, ..Default::default() }, cabecera.codifica())
    }

    /// Anota un cuadro cuyos bytes se escriben a continuación. Los instantes que retroceden se igualan al anterior.
    pub fn cuadro(&mut self, largo: usize, clave: bool, instante_us: i64) -> Result<(), ErrorVidf> {
        if self.cuadros >= MAX_CUADROS || largo > u32::MAX as usize {
            return Err(ErrorVidf::Indice("demasiados cuadros o cuadro enorme"));
        }
        if self.cuadros == 0 && !clave {
            return Err(ErrorVidf::Indice("el primer cuadro no es clave"));
        }
        let t = self.instante_anterior.map_or(instante_us, |a| instante_us.max(a));
        self.indice.extend_from_slice(&self.pos.to_le_bytes());
        self.indice.extend_from_slice(&(largo as u32).to_le_bytes());
        self.indice.extend_from_slice(&[if clave { CLAVE } else { 0 }, 0, 0, 0]);
        self.indice.extend_from_slice(&t.to_le_bytes());
        self.pos += largo as u64;
        self.cuadros += 1;
        self.instante_anterior = Some(t);
        Ok(())
    }

    pub fn cuadros(&self) -> u32 {
        self.cuadros
    }

    /// Bytes finales: índice y pie.
    pub fn termina(self) -> Vec<u8> {
        let mut out = self.indice;
        out.extend_from_slice(&Pie { cuadros: self.cuadros, indice: self.pos }.codifica());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cab() -> Cabecera {
        Cabecera { ancho: 64, alto: 48, giro: 90, fps_num: 30000, fps_den: 1001 }
    }

    fn pista(cuadros: &[(&[u8], bool, i64)]) -> Vec<u8> {
        let (mut e, c) = EscritorVidf::new(&cab());
        let mut out = c.to_vec();
        for (d, clave, t) in cuadros {
            e.cuadro(d.len(), *clave, *t).unwrap();
            out.extend_from_slice(d);
        }
        out.extend_from_slice(&e.termina());
        out
    }

    #[test]
    fn ida_y_vuelta_y_salto_a_clave() {
        let carga = pista(&[(b"uno", true, 0), (b"dos!", false, 33_366), (b"", false, 66_733), (b"cuatro", true, 100_100), (b"5", false, 133_466)]);
        let v = Vidf::abre(&carga).unwrap();
        assert_eq!(v.cabecera, cab());
        assert_eq!(v.indice.len(), 5);
        assert_eq!(v.cuadro(1), Some(&b"dos!"[..]));
        assert_eq!(v.cuadro(2), Some(&b""[..]));
        assert_eq!(v.cuadro(4), Some(&b"5"[..]));
        assert_eq!(v.cuadro(5), None);
        assert_eq!(clave_antes(&v.indice, 0), Some(0));
        assert_eq!(clave_antes(&v.indice, 99_000), Some(0));
        assert_eq!(clave_antes(&v.indice, 100_100), Some(3));
        assert_eq!(clave_antes(&v.indice, 10_000_000), Some(3));
        assert_eq!(clave_antes(&v.indice, -5), Some(0));
        assert_eq!(clave_antes(&[], 0), None);
    }

    #[test]
    fn instantes_que_retroceden_se_igualan() {
        let carga = pista(&[(b"a", true, 1000), (b"b", false, 500)]);
        let v = Vidf::abre(&carga).unwrap();
        assert_eq!(v.indice[1].instante_us, 1000);
    }

    #[test]
    fn el_primer_cuadro_debe_ser_clave() {
        let (mut e, _) = EscritorVidf::new(&cab());
        assert!(e.cuadro(3, false, 0).is_err());
    }

    #[test]
    fn cabeceras_malas() {
        let mut c = cab().codifica();
        c[4] = 9;
        assert_eq!(Cabecera::lee(&c), Err(ErrorVidf::Version(9)));
        for (ancho, alto, giro) in [(0, 48, 0), (63, 48, 0), (64, 48, 45), (8192, 48, 0), (64, 48, 360)] {
            let c = Cabecera { ancho, alto, giro, ..cab() }.codifica();
            assert_eq!(Cabecera::lee(&c), Err(ErrorVidf::Tamaño), "{ancho}x{alto} giro {giro}");
        }
        assert_eq!(Cabecera::lee(b"GSB"), Err(ErrorVidf::Magia));
    }

    #[test]
    fn truncada_o_alterada_no_entra_en_panico() {
        let carga = pista(&[(b"uno", true, 0), (b"dos!", false, 10), (b"tres", true, 20)]);
        for n in 0..carga.len() {
            assert!(Vidf::abre(&carga[..n]).is_err(), "truncada a {n}");
        }
        let mut s = 1u32;
        for _ in 0..5000 {
            let mut m = carga.clone();
            for _ in 0..2 {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                let i = s as usize % m.len();
                m[i] ^= 1 << (s % 8);
            }
            if let Ok(v) = Vidf::abre(&m) {
                for i in 0..v.indice.len() {
                    v.cuadro(i).expect("las entradas válidas caen dentro de la carga");
                }
            }
        }
    }
}
