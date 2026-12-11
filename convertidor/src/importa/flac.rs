//! Lector FLAC propio, escrito desde la especificación pública del formato.
//!
//! Alcance: decodifica un flujo FLAC completo en memoria a `Pcm` (muestras
//! enteras entrelazadas). Soporta subtramas CONSTANT, VERBATIM, FIXED y LPC,
//! Rice y Rice2 particionado, bits desperdiciados, y los tres modos estéreo
//! (izq/lado, lado/der, medio/lado). Verifica CRC-8 de cabecera y CRC-16 de
//! cada frame. Nunca hace `panic` con datos malformados: devuelve `FlacError`.

use mmpt_core::gosbi::Pcm;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlacError {
    /// Falta la firma `fLaC` o el bloque STREAMINFO.
    BadMagic,
    /// Cabecera o campo con valor reservado o inválido.
    BadHeader(&'static str),
    /// Los datos terminan antes de lo que indica la estructura.
    Truncated,
    /// CRC de cabecera o de frame no coincide.
    CrcMismatch,
    /// Dato corrupto detectado al decodificar (codificación inválida).
    Corrupt(&'static str),
    /// Válido en FLAC pero fuera de lo que soporta este lector.
    Unsupported(&'static str),
}

impl std::fmt::Display for FlacError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FlacError::BadMagic => write!(f, "falta la firma fLaC o STREAMINFO"),
            FlacError::BadHeader(m) => write!(f, "cabecera inválida: {m}"),
            FlacError::Truncated => write!(f, "datos truncados"),
            FlacError::CrcMismatch => write!(f, "CRC no coincide"),
            FlacError::Corrupt(m) => write!(f, "datos corruptos: {m}"),
            FlacError::Unsupported(m) => write!(f, "no soportado: {m}"),
        }
    }
}

impl std::error::Error for FlacError {}

type Result<T> = std::result::Result<T, FlacError>;

/// Datos de STREAMINFO que necesitamos para decodificar.
#[derive(Debug, Clone, Copy)]
struct StreamInfo {
    sample_rate: u32,
    channels: u8,
    bits: u8,
}

/// Decodifica un flujo FLAC completo.
pub fn decode(data: &[u8]) -> Result<Pcm> {
    if data.len() < 4 || &data[..4] != b"fLaC" {
        return Err(FlacError::BadMagic);
    }
    let mut pos = 4usize;
    let mut info: Option<StreamInfo> = None;

    // Bloques de metadatos hasta el marcador de último bloque.
    loop {
        let head = *data.get(pos).ok_or(FlacError::Truncated)?;
        let last = head & 0x80 != 0;
        let kind = head & 0x7F;
        let len = be_u24(data, pos + 1)? as usize;
        pos += 4;
        let body = data.get(pos..pos + len).ok_or(FlacError::Truncated)?;
        if kind == 0 {
            info = Some(parse_streaminfo(body)?);
        }
        pos += len;
        if last {
            break;
        }
    }
    let info = info.ok_or(FlacError::BadMagic)?;

    let ch = info.channels as usize;
    let mut out: Vec<i32> = Vec::new();
    while pos < data.len() {
        let (samples, next) = decode_frame(data, pos, &info)?;
        // Entrelazar: frame por frame, canal a canal.
        let bs = samples[0].len();
        out.reserve(bs * ch);
        for i in 0..bs {
            for canal in samples.iter().take(ch) {
                out.push(canal[i] as i32);
            }
        }
        pos = next;
    }

    Ok(Pcm {
        sample_rate: info.sample_rate,
        channels: info.channels,
        bits: info.bits,
        samples: out,
    })
}

