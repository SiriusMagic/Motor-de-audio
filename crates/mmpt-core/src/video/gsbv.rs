//! GSBV: códec de vídeo propio de los `.mmpt5` (versión 1).
//!
//! Diseño (escrito desde cero; ver `FUTURO.md` §2.2):
//!
//! - YUV 4:2:0 de 8 bits. Macrobloques de 16x16 (cuatro bloques 8x8 de luma y uno de cada croma).
//! - Cuadros **I** (solo predicción intra) y **P** (cada macrobloque se predice del cuadro anterior con un
//!   vector de movimiento a medio píxel en luma y a cuarto de píxel en croma, interpolación bilineal; o es
//!   intra; o se salta: vector predicho y sin residuo).
//! - Intra: un modo por macrobloque (DC, vertical u horizontal) que se aplica a luma (16x16) y croma (8x8).
//! - Residuo: DCT 8x8 con inversa entera exacta, cuantización escalar con peso por frecuencia
//!   ([`super::transformada`]).
//! - Entropía: codificación aritmética binaria adaptativa ([`super::rango`]); los contextos empiezan de nuevo
//!   en cada cuadro.
//! - Filtro de bloques dentro del bucle: suaviza los bordes 8x8 donde hubo residuo, intra o vectores
//!   distintos. Solo ahí, para que las zonas quietas no se emborronen cuadro tras cuadro.
//!
//! Cuadro codificado: `tipo (0 = I, 1 = P) · qp · datos aritméticos`.
//!
//! El decodificador nunca entra en pánico con datos dañados: todo valor leído se acota. Un cuadro P sin
//! cuadro anterior es un error (tras saltar, se empieza en un cuadro I).

use super::cuadro::{a16, Cuadro, Plano};
use super::rango::{Codificador as Rc, Ctx, Decodificador as Rd, Golomb};
use super::transformada::{cuantiza, decuantiza, directa, inversa, paso16, MAX_QP, ZIGZAG};

/// Tipo de cuadro: intra.
pub const TIPO_I: u8 = 0;
/// Tipo de cuadro: predicho del anterior.
pub const TIPO_P: u8 = 1;
/// Lado máximo admitido (en píxeles).
pub const MAX_LADO: usize = 4096;
/// Búsqueda de movimiento: hasta 32 píxeles en cada eje.
const RADIO: i32 = 32;
/// Límite del vector decodificado (en medios píxeles).
const MAX_MV: i32 = 4096;

/// Errores del códec.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorVideo {
    /// Tamaño cero, impar o mayor que [`MAX_LADO`].
    Tamaño,
    /// Cuadro vacío, con tipo o `qp` no válidos.
    Cabecera,
    /// Cuadro P sin cuadro anterior.
    SinReferencia,
    /// Los datos se acabaron antes de tiempo.
    Truncado,
}

impl std::fmt::Display for ErrorVideo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            ErrorVideo::Tamaño => "tamaño de vídeo no válido",
            ErrorVideo::Cabecera => "cabecera de cuadro no válida",
            ErrorVideo::SinReferencia => "cuadro P sin cuadro anterior",
            ErrorVideo::Truncado => "cuadro truncado",
        })
    }
}

impl std::error::Error for ErrorVideo {}

fn comprueba_tamaño(ancho: usize, alto: usize) -> Result<(), ErrorVideo> {
    if ancho == 0 || alto == 0 || ancho % 2 != 0 || alto % 2 != 0 || ancho > MAX_LADO || alto > MAX_LADO {
        Err(ErrorVideo::Tamaño)
    } else {
        Ok(())
    }
}

// ---------------------------------------------------------------------------------------------------------
// Sintaxis común

/// Contextos de los coeficientes de una clase de bloque.
struct CtxCoef {
    ultimo: [Ctx; 64],
    sig: [Ctx; 64],
    mayor1: [Ctx; 16],
    resto: Golomb<12>,
}

impl CtxCoef {
    fn new() -> Self {
        CtxCoef { ultimo: [Ctx::default(); 64], sig: [Ctx::default(); 64], mayor1: [Ctx::default(); 16], resto: Golomb::default() }
    }
}

/// Todos los contextos de un cuadro.
struct Contextos {
    salto: [Ctx; 3],
    intra: [Ctx; 3],
    modo: [Ctx; 2],
    cbp: [Ctx; 12],
    mv_cero: [Ctx; 2],
    mv: [Golomb<10>; 2],
    /// Clases: luma intra, luma inter, croma intra, croma inter.
    coef: [CtxCoef; 4],
}

impl Contextos {
    fn new() -> Self {
        Contextos {
            salto: [Ctx::default(); 3],
            intra: [Ctx::default(); 3],
            modo: [Ctx::default(); 2],
            cbp: [Ctx::default(); 12],
            mv_cero: [Ctx::default(); 2],
            mv: [Golomb::default(), Golomb::default()],
            coef: std::array::from_fn(|_| CtxCoef::new()),
        }
    }
}

fn clase(croma: bool, intra: bool) -> usize {
    (croma as usize) * 2 + (!intra) as usize
}

/// Lo que se recuerda de cada macrobloque (vecinos y filtro).
#[derive(Clone, Copy, Default, Debug)]
struct InfoMb {
    intra: bool,
    salto: bool,
    mv: (i32, i32),
    cbp: u8,
}

