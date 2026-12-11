//! Bloque `LOUD`: sonoridad medida (no crítico). Escrito desde ITU-R BS.1770-4 y EBU R128.
//!
//! Disposición: sonoridad integrada en LUFS (f32) · pico de muestra en dBFS (f32) ·
//! ganancia de pista en dB (f32), que lleva a -23 LUFS (EBU R128). Doce bytes en total.
//!
//! Limitación: el pico es de muestra, no «pico real» (sobremuestreo 4×). No hay ganancia de álbum
//! porque el módulo mide una sola pista.

use super::{MetaError, Reader, Result};
use crate::gosbi::Pcm;

/// Longitud del bloque LOUD.
pub const LEN: usize = 12;
/// Objetivo de sonoridad de EBU R128.
pub const OBJETIVO_LUFS: f64 = -23.0;
/// Valor que se devuelve cuando no hay audio por encima del umbral absoluto.
pub const SILENCIO_LUFS: f32 = -70.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    pub integrated_lufs: f32,
    pub sample_peak_dbfs: f32,
    pub track_gain_db: f32,
}

impl Loudness {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(LEN);
        out.extend_from_slice(&self.integrated_lufs.to_le_bytes());
        out.extend_from_slice(&self.sample_peak_dbfs.to_le_bytes());
        out.extend_from_slice(&self.track_gain_db.to_le_bytes());
        out
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        if data.len() != LEN {
            return Err(MetaError::Bad("longitud de LOUD"));
        }
        let mut r = Reader::new(data);
        let integrated_lufs = r.f32()?;
        let sample_peak_dbfs = r.f32()?;
        let track_gain_db = r.f32()?;
        if !(integrated_lufs.is_finite() && sample_peak_dbfs.is_finite() && track_gain_db.is_finite()) {
            return Err(MetaError::Bad("valor no finito en LOUD"));
        }
        Ok(Loudness { integrated_lufs, sample_peak_dbfs, track_gain_db })
    }
}

/// Filtro biquad en forma directa I (coeficientes normalizados con a0 = 1).
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    fn process(&mut self, x0: f64) -> f64 {
        let y0 = self.b[0] * x0 + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x[1] = self.x[0];
        self.x[0] = x0;
        self.y[1] = self.y[0];
        self.y[0] = y0;
        y0
    }
}

/// Dos etapas de ponderación K de BS.1770: estante de agudos y paso alto (RLB), calculadas
/// por transformación bilineal para la frecuencia de muestreo dada.
fn k_weighting(fs: f64) -> [Biquad; 2] {
    // Estante de agudos.
    let f0 = 1681.974450955533;
    let g = 3.999843853973347;
    let q = 0.7071752369554196;
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        x: [0.0; 2],
        y: [0.0; 2],
    };
    // Paso alto RLB.
    let f0 = 38.13547087602444;
    let q = 0.5003270373238773;
    let k = (std::f64::consts::PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let hp = Biquad {
        b: [1.0 / a0, -2.0 / a0, 1.0 / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        x: [0.0; 2],
        y: [0.0; 2],
    };
    [shelf, hp]
}

/// Mide la sonoridad integrada, el pico de muestra y la ganancia de pista de un PCM.
///
/// Pesos de canal iguales (1.0). Bloques de 400 ms con paso de 100 ms; puerta absoluta a
/// -70 LUFS y relativa a -10 LU, como en BS.1770-4.
pub fn measure(pcm: &Pcm) -> Loudness {
    let ch = pcm.channels.max(1) as usize;
    let scale = 1.0 / (1u64 << (pcm.bits.clamp(1, 32) - 1)) as f64;
    let fs = pcm.sample_rate.max(1) as f64;

    let mut peak = 0f64;
    for &s in &pcm.samples {
        let v = (s as f64 * scale).abs();
        if v > peak {
            peak = v;
        }
    }
    let sample_peak_dbfs = if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 };

    let frames = pcm.samples.len() / ch;
    let mut filtros: Vec<[Biquad; 2]> = (0..ch).map(|_| k_weighting(fs)).collect();
    // Potencia K-ponderada por muestra, sumada sobre canales (pesos 1.0).
    let mut potencia = Vec::with_capacity(frames);
    for f in 0..frames {
        let mut suma = 0.0;
        for (c, filtro) in filtros.iter_mut().enumerate() {
            let x = pcm.samples[f * ch + c] as f64 * scale;
            let paso1 = filtro[0].process(x);
            let y = filtro[1].process(paso1);
            suma += y * y;
        }
        potencia.push(suma);
    }

    let bloque = (0.4 * fs).round() as usize;
    let paso = (0.1 * fs).round().max(1.0) as usize;
    let mut z = Vec::new();
    if frames >= bloque && bloque > 0 {
        let mut inicio = 0;
        while inicio + bloque <= frames {
            let media: f64 = potencia[inicio..inicio + bloque].iter().sum::<f64>() / bloque as f64;
            z.push(media);
            inicio += paso;
        }
    } else if frames > 0 {
        z.push(potencia.iter().sum::<f64>() / frames as f64);
    }

    let lk = |m: f64| -0.691 + 10.0 * m.log10();
    let absolutos: Vec<f64> = z.iter().copied().filter(|&m| m > 0.0 && lk(m) > -70.0).collect();
    let integrated = if absolutos.is_empty() {
        SILENCIO_LUFS as f64
    } else {
        let media_abs = absolutos.iter().sum::<f64>() / absolutos.len() as f64;
        let umbral = lk(media_abs) - 10.0;
        let relativos: Vec<f64> = absolutos.iter().copied().filter(|&m| lk(m) > umbral).collect();
        if relativos.is_empty() {
            SILENCIO_LUFS as f64
        } else {
            lk(relativos.iter().sum::<f64>() / relativos.len() as f64)
        }
    };
    let integrated_lufs = integrated.max(SILENCIO_LUFS as f64) as f32;
    let track_gain_db = (OBJETIVO_LUFS - integrated_lufs as f64) as f32;

    Loudness { integrated_lufs, sample_peak_dbfs: sample_peak_dbfs as f32, track_gain_db }
}