fn parse_streaminfo(b: &[u8]) -> Result<StreamInfo> {
    if b.len() < 34 {
        return Err(FlacError::Truncated);
    }
    // Byte 10..13: sample rate (20 bits), canales-1 (3 bits), bps-1 (5 bits), total (4 bits + 32).
    let sample_rate = ((b[10] as u32) << 12) | ((b[11] as u32) << 4) | ((b[12] as u32) >> 4);
    let channels = ((b[12] >> 1) & 0x07) + 1;
    let bits = (((b[12] & 0x01) << 4) | (b[13] >> 4)) + 1;
    if sample_rate == 0 {
        return Err(FlacError::BadHeader("sample rate 0"));
    }
    if !(1..=8).contains(&channels) {
        return Err(FlacError::BadHeader("canales fuera de rango"));
    }
    if !matches!(bits, 8 | 12 | 16 | 20 | 24) {
        return Err(FlacError::Unsupported("profundidad distinta de 8/12/16/20/24"));
    }
    Ok(StreamInfo {
        sample_rate,
        channels,
        bits,
    })
}

/// Decodifica un frame que empieza en `start`. Devuelve canales (ya en
/// muestras reales, sin estéreo codificado) y la posición del siguiente frame.
fn decode_frame(data: &[u8], start: usize, info: &StreamInfo) -> Result<(Vec<Vec<i64>>, usize)> {
    let mut br = BitReader::new(data, start);

    // Sincronía: 14 bits 0b11111111111110, luego bit reservado y estrategia.
    if br.bits(14)? != 0x3FFE {
        return Err(FlacError::Corrupt("firma de frame no encontrada"));
    }
    if br.bits(1)? != 0 {
        return Err(FlacError::BadHeader("bit reservado de frame activo"));
    }
    let _variable_blocksize = br.bits(1)? == 1;

    let bs_code = br.bits(4)?;
    let sr_code = br.bits(4)?;
    let ch_code = br.bits(4)?;
    let bps_code = br.bits(3)?;
    if br.bits(1)? != 0 {
        return Err(FlacError::BadHeader("bit reservado de cabecera activo"));
    }

    // Número de frame o de muestra: UTF-8 extendido, no lo necesitamos para decodificar.
    read_utf8_number(&mut br)?;

    let block_size: usize = match bs_code {
        0 => return Err(FlacError::BadHeader("tamaño de bloque reservado")),
        1 => 192,
        2..=5 => 576 << (bs_code - 2),
        6 => br.bits(8)? as usize + 1,
        7 => br.bits(16)? as usize + 1,
        _ => 256 << (bs_code - 8),
    };

    let sample_rate = match sr_code {
        0 => info.sample_rate,
        1 => 88_200,
        2 => 176_400,
        3 => 192_000,
        4 => 8_000,
        5 => 16_000,
        6 => 22_050,
        7 => 24_000,
        8 => 32_000,
        9 => 44_100,
        10 => 48_000,
        11 => 96_000,
        12 => br.bits(8)? * 1000,
        13 => br.bits(16)?,
        14 => br.bits(16)? * 10,
        _ => return Err(FlacError::BadHeader("frecuencia reservada")),
    };
    if sample_rate != info.sample_rate {
        return Err(FlacError::Unsupported("frecuencia distinta entre frames"));
    }

    let bits = match bps_code {
        0 => info.bits,
        1 => 8,
        2 => 12,
        4 => 16,
        5 => 20,
        6 => 24,
        _ => return Err(FlacError::BadHeader("profundidad reservada")),
    } as u32;

    // La cabecera termina en byte: CRC-8 sobre todos sus bytes.
    let header_end = br.byte_pos_aligned()?;
    let stored_crc8 = br.bits(8)? as u8;
    if crc8(&data[start..header_end]) != stored_crc8 {
        return Err(FlacError::CrcMismatch);
    }

    let (assign, n_channels) = match ch_code {
        0..=7 => (ch_code, ch_code as usize + 1),
        8..=10 => (ch_code, 2),
        _ => return Err(FlacError::BadHeader("asignación de canales reservada")),
    };
    if n_channels != info.channels as usize {
        return Err(FlacError::BadHeader("canales distintos a STREAMINFO"));
    }

    let mut channels: Vec<Vec<i64>> = Vec::with_capacity(n_channels);
    for c in 0..n_channels {
        // En los modos estéreo, el canal de lado necesita un bit más.
        let side = matches!((assign, c), (8, 1) | (9, 0) | (10, 1));
        let eff_bits = bits + side as u32;
        channels.push(decode_subframe(&mut br, block_size, eff_bits)?);
    }

    // Decorrelación estéreo.
    match assign {
        8 => {
            // izq, lado → der = izq − lado
            let (l, s) = split2(&mut channels);
            for i in 0..block_size {
                s[i] = l[i] - s[i];
            }
        }
        9 => {
            // lado, der → izq = lado + der
            let (s, r) = split2(&mut channels);
            for i in 0..block_size {
                s[i] += r[i];
            }
        }
        10 => {
            // medio, lado: recuperar el bit perdido de medio.
            let (m, s) = split2(&mut channels);
            for i in 0..block_size {
                let mid = (m[i] << 1) | (s[i] & 1);
                m[i] = (mid + s[i]) >> 1;
                s[i] = (mid - s[i]) >> 1;
            }
        }
        _ => {}
    }

    // Tras las subtramas: alinear a byte y verificar CRC-16 del frame.
    let frame_end = br.byte_pos_aligned()?;
    let stored_crc16 = be_u16(data, frame_end)?;
    if crc16(&data[start..frame_end]) != stored_crc16 {
        return Err(FlacError::CrcMismatch);
    }

    // Comprobar que cada muestra cabe en la profundidad declarada (o en 32 bits).
    for ch in &channels {
        for &v in ch {
            if v < i32::MIN as i64 || v > i32::MAX as i64 {
                return Err(FlacError::Corrupt("muestra fuera de rango"));
            }
        }
    }

    Ok((channels, frame_end + 2))
}