/// Vector predicho: mediana de izquierda, arriba y arriba-derecha (o arriba-izquierda). En la primera fila,
/// el de la izquierda.
fn mv_predicho(info: &[InfoMb], mbw: usize, mx: usize, my: usize) -> (i32, i32) {
    let mv = |x: usize, y: usize| {
        let i = info[y * mbw + x];
        if i.intra {
            (0, 0)
        } else {
            i.mv
        }
    };
    let a = if mx > 0 { mv(mx - 1, my) } else { (0, 0) };
    if my == 0 {
        return a;
    }
    let b = mv(mx, my - 1);
    let c = if mx + 1 < mbw {
        mv(mx + 1, my - 1)
    } else if mx > 0 {
        mv(mx - 1, my - 1)
    } else {
        (0, 0)
    };
    (mediana(a.0, b.0, c.0), mediana(a.1, b.1, c.1))
}

fn mediana(a: i32, b: i32, c: i32) -> i32 {
    a.max(b).min(a.min(b).max(c))
}

/// Contexto del salto: cuántos vecinos (izquierda, arriba) se saltaron.
fn ctx_salto(info: &[InfoMb], mbw: usize, mx: usize, my: usize) -> usize {
    (mx > 0 && info[my * mbw + mx - 1].salto) as usize + (my > 0 && info[(my - 1) * mbw + mx].salto) as usize
}

/// Predicción intra de un bloque cuadrado de lado `tam` en (x0, y0) del plano `p`.
fn pred_intra(p: &Plano, x0: usize, y0: usize, tam: usize, modo: u8, out: &mut [u8]) {
    let (arriba, izq) = (y0 > 0, x0 > 0);
    let modo = match modo {
        1 if arriba => 1,
        2 if izq => 2,
        _ => 0,
    };
    match modo {
        1 => {
            let i = p.indice(x0 as isize, y0 as isize - 1);
            for fila in out.chunks_exact_mut(tam) {
                fila.copy_from_slice(&p.datos[i..i + tam]);
            }
        }
        2 => {
            for (y, fila) in out.chunks_exact_mut(tam).enumerate() {
                fila.fill(p.datos[p.indice(x0 as isize - 1, (y0 + y) as isize)]);
            }
        }
        _ => {
            let (mut s, mut n) = (0u32, 0u32);
            if arriba {
                let i = p.indice(x0 as isize, y0 as isize - 1);
                s += p.datos[i..i + tam].iter().map(|&v| v as u32).sum::<u32>();
                n += tam as u32;
            }
            if izq {
                for y in 0..tam {
                    s += p.datos[p.indice(x0 as isize - 1, (y0 + y) as isize)] as u32;
                }
                n += tam as u32;
            }
            out.fill(if n == 0 { 128 } else { ((s + n / 2) / n) as u8 });
        }
    }
}

/// Predicción con movimiento: bloque de lado `tam` en (x0, y0) desplazado `mv` en unidades de `1/2^frac`
/// píxel, con interpolación bilineal. La posición se acota al borde del plano.
fn pred_mc(p: &Plano, x0: usize, y0: usize, mv: (i32, i32), frac: u32, tam: usize, out: &mut [u8]) {
    let f = 1i32 << frac;
    let b = p.borde as isize;
    let ix = (x0 as isize + (mv.0 >> frac) as isize).clamp(-b, (p.ancho + p.borde - tam - 1) as isize);
    let iy = (y0 as isize + (mv.1 >> frac) as isize).clamp(-b, (p.alto + p.borde - tam - 1) as isize);
    let (fx, fy) = (mv.0 & (f - 1), mv.1 & (f - 1));
    let d = &p.datos;
    if fx == 0 && fy == 0 {
        for (y, fila) in out.chunks_exact_mut(tam).enumerate() {
            let i = p.indice(ix, iy + y as isize);
            fila.copy_from_slice(&d[i..i + tam]);
        }
        return;
    }
    let (wa, wb, wc, wd) = ((f - fx) * (f - fy), fx * (f - fy), (f - fx) * fy, fx * fy);
    let (redondeo, corre) = (f * f / 2, 2 * frac);
    for (y, fila) in out.chunks_exact_mut(tam).enumerate() {
        let r0 = p.indice(ix, iy + y as isize);
        let r1 = r0 + p.paso;
        for (x, o) in fila.iter_mut().enumerate() {
            let v = d[r0 + x] as i32 * wa
                + d[r0 + x + 1] as i32 * wb
                + d[r1 + x] as i32 * wc
                + d[r1 + x + 1] as i32 * wd;
            *o = ((v + redondeo) >> corre) as u8;
        }
    }
}

/// Suma la inversa de `niveles` (orden natural) a la predicción de 8x8 y escribe en el plano.
fn reconstruye(p: &mut Plano, x0: usize, y0: usize, pred: &[u8], paso_pred: usize, niveles: Option<&[i32; 64]>, paso: i32, intra: bool) {
    let mut res = [0i32; 64];
    if let Some(n) = niveles {
        let coef: [i32; 64] = std::array::from_fn(|i| if n[i] == 0 { 0 } else { decuantiza(n[i], i, paso, intra) });
        inversa(&coef, &mut res);
    }
    for y in 0..8 {
        let i = p.indice(x0 as isize, (y0 + y) as isize);
        for x in 0..8 {
            let v = pred[y * paso_pred + x] as i32 + res[y * 8 + x];
            p.datos[i + x] = v.clamp(0, 255) as u8;
        }
    }
}

/// Posición (x, y) dentro del macrobloque de cada bloque 8x8 de luma.
const BLOQUES_LUMA: [(usize, usize); 4] = [(0, 0), (8, 0), (0, 8), (8, 8)];

