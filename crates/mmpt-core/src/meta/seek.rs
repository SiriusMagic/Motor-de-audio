//! Bloque `SEEK`: puntos de salto (no crítico). Idea de la SEEKTABLE de FLAC y de Cues de Matroska.
//!
//! Disposición: número de puntos (u32). Por punto: muestra de inicio (u64) y desplazamiento en bits
//! dentro del flujo GSBI (u64). Las muestras deben ir en orden creciente.

use super::{MetaError, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SeekTable {
    pub points: Vec<(u64, u64)>,
}

impl SeekTable {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let n = u32::try_from(self.points.len()).map_err(|_| MetaError::TooLong("puntos de salto"))?;
        let mut out = Vec::with_capacity(4 + self.points.len() * 16);
        out.extend_from_slice(&n.to_le_bytes());
        let mut anterior = None;
        for &(muestra, bit) in &self.points {
            if anterior.is_some_and(|a| muestra < a) {
                return Err(MetaError::Bad("puntos de salto desordenados"));
            }
            anterior = Some(muestra);
            out.extend_from_slice(&muestra.to_le_bytes());
            out.extend_from_slice(&bit.to_le_bytes());
        }
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let n = r.u32()? as usize;
        if n.checked_mul(16) != Some(data.len().saturating_sub(4)) {
            return Err(MetaError::Bad("longitud de SEEK"));
        }
        let mut points = Vec::with_capacity(n.min(4096));
        let mut anterior = None;
        for _ in 0..n {
            let muestra = r.u64()?;
            let bit = r.u64()?;
            if anterior.is_some_and(|a| muestra < a) {
                return Err(MetaError::Bad("puntos de salto desordenados"));
            }
            anterior = Some(muestra);
            points.push((muestra, bit));
        }
        Ok(SeekTable { points })
    }
}