/// Divide el vector de canales en dos referencias mutables (estéreo).
fn split2(v: &mut [Vec<i64>]) -> (&mut Vec<i64>, &mut Vec<i64>) {
    let (a, b) = v.split_at_mut(1);
    (&mut a[0], &mut b[0])
}

/// Decodifica una subtrama (CONSTANT, VERBATIM, FIXED o LPC) a `bs` muestras.
fn decode_subframe(br: &mut BitReader, bs: usize, bps: u32) -> Result<Vec<i64>> {
    if br.bits(1)? != 0 {
        return Err(FlacError::Corrupt("bit de relleno de subtrama activo"));
    }
    let kind = br.bits(6)?;
    let wasted = if br.bits(1)? == 1 {
        br.unary()? as u32 + 1
    } else {
        0
    };
    if wasted >= bps {
        return Err(FlacError::Corrupt("bits desperdiciados >= profundidad"));
    }
    let bps = bps - wasted;

    let mut out: Vec<i64> = match kind {
        0 => {
            // CONSTANT
            let v = br.signed(bps)?;
            vec![v; bs]
        }
        1 => {
            // VERBATIM
            let mut v = Vec::with_capacity(bs);
            for _ in 0..bs {
                v.push(br.signed(bps)?);
            }
            v
        }
        8..=12 => {
            // FIXED de orden 0..4
            let order = (kind - 8) as usize;
            let mut v = Vec::with_capacity(bs);
            for _ in 0..order {
                v.push(br.signed(bps)?);
            }
            let res = decode_residual(br, bs, order)?;
            for (i, r) in res.into_iter().enumerate() {
                let n = i + order;
                let p = fixed_predict(&v, order, n);
                v.push(p.wrapping_add(r));
            }
            v
        }
        32..=63 => {
            // LPC de orden 1..32
            let order = (kind & 0x1F) as usize + 1;
            let mut v = Vec::with_capacity(bs);
            for _ in 0..order {
                v.push(br.signed(bps)?);
            }
            let precision = br.bits(4)? + 1;
            if precision == 16 {
                return Err(FlacError::BadHeader("precisión de coeficientes inválida"));
            }
            let shift = br.signed(5)?;
            let mut coefs = Vec::with_capacity(order);
            for _ in 0..order {
                coefs.push(br.signed(precision)?);
            }
            let res = decode_residual(br, bs, order)?;
            for (i, r) in res.into_iter().enumerate() {
                let n = i + order;
                let mut acc: i64 = 0;
                for (j, &c) in coefs.iter().enumerate() {
                    acc = acc.wrapping_add(c.wrapping_mul(v[n - 1 - j]));
                }
                let p = if shift >= 0 { acc >> shift } else { acc << -shift };
                v.push(p.wrapping_add(r));
            }
            v
        }
        _ => return Err(FlacError::Unsupported("tipo de subtrama reservado")),
    };

    if wasted > 0 {
        for s in out.iter_mut() {
            *s <<= wasted;
        }
    }
    if out.len() != bs {
        return Err(FlacError::Corrupt("longitud de subtrama"));
    }
    Ok(out)
}