// ---------------------------------------------------------------------------------------------------------
// Filtro de bloques

fn umbrales(qp: u8) -> Option<(i32, i32, i32)> {
    let s = paso16(qp);
    let alfa = (s / 8).min(64);
    if alfa < 4 {
        return None;
    }
    Some((alfa, (s / 32 + 1).min(18), (s / 64 + 1).min(12)))
}

#[inline]
fn filtra_par(d: &mut [u8], p1: usize, p0: usize, q0: usize, q1: usize, (alfa, beta, tc): (i32, i32, i32)) {
    let (a1, a0, b0, b1) = (d[p1] as i32, d[p0] as i32, d[q0] as i32, d[q1] as i32);
    if (a0 - b0).abs() < alfa && (a1 - a0).abs() < beta && (b1 - b0).abs() < beta {
        let delta = (((b0 - a0) * 4 + (a1 - b1) + 4) >> 3).clamp(-tc, tc);
        d[p0] = (a0 + delta).clamp(0, 255) as u8;
        d[q0] = (b0 - delta).clamp(0, 255) as u8;
    }
}

/// Filtra los bordes de un plano con bloques de 8x8. `activo(bx, by)` dice si el bloque tuvo residuo o es
/// intra; `mismo(a, b)` si dos bloques vecinos comparten vector.
fn filtra_plano(p: &mut Plano, u: (i32, i32, i32), activo: impl Fn(usize, usize) -> bool, mismo: impl Fn((usize, usize), (usize, usize)) -> bool) {
    let (bw, bh) = (p.ancho / 8, p.alto / 8);
    for by in 0..bh {
        for bx in 1..bw {
            if !(activo(bx - 1, by) || activo(bx, by) || !mismo((bx - 1, by), (bx, by))) {
                continue;
            }
            for y in 0..8 {
                let i = p.indice((bx * 8) as isize, (by * 8 + y) as isize);
                filtra_par(&mut p.datos, i - 2, i - 1, i, i + 1, u);
            }
        }
    }
    let paso = p.paso;
    for by in 1..bh {
        for bx in 0..bw {
            if !(activo(bx, by - 1) || activo(bx, by) || !mismo((bx, by - 1), (bx, by))) {
                continue;
            }
            for x in 0..8 {
                let i = p.indice((bx * 8 + x) as isize, (by * 8) as isize);
                filtra_par(&mut p.datos, i - 2 * paso, i - paso, i, i + paso, u);
            }
        }
    }
}

fn filtra_cuadro(c: &mut Cuadro, info: &[InfoMb], mbw: usize, qp: u8) {
    let Some(u) = umbrales(qp) else { return };
    let mb = |x: usize, y: usize| info[y * mbw + x];
    filtra_plano(
        &mut c.y,
        u,
        |bx, by| {
            let m = mb(bx / 2, by / 2);
            m.intra || m.cbp & (1 << ((bx % 2) + 2 * (by % 2))) != 0
        },
        |a, b| mb(a.0 / 2, a.1 / 2).mv == mb(b.0 / 2, b.1 / 2).mv,
    );
    for (plano, bit) in [(&mut c.u, 4u8), (&mut c.v, 5u8)] {
        filtra_plano(
            plano,
            u,
            |bx, by| {
                let m = mb(bx, by);
                m.intra || m.cbp & (1 << bit) != 0
            },
            |a, b| mb(a.0, a.1).mv == mb(b.0, b.1).mv,
        );
    }
}

// ---------------------------------------------------------------------------------------------------------
// Decodificador

/// Decodificador de GSBV.
pub struct Decodificador {
    ancho: usize,
    alto: usize,
    actual: Cuadro,
    referencia: Cuadro,
    hay_referencia: bool,
    info: Vec<InfoMb>,
}

impl Decodificador {
    /// Decodificador para un vídeo de ese tamaño visible.
    pub fn new(ancho: usize, alto: usize) -> Result<Self, ErrorVideo> {
        comprueba_tamaño(ancho, alto)?;
        let mbs = (a16(ancho) / 16) * (a16(alto) / 16);
        Ok(Decodificador {
            ancho,
            alto,
            actual: Cuadro::new(ancho, alto),
            referencia: Cuadro::new(ancho, alto),
            hay_referencia: false,
            info: vec![InfoMb::default(); mbs],
        })
    }

    /// Olvida el cuadro anterior (tras un salto): el siguiente debe ser I.
    pub fn reinicia(&mut self) {
        self.hay_referencia = false;
    }

    /// Último cuadro decodificado.
    pub fn cuadro(&self) -> Option<&Cuadro> {
        self.hay_referencia.then_some(&self.referencia)
    }

