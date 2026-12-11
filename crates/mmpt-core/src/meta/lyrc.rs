//! Bloque `LYRC`: letras por línea y, si se quiere, por palabra (no crítico). Un bloque por idioma;
//! una traducción es otro bloque con otro idioma. Una letra sin tiempos lleva todas las líneas a 0 ms.
//!
//! Disposición: idioma (3 letras) · número de líneas (u32). Por línea: inicio en ms (u32), texto
//! (2 bytes de longitud), número de palabras (u16). Por palabra: inicio en ms (u32), texto (1 byte de longitud).

use super::{put_str_u16, put_str_u8, MetaError, Reader, Result};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub start_ms: u32,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub start_ms: u32,
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lyrics {
    pub lang: [u8; 3],
    pub lines: Vec<Line>,
}

impl Lyrics {
    pub fn encode(&self) -> Result<Vec<u8>> {
        let n = u32::try_from(self.lines.len()).map_err(|_| MetaError::TooLong("líneas"))?;
        let mut out = Vec::new();
        out.extend_from_slice(&self.lang);
        out.extend_from_slice(&n.to_le_bytes());
        for line in &self.lines {
            out.extend_from_slice(&line.start_ms.to_le_bytes());
            put_str_u16(&mut out, &line.text, "línea")?;
            let nw = u16::try_from(line.words.len()).map_err(|_| MetaError::TooLong("palabras"))?;
            out.extend_from_slice(&nw.to_le_bytes());
            for w in &line.words {
                out.extend_from_slice(&w.start_ms.to_le_bytes());
                put_str_u8(&mut out, &w.text, "palabra")?;
            }
        }
        Ok(out)
    }

    pub fn decode(data: &[u8]) -> Result<Self> {
        let mut r = Reader::new(data);
        let l = r.take(3)?;
        let lang = [l[0], l[1], l[2]];
        let n = r.u32()? as usize;
        let mut lines = Vec::with_capacity(n.min(1024));
        for _ in 0..n {
            let start_ms = r.u32()?;
            let text = r.str_u16()?;
            let nw = r.u16()? as usize;
            let mut words = Vec::with_capacity(nw.min(256));
            for _ in 0..nw {
                let start_ms = r.u32()?;
                let text = r.str_u8()?;
                words.push(Word { start_ms, text });
            }
            lines.push(Line { start_ms, text, words });
        }
        if !r.is_done() {
            return Err(MetaError::Bad("bytes sobrantes en LYRC"));
        }
        Ok(Lyrics { lang, lines })
    }
}