/// Predicción de orden fijo (0..4) sobre las muestras ya reconstruidas.
fn fixed_predict(v: &[i64], order: usize, n: usize) -> i64 {
    let s = |k: usize| v[n - k];
    // Aritmética envolvente: un flujo corrupto no debe provocar pánico.
    match order {
        0 => 0,
        1 => s(1),
        2 => s(1).wrapping_mul(2).wrapping_sub(s(2)),
        3 => s(1).wrapping_mul(3).wrapping_sub(s(2).wrapping_mul(3)).wrapping_add(s(3)),
        _ => s(1)
            .wrapping_mul(4)
            .wrapping_sub(s(2).wrapping_mul(6))
            .wrapping_add(s(3).wrapping_mul(4))
            .wrapping_sub(s(4)),
    }
}

/// Decodifica el bloque de residuos (Rice o Rice2 particionado).
/// Devuelve `bs - order` residuos.
fn decode_residual(br: &mut BitReader, bs: usize, order: usize) -> Result<Vec<i64>> {
    let method = br.bits(2)?;
    let (param_bits, escape) = match method {
        0 => (4u32, 0xFu32),
        1 => (5u32, 0x1Fu32),
        _ => return Err(FlacError::Unsupported("método de residuo reservado")),
    };
    let part_order = br.bits(4)?;
    let n_parts = 1usize << part_order;
    if !bs.is_multiple_of(n_parts) {
        return Err(FlacError::Corrupt("bloque no divisible entre particiones"));
    }
    let part_len = bs / n_parts;
    if part_len < order {
        return Err(FlacError::Corrupt("partición más corta que el orden"));
    }

    let mut out = Vec::with_capacity(bs - order);
    for p in 0..n_parts {
        let count = if p == 0 { part_len - order } else { part_len };
        let param = br.bits(param_bits)?;
        if param == escape {
            // Sin codificar: bits por muestra y luego los valores crudos.
            let nbits = br.bits(5)?;
            for _ in 0..count {
                out.push(if nbits == 0 { 0 } else { br.signed(nbits)? });
            }
        } else {
            for _ in 0..count {
                let q = br.unary()?;
                let r = if param > 0 { br.bits(param)? as u64 } else { 0 };
                // Zigzag inverso.
                let u = (q << param) | r;
                let v = ((u >> 1) as i64) ^ -((u & 1) as i64);
                out.push(v);
            }
        }
    }
    Ok(out)
}

/// Lee un entero codificado en UTF-8 extendido (hasta 36 bits).
fn read_utf8_number(br: &mut BitReader) -> Result<u64> {
    let first = br.bits(8)? as u8;
    let (len, init) = if first & 0x80 == 0 {
        return Ok(first as u64);
    } else if first & 0xE0 == 0xC0 {
        (2, (first & 0x1F) as u64)
    } else if first & 0xF0 == 0xE0 {
        (3, (first & 0x0F) as u64)
    } else if first & 0xF8 == 0xF0 {
        (4, (first & 0x07) as u64)
    } else if first & 0xFC == 0xF8 {
        (5, (first & 0x03) as u64)
    } else if first & 0xFE == 0xFC {
        (6, (first & 0x01) as u64)
    } else if first == 0xFE {
        (7, 0)
    } else {
        return Err(FlacError::BadHeader("número UTF-8 inválido"));
    };
    let mut v = init;
    for _ in 1..len {
        let b = br.bits(8)? as u8;
        if b & 0xC0 != 0x80 {
            return Err(FlacError::BadHeader("continuación UTF-8 inválida"));
        }
        v = (v << 6) | (b & 0x3F) as u64;
    }
    Ok(v)
}