    /// Decodifica un cuadro y devuelve la imagen resultante.
    pub fn decodifica(&mut self, datos: &[u8]) -> Result<&Cuadro, ErrorVideo> {
        let (&tipo, resto) = datos.split_first().ok_or(ErrorVideo::Cabecera)?;
        let (&qp, cuerpo) = resto.split_first().ok_or(ErrorVideo::Cabecera)?;
        if tipo > TIPO_P || qp > MAX_QP {
            return Err(ErrorVideo::Cabecera);
        }
        if tipo == TIPO_P && !self.hay_referencia {
            return Err(ErrorVideo::SinReferencia);
        }
        let mut rd = Rd::new(cuerpo);
        let mut k = Contextos::new();
        let paso = paso16(qp);
        let mbw = a16(self.ancho) / 16;
        let mbh = a16(self.alto) / 16;
        let mut pred_y = [0u8; 256];
        let mut pred_c = [[0u8; 64]; 2];
        let mut niveles = [[0i32; 64]; 6];
        for my in 0..mbh {
            for mx in 0..mbw {
                let (x0, y0) = (mx * 16, my * 16);
                let mut m = InfoMb::default();
                let mut intra = tipo == TIPO_I;
                if tipo == TIPO_P {
                    let pmv = mv_predicho(&self.info, mbw, mx, my);
                    if rd.bit(&mut k.salto[ctx_salto(&self.info, mbw, mx, my)]) {
                        m.salto = true;
                        m.mv = pmv;
                    } else {
                        intra = rd.bit(&mut k.intra[0]);
                        if !intra {
                            let mut mv = [0i32; 2];
                            for (c, v) in mv.iter_mut().enumerate() {
                                if rd.bit(&mut k.mv_cero[c]) {
                                    let mag = k.mv[c].decodifica(&mut rd).min(MAX_MV as u32) as i32 + 1;
                                    *v = if rd.directos(1) == 1 { -mag } else { mag };
                                }
                            }
                            m.mv = ((pmv.0 + mv[0]).clamp(-MAX_MV, MAX_MV), (pmv.1 + mv[1]).clamp(-MAX_MV, MAX_MV));
                        }
                    }
                }
                m.intra = intra;
                let mut modo = 0u8;
                if intra {
                    modo = if !rd.bit(&mut k.modo[0]) { 0 } else if !rd.bit(&mut k.modo[1]) { 1 } else { 2 };
                }
                if !m.salto {
                    for b in 0..6 {
                        if rd.bit(&mut k.cbp[b * 2 + intra as usize]) {
                            m.cbp |= 1 << b;
                        }
                    }
                    for (b, n) in niveles.iter_mut().enumerate() {
                        if m.cbp & (1 << b) != 0 {
                            lee_coef(&mut rd, &mut k.coef[clase(b >= 4, intra)], n);
                        }
                    }
                }
                // Predicción y reconstrucción.
                let a = &mut self.actual;
                if intra {
                    pred_intra(&a.y, x0, y0, 16, modo, &mut pred_y);
                    pred_intra(&a.u, x0 / 2, y0 / 2, 8, modo, &mut pred_c[0]);
                    pred_intra(&a.v, x0 / 2, y0 / 2, 8, modo, &mut pred_c[1]);
                } else {
                    let r = &self.referencia;
                    pred_mc(&r.y, x0, y0, m.mv, 1, 16, &mut pred_y);
                    pred_mc(&r.u, x0 / 2, y0 / 2, m.mv, 2, 8, &mut pred_c[0]);
                    pred_mc(&r.v, x0 / 2, y0 / 2, m.mv, 2, 8, &mut pred_c[1]);
                }
                for (b, &(bx, by)) in BLOQUES_LUMA.iter().enumerate() {
                    let n = (m.cbp & (1 << b) != 0).then_some(&niveles[b]);
                    reconstruye(&mut a.y, x0 + bx, y0 + by, &pred_y[by * 16 + bx..], 16, n, paso, intra);
                }
                for (c, plano) in [&mut a.u, &mut a.v].into_iter().enumerate() {
                    let n = (m.cbp & (1 << (4 + c)) != 0).then_some(&niveles[4 + c]);
                    reconstruye(plano, x0 / 2, y0 / 2, &pred_c[c], 8, n, paso, intra);
                }
                self.info[my * mbw + mx] = m;
            }
        }
        if rd.agotado() {
            return Err(ErrorVideo::Truncado);
        }
        filtra_cuadro(&mut self.actual, &self.info, mbw, qp);
        self.actual.extiende_bordes();
        std::mem::swap(&mut self.actual, &mut self.referencia);
        self.hay_referencia = true;
        Ok(&self.referencia)
    }
}

fn lee_coef(rd: &mut Rd, k: &mut CtxCoef, niveles: &mut [i32; 64]) {
    niveles.fill(0);
    let mut nodo = 1usize;
    for _ in 0..6 {
        let b = rd.bit(&mut k.ultimo[nodo]);
        nodo = nodo * 2 + b as usize;
    }
    let ultimo = nodo - 64;
    for i in (0..=ultimo).rev() {
        if i < ultimo && !rd.bit(&mut k.sig[i]) {
            continue;
        }
        let mut a = 1u32;
        if rd.bit(&mut k.mayor1[i / 4]) {
            a = k.resto.decodifica(rd).min(4093) + 2;
        }
        let v = if rd.directos(1) == 1 { -(a as i32) } else { a as i32 };
        niveles[ZIGZAG[i] as usize] = v;
    }
}

fn escribe_coef(rc: &mut Rc, k: &mut CtxCoef, niveles: &[i32; 64]) {
    let z: [i32; 64] = std::array::from_fn(|i| niveles[ZIGZAG[i] as usize]);
    let ultimo = (0..64).rev().find(|&i| z[i] != 0).unwrap_or(0);
    let mut nodo = 1usize;
    for b in (0..6).rev() {
        let bit = (ultimo >> b) & 1 == 1;
        rc.bit(&mut k.ultimo[nodo], bit);
        nodo = nodo * 2 + bit as usize;
    }
    for i in (0..=ultimo).rev() {
        let v = z[i];
        if i < ultimo {
            rc.bit(&mut k.sig[i], v != 0);
            if v == 0 {
                continue;
            }
        }
        let a = v.unsigned_abs().max(1);
        rc.bit(&mut k.mayor1[i / 4], a > 1);
        if a > 1 {
            k.resto.codifica(rc, a - 2);
        }
        rc.directos((v < 0) as u32, 1);
    }
}

// ---------------------------------------------------------------------------------------------------------
// Codificador

/// Ajustes del codificador.
#[derive(Clone, Copy, Debug)]
pub struct Ajustes {
    /// Cuantización: 0 (casi sin pérdida) a 51. 24–28 es un buen punto para el teléfono.
    pub qp: u8,
    /// Un cuadro I cada tantos cuadros (para poder saltar). Mínimo 1.
    pub gop: u32,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes { qp: 26, gop: 60 }
    }
}

/// Codificador de GSBV.
pub struct Codificador {
    ancho: usize,
    alto: usize,
    ajustes: Ajustes,
    rec: Cuadro,
    referencia: Cuadro,
    hay_referencia: bool,
    info: Vec<InfoMb>,
    desde_i: u32,
}

/// Bloques de un macrobloque ya decididos: niveles y predicciones.
struct Mb {
    info: InfoMb,
    modo: u8,
    niveles: [[i32; 64]; 6],
    pred_y: [u8; 256],
    pred_c: [[u8; 64]; 2],
}

impl Codificador {
    pub fn new(ancho: usize, alto: usize, ajustes: Ajustes) -> Result<Self, ErrorVideo> {
        comprueba_tamaño(ancho, alto)?;
        let mbs = (a16(ancho) / 16) * (a16(alto) / 16);
        Ok(Codificador {
            ancho,
            alto,
            ajustes: Ajustes { qp: ajustes.qp.min(MAX_QP), gop: ajustes.gop.max(1) },
            rec: Cuadro::new(ancho, alto),
            referencia: Cuadro::new(ancho, alto),
            hay_referencia: false,
            info: vec![InfoMb::default(); mbs],
            desde_i: 0,
        })
    }

    /// Imagen reconstruida del último cuadro (la misma que verá el decodificador).
    pub fn reconstruido(&self) -> Option<&Cuadro> {
        self.hay_referencia.then_some(&self.referencia)
    }

    /// Codifica un cuadro del mismo tamaño. Devuelve los bytes y si es cuadro clave (I).
    pub fn codifica(&mut self, fuente: &Cuadro, forzar_i: bool) -> Result<(Vec<u8>, bool), ErrorVideo> {
        if fuente.ancho != self.ancho || fuente.alto != self.alto {
            return Err(ErrorVideo::Tamaño);
        }
        let tipo = if !self.hay_referencia || forzar_i || self.desde_i >= self.ajustes.gop { TIPO_I } else { TIPO_P };
        self.desde_i = if tipo == TIPO_I { 1 } else { self.desde_i + 1 };
        let qp = self.ajustes.qp;
        let paso = paso16(qp);
        let lambda = (paso / 64).max(1);
        let mbw = a16(self.ancho) / 16;
        let mbh = a16(self.alto) / 16;
        let mut rc = Rc::new();
        let mut k = Contextos::new();
        for my in 0..mbh {
            for mx in 0..mbw {
                let mb = self.decide(fuente, tipo, mx, my, mbw, paso, lambda);
                self.escribe_mb(&mut rc, &mut k, &mb, tipo, mx, my, mbw);
                // Reconstrucción idéntica a la del decodificador.
                let (x0, y0) = (mx * 16, my * 16);
                let intra = mb.info.intra;
                for (b, &(bx, by)) in BLOQUES_LUMA.iter().enumerate() {
                    let n = (mb.info.cbp & (1 << b) != 0).then_some(&mb.niveles[b]);
                    reconstruye(&mut self.rec.y, x0 + bx, y0 + by, &mb.pred_y[by * 16 + bx..], 16, n, paso, intra);
                }
                for (c, plano) in [&mut self.rec.u, &mut self.rec.v].into_iter().enumerate() {
                    let n = (mb.info.cbp & (1 << (4 + c)) != 0).then_some(&mb.niveles[4 + c]);
                    reconstruye(plano, x0 / 2, y0 / 2, &mb.pred_c[c], 8, n, paso, intra);
                }
                self.info[my * mbw + mx] = mb.info;
            }
        }
        filtra_cuadro(&mut self.rec, &self.info, mbw, qp);
        self.rec.extiende_bordes();
        std::mem::swap(&mut self.rec, &mut self.referencia);
        self.hay_referencia = true;
        let mut salida = vec![tipo, qp];
        salida.extend_from_slice(&rc.termina());
        Ok((salida, tipo == TIPO_I))
    }

    #[allow(clippy::too_many_arguments)]
    fn escribe_mb(&self, rc: &mut Rc, k: &mut Contextos, mb: &Mb, tipo: u8, mx: usize, my: usize, mbw: usize) {
        let m = mb.info;
        if tipo == TIPO_P {
            rc.bit(&mut k.salto[ctx_salto(&self.info, mbw, mx, my)], m.salto);
            if m.salto {
                return;
            }
            rc.bit(&mut k.intra[0], m.intra);
            if !m.intra {
                let pmv = mv_predicho(&self.info, mbw, mx, my);
                for (c, d) in [m.mv.0 - pmv.0, m.mv.1 - pmv.1].into_iter().enumerate() {
                    rc.bit(&mut k.mv_cero[c], d != 0);
                    if d != 0 {
                        k.mv[c].codifica(rc, d.unsigned_abs() - 1);
                        rc.directos((d < 0) as u32, 1);
                    }
                }
            }
        }
        if m.intra {
            rc.bit(&mut k.modo[0], mb.modo != 0);
            if mb.modo != 0 {
                rc.bit(&mut k.modo[1], mb.modo == 2);
            }
        }
        for b in 0..6 {
            rc.bit(&mut k.cbp[b * 2 + m.intra as usize], m.cbp & (1 << b) != 0);
        }
        for b in 0..6 {
            if m.cbp & (1 << b) != 0 {
                escribe_coef(rc, &mut k.coef[clase(b >= 4, m.intra)], &mb.niveles[b]);
            }
        }
    }