/// Lector de bits MSB primero sobre un slice, con posición en bits.
struct BitReader<'a> {
    data: &'a [u8],
    bit: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], byte_start: usize) -> Self {
        Self {
            data,
            bit: byte_start * 8,
        }
    }

    fn bits(&mut self, n: u32) -> Result<u32> {
        let mut v: u32 = 0;
        for _ in 0..n {
            let byte = *self.data.get(self.bit >> 3).ok_or(FlacError::Truncated)?;
            let b = (byte >> (7 - (self.bit & 7))) & 1;
            v = (v << 1) | b as u32;
            self.bit += 1;
        }
        Ok(v)
    }

    /// Entero con signo de `n` bits (complemento a dos). `n` puede ser 0.
    fn signed(&mut self, n: u32) -> Result<i64> {
        if n == 0 {
            return Ok(0);
        }
        let v = self.bits(n)? as i64;
        Ok(if v & (1i64 << (n - 1)) != 0 {
            v - (1i64 << n)
        } else {
            v
        })
    }

    /// Cuenta ceros hasta un uno y consume el uno.
    fn unary(&mut self) -> Result<u64> {
        let mut count = 0u64;
        loop {
            if self.bits(1)? == 1 {
                return Ok(count);
            }
            count += 1;
            if count > (1 << 30) {
                return Err(FlacError::Corrupt("código unario demasiado largo"));
            }
        }
    }

    /// Posición en bytes tras alinear al siguiente byte. Solo válido si el
    /// bit actual no está a mitad de byte antes de alinear.
    fn byte_pos_aligned(&mut self) -> Result<usize> {
        self.bit = (self.bit + 7) & !7;
        let pos = self.bit >> 3;
        if pos > self.data.len() {
            return Err(FlacError::Truncated);
        }
        Ok(pos)
    }
}

fn be_u24(d: &[u8], at: usize) -> Result<u32> {
    let b = d.get(at..at + 3).ok_or(FlacError::Truncated)?;
    Ok(((b[0] as u32) << 16) | ((b[1] as u32) << 8) | b[2] as u32)
}

fn be_u16(d: &[u8], at: usize) -> Result<u16> {
    let b = d.get(at..at + 2).ok_or(FlacError::Truncated)?;
    Ok(((b[0] as u16) << 8) | b[1] as u16)
}

/// CRC-8 (polinomio x^8 + x^2 + x + 1, init 0) de la cabecera de frame.
fn crc8(data: &[u8]) -> u8 {
    let mut crc: u8 = 0;
    for &b in data {
        crc ^= b;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 { (crc << 1) ^ 0x07 } else { crc << 1 };
        }
    }
    crc
}

/// CRC-16 (polinomio 0x8005, init 0) del frame completo.
fn crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    for &b in data {
        crc ^= (b as u16) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x8005
            } else {
                crc << 1
            };
        }
    }
    crc
}

/// Comentarios Vorbis del bloque de metadatos tipo 4 (`VORBIS_COMMENT`), como pares clave-valor.
///
/// Solo lee; si el bloque está dañado, devuelve lo que se pudo leer hasta ese punto.
pub fn read_comments(data: &[u8]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if data.len() < 4 || &data[..4] != b"fLaC" {
        return out;
    }
    let mut pos = 4usize;
    while let Some(&head) = data.get(pos) {
        let last = head & 0x80 != 0;
        let kind = head & 0x7F;
        let Ok(len) = be_u24(data, pos + 1) else { break };
        let len = len as usize;
        pos += 4;
        let Some(body) = data.get(pos..pos.saturating_add(len)) else { break };
        if kind == 4 {
            parse_vorbis_comments(body, &mut out);
        }
        pos += len;
        if last {
            break;
        }
    }
    out
}

/// Imagen de un bloque `PICTURE` (tipo 6) de FLAC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlacPicture {
    /// true si es la portada frontal (tipo de imagen 3).
    pub front: bool,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Imagen de los bloques `PICTURE`: la portada frontal si la hay; si no, la primera imagen. Solo lee; un bloque
/// dañado se ignora.
pub fn read_picture(data: &[u8]) -> Option<FlacPicture> {
    if data.len() < 4 || &data[..4] != b"fLaC" {
        return None;
    }
    let mut pos = 4usize;
    let mut found: Option<FlacPicture> = None;
    while let Some(&head) = data.get(pos) {
        let last = head & 0x80 != 0;
        let kind = head & 0x7F;
        let Ok(len) = be_u24(data, pos.checked_add(1)?) else { break };
        let len = len as usize;
        pos = pos.checked_add(4)?;
        let Some(body) = data.get(pos..pos.saturating_add(len)) else { break };
        if kind == 6 {
            if let Some(p) = parse_picture(body) {
                if p.front || found.is_none() {
                    let front = p.front;
                    found = Some(p);
                    if front {
                        break;
                    }
                }
            }
        }
        pos = pos.checked_add(len)?;
        if last {
            break;
        }
    }
    found
}

fn be_u32_at(d: &[u8], at: usize) -> Option<usize> {
    let b = d.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

/// Tipo (u32) · MIME (u32 + texto) · descripción (u32 + texto) · ancho, alto, bits, colores (4 × u32) · datos (u32 + bytes).
fn parse_picture(body: &[u8]) -> Option<FlacPicture> {
    let kind = be_u32_at(body, 0)?;
    let mime_len = be_u32_at(body, 4)?;
    let mime_end = 8usize.checked_add(mime_len)?;
    let mime = std::str::from_utf8(body.get(8..mime_end)?).ok()?.to_owned();
    let desc_len = be_u32_at(body, mime_end)?;
    let after_desc = mime_end.checked_add(4)?.checked_add(desc_len)?;
    let data_len_at = after_desc.checked_add(16)?;
    let data_len = be_u32_at(body, data_len_at)?;
    let start = data_len_at.checked_add(4)?;
    let data = body.get(start..start.checked_add(data_len)?)?.to_vec();
    if data.is_empty() {
        return None;
    }
    Some(FlacPicture { front: kind == 3, mime, data })
}

fn le_u32(d: &[u8], at: usize) -> Option<usize> {
    let b = d.get(at..at.checked_add(4)?)?;
    Some(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
}

fn parse_vorbis_comments(body: &[u8], out: &mut Vec<(String, String)>) {
    let Some(vendor_len) = le_u32(body, 0) else { return };
    let Some(mut pos) = 4usize.checked_add(vendor_len) else { return };
    let Some(n) = le_u32(body, pos) else { return };
    pos += 4;
    for _ in 0..n {
        let Some(len) = le_u32(body, pos) else { return };
        pos += 4;
        let Some(raw) = body.get(pos..pos.saturating_add(len)) else { return };
        pos += len;
        let Ok(texto) = std::str::from_utf8(raw) else { continue };
        if let Some((k, v)) = texto.split_once('=') {
            if !k.is_empty() {
                out.push((k.to_ascii_uppercase(), v.to_owned()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture_block(kind: u32, mime: &str, data: &[u8], last: bool) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(&kind.to_be_bytes());
        body.extend_from_slice(&(mime.len() as u32).to_be_bytes());
        body.extend_from_slice(mime.as_bytes());
        body.extend_from_slice(&3u32.to_be_bytes());
        body.extend_from_slice(b"abc");
        body.extend_from_slice(&[0u8; 16]);
        body.extend_from_slice(&(data.len() as u32).to_be_bytes());
        body.extend_from_slice(data);
        let mut out = vec![6 | if last { 0x80 } else { 0 }];
        let n = body.len() as u32;
        out.extend_from_slice(&[(n >> 16) as u8, (n >> 8) as u8, n as u8]);
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn picture_prefers_front_cover_and_survives_damage() {
        let mut flac = b"fLaC".to_vec();
        flac.extend(picture_block(4, "image/png", b"\x89PNGback", false));
        flac.extend(picture_block(3, "image/jpeg", &[0xFF, 0xD8, 0xFF, 7], true));
        let p = read_picture(&flac).unwrap();
        assert!(p.front);
        assert_eq!(p.mime, "image/jpeg");
        assert_eq!(p.data, vec![0xFF, 0xD8, 0xFF, 7]);
        for cut in 0..flac.len() {
            let _ = read_picture(&flac[..cut]);
        }
        let mut altered = flac.clone();
        for i in 4..altered.len() {
            altered[i] ^= 0xA5;
            let _ = read_picture(&altered);
            altered[i] ^= 0xA5;
        }
        assert!(read_picture(b"RIFF").is_none());
    }

    #[test]
    fn rejects_missing_magic() {
        assert_eq!(decode(b"RIFF....").unwrap_err(), FlacError::BadMagic);
        assert_eq!(decode(b"").unwrap_err(), FlacError::BadMagic);
    }

    #[test]
    fn truncated_stream_is_an_error_not_a_panic() {
        let full = std::fs::read(fixture("st16.flac")).unwrap();
        for cut in [4usize, 8, 20, 40, full.len() / 2] {
            assert!(decode(&full[..cut]).is_err(), "cut={cut}");
        }
    }

    #[test]
    fn crc_known_values() {
        // Vectores conocidos: CRC-8 de "123456789" = 0xF4 (poly 0x07), CRC-16/UMTS-like sin reflejo = 0xFEE8 para este polinomio.
        assert_eq!(crc8(b"123456789"), 0xF4);
        assert_eq!(crc16(b"123456789"), 0xFEE8);
    }

    #[test]
    fn utf8_number_decodes_multibyte() {
        // 0xC3 0xA9 = U+00E9 → valor 0xE9 (así codifica FLAC números de frame).
        let mut br = BitReader::new(&[0xC3, 0xA9], 0);
        assert_eq!(read_utf8_number(&mut br).unwrap(), 0xE9);
    }

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures/flac")
            .join(name)
    }

    /// Compara con el PCM de referencia generado por ffmpeg (exacto).
    fn check(flac: &str, raw: &str, sample_rate: u32, channels: u8, bits: u8, bytes: usize) {
        let data = std::fs::read(fixture(flac)).unwrap();
        let expected = std::fs::read(fixture(raw)).unwrap();
        let pcm = decode(&data).unwrap();
        assert_eq!(pcm.sample_rate, sample_rate);
        assert_eq!(pcm.channels, channels);
        assert_eq!(pcm.bits, bits);

        let mut want = Vec::with_capacity(pcm.samples.len());
        for chunk in expected.chunks_exact(bytes) {
            let v = match bytes {
                2 => i16::from_le_bytes([chunk[0], chunk[1]]) as i32,
                3 => {
                    let u = (chunk[0] as i32) | ((chunk[1] as i32) << 8) | ((chunk[2] as i32) << 16);
                    (u << 8) >> 8 // extender signo de 24 bits
                }
                _ => unreachable!(),
            };
            want.push(v);
        }
        assert_eq!(pcm.samples.len(), want.len(), "número de muestras");
        assert!(pcm.samples == want, "muestras distintas a la referencia");
    }

    #[test]
    fn stereo_16_mid_side_matches_reference() {
        check("st16.flac", "st16.raw", 48_000, 2, 16, 2);
    }

    #[test]
    fn stereo_16_low_compression_matches_reference() {
        check("st16_l0.flac", "st16_l0.raw", 48_000, 2, 16, 2);
    }

    #[test]
    fn mono_16_matches_reference() {
        check("mono16.flac", "mono16.raw", 44_100, 1, 16, 2);
    }

    #[test]
    fn stereo_24_independent_matches_reference() {
        check("st24.flac", "st24.raw", 96_000, 2, 24, 3);
    }

    #[test]
    fn byte_flips_never_panic() {
        // Robustez: cada byte alterado debe dar Ok o Err, nunca pánico.
        // (Primer paso antes del fuzzing con cargo-fuzz.)
        let full = std::fs::read(fixture("st16.flac")).unwrap();
        let mut seed = 0x9E37_79B9_7F4A_7C15u64;
        for _ in 0..2000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let pos = (seed >> 33) as usize % full.len();
            let mask = ((seed >> 20) as u8) | 1;
            let mut d = full.clone();
            d[pos] ^= mask;
            let _ = decode(&d);
        }
    }

    #[test]
    fn corrupted_frame_is_caught_by_crc() {
        let mut data = std::fs::read(fixture("st16.flac")).unwrap();
        // Cambiar un byte dentro del primer frame de audio.
        let idx = data.len() / 2;
        data[idx] ^= 0x40;
        assert!(decode(&data).is_err());
    }
}