    /// Elige cómo codificar un macrobloque: modo, vector y niveles.
    #[allow(clippy::too_many_arguments)]
    fn decide(&self, f: &Cuadro, tipo: u8, mx: usize, my: usize, mbw: usize, paso: i32, lambda: i32) -> Mb {
        let (x0, y0) = (mx * 16, my * 16);
        let mut mb = Mb { info: InfoMb::default(), modo: 0, niveles: [[0; 64]; 6], pred_y: [0; 256], pred_c: [[0; 64]; 2] };

        // Mejor intra (por suma de diferencias absolutas de la luma).
        let mut intra_coste = i32::MAX;
        let mut tmp = [0u8; 256];
        for modo in 0..3u8 {
            if (modo == 1 && y0 == 0) || (modo == 2 && x0 == 0) {
                continue;
            }
            pred_intra(&self.rec.y, x0, y0, 16, modo, &mut tmp);
            let c = sad(&f.y, x0, y0, &tmp, 16) + if modo == 0 { 0 } else { lambda * 2 };
            if c < intra_coste {
                intra_coste = c;
                mb.modo = modo;
            }
        }

        let mut intra = true;
        let mut pmv = (0, 0);
        if tipo == TIPO_P {
            pmv = mv_predicho(&self.info, mbw, mx, my);
            let (mv, coste) = self.busca(f, x0, y0, pmv, mx, my, mbw, lambda);
            // Intra solo si es claramente mejor (cuesta más bits de cabecera y de residuo).
            if coste <= intra_coste + 16 * lambda + 256 {
                intra = false;
                mb.info.mv = mv;
            }
        }
        mb.info.intra = intra;

        if intra {
            pred_intra(&self.rec.y, x0, y0, 16, mb.modo, &mut mb.pred_y);
            pred_intra(&self.rec.u, x0 / 2, y0 / 2, 8, mb.modo, &mut mb.pred_c[0]);
            pred_intra(&self.rec.v, x0 / 2, y0 / 2, 8, mb.modo, &mut mb.pred_c[1]);
        } else {
            let r = &self.referencia;
            pred_mc(&r.y, x0, y0, mb.info.mv, 1, 16, &mut mb.pred_y);
            pred_mc(&r.u, x0 / 2, y0 / 2, mb.info.mv, 2, 8, &mut mb.pred_c[0]);
            pred_mc(&r.v, x0 / 2, y0 / 2, mb.info.mv, 2, 8, &mut mb.pred_c[1]);
        }

        for (b, &(bx, by)) in BLOQUES_LUMA.iter().enumerate() {
            if residuo(&f.y, x0 + bx, y0 + by, &mb.pred_y[by * 16 + bx..], 16, paso, intra, &mut mb.niveles[b]) {
                mb.info.cbp |= 1 << b;
            }
        }
        for (c, plano) in [&f.u, &f.v].into_iter().enumerate() {
            if residuo(plano, x0 / 2, y0 / 2, &mb.pred_c[c], 8, paso, intra, &mut mb.niveles[4 + c]) {
                mb.info.cbp |= 1 << (4 + c);
            }
        }
        if !intra && mb.info.cbp == 0 && mb.info.mv == pmv {
            mb.info.salto = true;
        }
        mb
    }

    /// Búsqueda de movimiento: candidatos, diamante a píxel entero y afinado a medio píxel.
    /// Devuelve el vector (en medios píxeles) y su coste.
    #[allow(clippy::too_many_arguments)]
    fn busca(&self, f: &Cuadro, x0: usize, y0: usize, pmv: (i32, i32), mx: usize, my: usize, mbw: usize, lambda: i32) -> ((i32, i32), i32) {
        let r = &self.referencia.y;
        let coste_mv = |mv: (i32, i32)| lambda * (bits_mv(mv.0 - pmv.0) + bits_mv(mv.1 - pmv.1));
        // Límites del vector a píxel entero: dentro del radio y del borde.
        let b = (r.borde as i32) - 2;
        let (xmin, xmax) = ((-RADIO).max(-(x0 as i32) - b), RADIO.min(r.ancho as i32 - 16 - x0 as i32 + b));
        let (ymin, ymax) = ((-RADIO).max(-(y0 as i32) - b), RADIO.min(r.alto as i32 - 16 - y0 as i32 + b));
        let dentro = |v: (i32, i32)| (v.0.clamp(xmin, xmax), v.1.clamp(ymin, ymax));
        let entero = |v: (i32, i32)| -> i32 {
            let mut s = 0;
            for y in 0..16 {
                let i = r.indice(x0 as isize + v.0 as isize, (y0 + y) as isize + v.1 as isize);
                let j = f.y.indice(x0 as isize, (y0 + y) as isize);
                for x in 0..16 {
                    s += (r.datos[i + x] as i32 - f.y.datos[j + x] as i32).abs();
                }
            }
            s
        };

        // Candidatos: predicho, cero y los vecinos (redondeados a píxel entero).
        let mut cand = vec![(pmv.0 >> 1, pmv.1 >> 1), (0, 0)];
        if mx > 0 {
            let m = self.info[my * mbw + mx - 1].mv;
            cand.push((m.0 >> 1, m.1 >> 1));
        }
        if my > 0 {
            let m = self.info[(my - 1) * mbw + mx].mv;
            cand.push((m.0 >> 1, m.1 >> 1));
        }
        // El predicho exacto (puede ser de medio píxel): si ya es casi perfecto, se queda.
        let mut tmp = [0u8; 256];
        pred_mc(r, x0, y0, pmv, 1, 16, &mut tmp);
        let coste_pmv = sad(&f.y, x0, y0, &tmp, 16);
        if coste_pmv < 256 {
            return (pmv, coste_pmv);
        }

        let mut mejor = (0, 0);
        let mut mejor_coste = i32::MAX;
        for c in cand {
            let c = dentro(c);
            let coste = entero(c) + coste_mv((c.0 * 2, c.1 * 2));
            if coste < mejor_coste {
                mejor = c;
                mejor_coste = coste;
            }
        }
        for paso in [8, 4, 2, 1] {
            let mut vueltas = 0;
            loop {
                let mut cambio = false;
                for d in [(paso, 0), (-paso, 0), (0, paso), (0, -paso)] {
                    let c = dentro((mejor.0 + d.0, mejor.1 + d.1));
                    if c == mejor {
                        continue;
                    }
                    let coste = entero(c) + coste_mv((c.0 * 2, c.1 * 2));
                    if coste < mejor_coste {
                        mejor = c;
                        mejor_coste = coste;
                        cambio = true;
                    }
                }
                vueltas += 1;
                if !cambio || vueltas >= 8 {
                    break;
                }
            }
        }
        // Afinado a medio píxel.
        let mut mv = (mejor.0 * 2, mejor.1 * 2);
        let centro = mv;
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let c = (centro.0 + dx, centro.1 + dy);
                pred_mc(r, x0, y0, c, 1, 16, &mut tmp);
                let coste = sad(&f.y, x0, y0, &tmp, 16) + coste_mv(c);
                if coste < mejor_coste {
                    mv = c;
                    mejor_coste = coste;
                }
            }
        }
        let coste_p = coste_pmv;
        if coste_p <= mejor_coste {
            return (pmv, coste_p);
        }
        (mv, mejor_coste)
    }
}

/// Bits aproximados de una diferencia de vector.
fn bits_mv(d: i32) -> i32 {
    if d == 0 {
        1
    } else {
        2 * (32 - (d.unsigned_abs()).leading_zeros() as i32) + 2
    }
}

/// Suma de diferencias absolutas entre el bloque de la fuente y una predicción compacta de lado `tam`.
fn sad(p: &Plano, x0: usize, y0: usize, pred: &[u8], tam: usize) -> i32 {
    let mut s = 0;
    for y in 0..tam {
        let i = p.indice(x0 as isize, (y0 + y) as isize);
        for x in 0..tam {
            s += (p.datos[i + x] as i32 - pred[y * tam + x] as i32).abs();
        }
    }
    s
}

/// Residuo de un bloque 8x8, transformado y cuantizado. Devuelve si quedó algún nivel distinto de cero.
#[allow(clippy::too_many_arguments)]
fn residuo(p: &Plano, x0: usize, y0: usize, pred: &[u8], paso_pred: usize, paso: i32, intra: bool, niveles: &mut [i32; 64]) -> bool {
    let mut r = [0i32; 64];
    for y in 0..8 {
        let i = p.indice(x0 as isize, (y0 + y) as isize);
        for x in 0..8 {
            r[y * 8 + x] = p.datos[i + x] as i32 - pred[y * paso_pred + x] as i32;
        }
    }
    let mut coef = [0f32; 64];
    directa(&r, &mut coef);
    cuantiza(&coef, paso, intra, niveles);
    niveles.iter().any(|&n| n != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn azar(s: &mut u32) -> u32 {
        *s ^= *s << 13;
        *s ^= *s >> 17;
        *s ^= *s << 5;
        *s
    }

    /// Escena sintética: degradado, un cuadrado que se mueve, una barra que cambia de color y algo de ruido.
    fn escena(w: usize, h: usize, t: usize, s: &mut u32) -> Cuadro {
        let mut i420 = vec![0u8; w * h * 3 / 2];
        let (cx, cy) = (5 + t * 3, 7 + t * 2);
        for y in 0..h {
            for x in 0..w {
                let mut v = ((x * 3 + y * 2) % 200) as i32 + 20;
                if (cx..cx + 14).contains(&x) && (cy..cy + 10).contains(&y) {
                    v = 230 - ((x - cx) * 4) as i32;
                }
                if (y / 6) % 5 == 0 && x > w / 2 {
                    v = (t * 20 % 255) as i32;
                }
                v += (azar(s) % 5) as i32 - 2;
                i420[y * w + x] = v.clamp(0, 255) as u8;
            }
        }
        let (cw, ch) = (w / 2, h / 2);
        for y in 0..ch {
            for x in 0..cw {
                i420[w * h + y * cw + x] = (100 + x + t) as u8;
                i420[w * h + cw * ch + y * cw + x] = (150 - y) as u8;
            }
        }
        Cuadro::desde_i420(w, h, &i420).unwrap()
    }

    fn codifica_secuencia(w: usize, h: usize, n: usize, ajustes: Ajustes) -> (Vec<Cuadro>, Vec<Vec<u8>>, Vec<Cuadro>) {
        let mut s = 99u32;
        let fuentes: Vec<Cuadro> = (0..n).map(|t| escena(w, h, t, &mut s)).collect();
        let mut c = Codificador::new(w, h, ajustes).unwrap();
        let mut datos = Vec::new();
        let mut recs = Vec::new();
        for f in &fuentes {
            datos.push(c.codifica(f, false).unwrap().0);
            recs.push(c.reconstruido().unwrap().clone());
        }
        (fuentes, datos, recs)
    }

    #[test]
    fn el_decodificador_da_exactamente_lo_que_reconstruye_el_codificador() {
        for (w, h) in [(64, 48), (50, 34), (16, 16)] {
            let (fuentes, datos, recs) = codifica_secuencia(w, h, 12, Ajustes { qp: 24, gop: 5 });
            let mut d = Decodificador::new(w, h).unwrap();
            for (i, (bytes, rec)) in datos.iter().zip(&recs).enumerate() {
                let c = d.decodifica(bytes).unwrap();
                assert_eq!(c, rec, "cuadro {i} de {w}x{h}");
                let psnr = c.psnr_luma(&fuentes[i]);
                assert!(psnr > 30.0, "PSNR {psnr:.1} dB en el cuadro {i} de {w}x{h}");
            }
        }
    }

    #[test]
    fn mas_qp_menos_bytes_y_los_cuadros_p_ocupan_menos() {
        let (_, fino, _) = codifica_secuencia(96, 64, 10, Ajustes { qp: 12, gop: 100 });
        let (_, grueso, _) = codifica_secuencia(96, 64, 10, Ajustes { qp: 36, gop: 100 });
        let total = |v: &Vec<Vec<u8>>| v.iter().map(Vec::len).sum::<usize>();
        assert!(total(&grueso) * 2 < total(&fino), "{} frente a {}", total(&grueso), total(&fino));
        let p_medio = fino[1..].iter().map(Vec::len).sum::<usize>() / (fino.len() - 1);
        assert!(p_medio < fino[0].len(), "P {p_medio} frente a I {}", fino[0].len());
    }

    #[test]
    fn un_cuadro_quieto_se_salta_casi_entero() {
        let mut s = 5u32;
        let f = escena(64, 64, 0, &mut s);
        let mut c = Codificador::new(64, 64, Ajustes::default()).unwrap();
        let i = c.codifica(&f, false).unwrap().0;
        let p = c.codifica(&f, false).unwrap().0;
        assert!(p.len() * 10 < i.len(), "P {} frente a I {}", p.len(), i.len());
        let mut d = Decodificador::new(64, 64).unwrap();
        d.decodifica(&i).unwrap();
        assert_eq!(d.decodifica(&p).unwrap(), c.reconstruido().unwrap());
    }

    #[test]
    fn qp_cero_casi_sin_perdida() {
        let (fuentes, datos, _) = codifica_secuencia(32, 32, 3, Ajustes { qp: 0, gop: 2 });
        let mut d = Decodificador::new(32, 32).unwrap();
        for (bytes, f) in datos.iter().zip(&fuentes) {
            assert!(d.decodifica(bytes).unwrap().psnr_luma(f) > 48.0);
        }
    }

    #[test]
    fn cuadro_p_sin_anterior_y_cabeceras_malas() {
        let (_, datos, _) = codifica_secuencia(32, 32, 2, Ajustes::default());
        let mut d = Decodificador::new(32, 32).unwrap();
        assert_eq!(d.decodifica(&datos[1]).unwrap_err(), ErrorVideo::SinReferencia);
        assert_eq!(d.decodifica(&[]).unwrap_err(), ErrorVideo::Cabecera);
        assert_eq!(d.decodifica(&[0]).unwrap_err(), ErrorVideo::Cabecera);
        assert_eq!(d.decodifica(&[2, 10, 0]).unwrap_err(), ErrorVideo::Cabecera);
        assert_eq!(d.decodifica(&[0, 52, 0]).unwrap_err(), ErrorVideo::Cabecera);
        d.decodifica(&datos[0]).unwrap();
        d.decodifica(&datos[1]).unwrap();
        d.reinicia();
        assert!(d.cuadro().is_none());
        assert_eq!(d.decodifica(&datos[1]).unwrap_err(), ErrorVideo::SinReferencia);
        assert!(Decodificador::new(0, 2).is_err());
        assert!(Decodificador::new(5, 4).is_err());
        assert!(Decodificador::new(8192, 4).is_err());
        let mut c = Codificador::new(32, 32, Ajustes::default()).unwrap();
        assert!(c.codifica(&Cuadro::new(16, 16), false).is_err());
    }

    #[test]
    fn datos_truncados_o_alterados_no_entran_en_panico() {
        let (_, datos, _) = codifica_secuencia(48, 32, 6, Ajustes { qp: 20, gop: 3 });
        let mut s = 3u32;
        for ronda in 0..200 {
            let mut d = Decodificador::new(48, 32).unwrap();
            for bytes in &datos {
                let mut malo = bytes.clone();
                match ronda % 3 {
                    0 => malo.truncate((azar(&mut s) as usize) % malo.len().max(1)),
                    1 => {
                        for _ in 0..3 {
                            let i = azar(&mut s) as usize % malo.len();
                            malo[i] ^= 1 << (azar(&mut s) % 8);
                        }
                    }
                    _ => {
                        for b in malo.iter_mut().skip(2) {
                            *b = azar(&mut s) as u8;
                        }
                    }
                }
                let _ = d.decodifica(&malo);
            }
        }
    }
}
