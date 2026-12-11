//! Lector de contenedores MP4 / MOV / 3GP (ISO BMFF), propio, para convertir vídeos a `.mmpt5`. Solo lee: qué pista
//! de vídeo hay, con qué códec y tamaño, cómo está girada, y dónde está cada fotograma y cuándo se muestra.
//! Decodificar H.264/H.265 lo hace quien llama (en Stone, el decodificador del teléfono, solo para convertir); el
//! sonido lo lee [`crate::con_perdida`]. Escrito desde la especificación ISO/IEC 14496-12 (vino de Stone).
//!
//! No admite MP4 fragmentado (`moof`): ese caso se informa como [`Mp4Error::Fragmented`].

use std::io::{Read, Seek, SeekFrom};

/// Por qué no se pudo leer un MP4.
#[derive(Debug, PartialEq, Eq)]
pub enum Mp4Error {
    Io(String),
    NotMp4,
    Fragmented,
    NoVideo,
    Unsupported(String),
    Damaged(&'static str),
}

impl std::fmt::Display for Mp4Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Mp4Error::Io(e) => write!(f, "no se pudo leer: {e}"),
            Mp4Error::NotMp4 => write!(f, "no es un MP4"),
            Mp4Error::Fragmented => write!(f, "MP4 fragmentado (aún no lo lee el motor)"),
            Mp4Error::NoVideo => write!(f, "no tiene pista de video"),
            Mp4Error::Unsupported(c) => write!(f, "códec de video {c} no admitido"),
            Mp4Error::Damaged(what) => write!(f, "MP4 dañado ({what})"),
        }
    }
}

fn io(e: std::io::Error) -> Mp4Error {
    Mp4Error::Io(e.to_string())
}

/// Tamaño máximo de un fotograma comprimido (un 4K intra ronda pocos MB).
pub const MAX_SAMPLE: u32 = 64 * 1024 * 1024;

/// Un fotograma de la pista de video, en orden de decodificación.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub offset: u64,
    pub size: u32,
    /// Instante en que se muestra, en microsegundos (ya con la lista de edición aplicada).
    pub pts_us: i64,
    /// Fotograma clave: se puede empezar a decodificar desde aquí.
    pub sync: bool,
}

/// La pista de video, lista para el decodificador del teléfono.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoTrack {
    /// Tipo MIME de Android (`video/avc`, `video/hevc`, …).
    pub mime: &'static str,
    pub codec: String,
    pub width: u32,
    pub height: u32,
    /// Giro en grados en el sentido de las agujas del reloj, como lo entiende Android (`rotation-degrees`).
    pub rotation: u32,
    /// Datos de configuración del códec (`csd-0`, `csd-1`), con códigos de inicio Annex-B si es H.264/H.265.
    pub csd: Vec<Vec<u8>>,
    /// Bytes del prefijo de longitud de cada NAL (H.264/H.265); `None` si las muestras se pasan tal cual.
    pub nal_length: Option<u8>,
    pub samples: Vec<Sample>,
    pub duration_us: i64,
}

/// Lo que el motor necesita saber de un MP4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mp4Info {
    pub video: VideoTrack,
    pub has_audio: bool,
    pub duration_ms: u64,
}

impl VideoTrack {
    /// Tamaño tal como se ve (girado 90/270 → ancho y alto intercambiados).
    pub fn display_size(&self) -> (u32, u32) {
        if self.rotation % 180 == 90 { (self.height, self.width) } else { (self.width, self.height) }
    }

    /// Índice del último fotograma clave que se muestra en `pts_us` o antes (por donde empezar tras un salto).
    pub fn sync_before(&self, pts_us: i64) -> usize {
        let mut best = 0;
        for (i, s) in self.samples.iter().enumerate() {
            if s.sync {
                if s.pts_us <= pts_us {
                    best = i;
                } else {
                    break;
                }
            }
        }
        best
    }

    /// Lee el fotograma `s` en `out`, convertido a Annex-B (00 00 00 01) cuando el códec lo necesita.
    pub fn read_sample<R: Read + Seek>(&self, input: &mut R, s: &Sample, out: &mut Vec<u8>) -> Result<(), Mp4Error> {
        if s.size > MAX_SAMPLE {
            return Err(Mp4Error::Damaged("fotograma enorme"));
        }
        let mut raw = vec![0u8; s.size as usize];
        input.seek(SeekFrom::Start(s.offset)).map_err(io)?;
        input.read_exact(&mut raw).map_err(io)?;
        out.clear();
        let Some(n) = self.nal_length else {
            out.extend_from_slice(&raw);
            return Ok(());
        };
        let n = n as usize;
        let mut pos = 0;
        while pos + n <= raw.len() {
            let len = raw[pos..pos + n].iter().fold(0usize, |acc, b| (acc << 8) | *b as usize);
            pos += n;
            if len == 0 || pos + len > raw.len() {
                break;
            }
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(&raw[pos..pos + len]);
            pos += len;
        }
        Ok(())
    }
}

// ── Cajas ─────────────────────────────────────────────────────────────────────────────────────────────────

struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bytes<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }
    fn take(&mut self, n: usize) -> Result<&'a [u8], Mp4Error> {
        let end = self.pos.checked_add(n).filter(|e| *e <= self.data.len()).ok_or(Mp4Error::Damaged("caja corta"))?;
        let s = &self.data[self.pos..end];
        self.pos = end;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, Mp4Error> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, Mp4Error> {
        let b = self.take(2)?;
        Ok(u16::from_be_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Result<u32, Mp4Error> {
        let b = self.take(4)?;
        Ok(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64, Mp4Error> {
        let b = self.take(8)?;
        Ok(u64::from_be_bytes(b.try_into().unwrap_or_default()))
    }
    fn skip(&mut self, n: usize) -> Result<(), Mp4Error> {
        self.take(n).map(|_| ())
    }
}

/// Recorre las cajas hijas de `data`: `(tipo, contenido)`.
fn boxes(data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    let mut pos = 0usize;
    std::iter::from_fn(move || {
        if pos + 8 > data.len() {
            return None;
        }
        let size32 = u32::from_be_bytes(data[pos..pos + 4].try_into().ok()?) as usize;
        let kind: [u8; 4] = data[pos + 4..pos + 8].try_into().ok()?;
        let (header, size) = match size32 {
            1 => {
                if pos + 16 > data.len() {
                    return None;
                }
                (16, u64::from_be_bytes(data[pos + 8..pos + 16].try_into().ok()?) as usize)
            }
            0 => (8, data.len() - pos),
            n => (8, n),
        };
        if size < header || pos.checked_add(size).is_none_or(|e| e > data.len()) {
            return None;
        }
        let body = &data[pos + header..pos + size];
        pos += size;
        Some((kind, body))
    })
}

fn child<'a>(data: &'a [u8], kind: &[u8; 4]) -> Option<&'a [u8]> {
    boxes(data).find(|(k, _)| k == kind).map(|(_, b)| b)
}

/// Encuentra `moov` (puede estar antes o después de los datos) y lo lee entero.
fn read_moov<R: Read + Seek>(input: &mut R) -> Result<Vec<u8>, Mp4Error> {
    let end = input.seek(SeekFrom::End(0)).map_err(io)?;
    let mut pos = 0u64;
    let mut first = true;
    while pos + 8 <= end {
        input.seek(SeekFrom::Start(pos)).map_err(io)?;
        let mut head = [0u8; 16];
        input.read_exact(&mut head[..8]).map_err(io)?;
        let size32 = u32::from_be_bytes([head[0], head[1], head[2], head[3]]) as u64;
        let kind = [head[4], head[5], head[6], head[7]];
        if first && !matches!(&kind, b"ftyp" | b"moov" | b"mdat" | b"free" | b"skip" | b"wide" | b"pnot") {
            return Err(Mp4Error::NotMp4);
        }
        first = false;
        let (header, size) = match size32 {
            1 => {
                input.read_exact(&mut head[8..16]).map_err(io)?;
                (16, u64::from_be_bytes(head[8..16].try_into().unwrap_or_default()))
            }
            0 => (8, end - pos),
            n => (8, n),
        };
        if size < header {
            return Err(Mp4Error::Damaged("tamaño de caja"));
        }
        match &kind {
            b"moov" => {
                let len = usize::try_from(size - header).map_err(|_| Mp4Error::Damaged("moov enorme"))?;
                if len > 256 * 1024 * 1024 {
                    return Err(Mp4Error::Damaged("moov enorme"));
                }
                let mut moov = vec![0u8; len];
                input.read_exact(&mut moov).map_err(io)?;
                return Ok(moov);
            }
            b"moof" => return Err(Mp4Error::Fragmented),
            _ => {}
        }
        pos = pos.checked_add(size).ok_or(Mp4Error::Damaged("tamaño de caja"))?;
    }
    Err(Mp4Error::NotMp4)
}

/// Lee la pista de video (la primera) y si hay sonido.
pub fn probe<R: Read + Seek>(input: &mut R) -> Result<Mp4Info, Mp4Error> {
    let moov = read_moov(input)?;
    if child(&moov, b"mvex").is_some() {
        return Err(Mp4Error::Fragmented);
    }
    let movie_timescale = child(&moov, b"mvhd").map(mvhd_timescale).transpose()?.unwrap_or(1000).max(1);
    let mut video = None;
    let mut has_audio = false;
    let mut unsupported = None;
    for (kind, trak) in boxes(&moov) {
        if &kind != b"trak" {
            continue;
        }
        let Some(mdia) = child(trak, b"mdia") else { continue };
        let handler = child(mdia, b"hdlr").and_then(|h| h.get(8..12)).unwrap_or_default();
        match handler {
            b"soun" => has_audio = true,
            b"vide" if video.is_none() => match video_track(trak, mdia, movie_timescale) {
                Ok(v) => video = Some(v),
                Err(Mp4Error::Unsupported(c)) => unsupported = Some(c),
                Err(e) => return Err(e),
            },
            _ => {}
        }
    }
    let video = match (video, unsupported) {
        (Some(v), _) => v,
        (None, Some(c)) => return Err(Mp4Error::Unsupported(c)),
        (None, None) => return Err(Mp4Error::NoVideo),
    };
    let duration_ms = (video.duration_us.max(0) / 1000) as u64;
    Ok(Mp4Info { video, has_audio, duration_ms })
}

fn full_box(data: &[u8]) -> Result<(u8, Bytes<'_>), Mp4Error> {
    let mut b = Bytes::new(data);
    let version = b.u8()?;
    b.skip(3)?;
    Ok((version, b))
}

fn mvhd_timescale(data: &[u8]) -> Result<u32, Mp4Error> {
    let (version, mut b) = full_box(data)?;
    b.skip(if version == 1 { 16 } else { 8 })?;
    b.u32()
}

fn video_track(trak: &[u8], mdia: &[u8], movie_timescale: u32) -> Result<VideoTrack, Mp4Error> {
    let rotation = child(trak, b"tkhd").map(tkhd_rotation).transpose()?.unwrap_or(0);
    let (timescale, _) = {
        let (version, mut b) = full_box(child(mdia, b"mdhd").ok_or(Mp4Error::Damaged("sin mdhd"))?)?;
        b.skip(if version == 1 { 16 } else { 8 })?;
        let ts = b.u32()?.max(1);
        let dur = if version == 1 { b.u64()? } else { b.u32()? as u64 };
        (ts, dur)
    };
    let stbl = child(mdia, b"minf").and_then(|m| child(m, b"stbl")).ok_or(Mp4Error::Damaged("sin stbl"))?;
    let entry = stsd_entry(child(stbl, b"stsd").ok_or(Mp4Error::Damaged("sin stsd"))?)?;
    let (codec_type, entry_body) = entry;
    let codec = String::from_utf8_lossy(&codec_type).into_owned();
    let mut v = Bytes::new(entry_body);
    v.skip(6 + 2 + 16)?;
    let width = v.u16()? as u32;
    let height = v.u16()? as u32;
    let extensions = entry_body.get(78..).unwrap_or_default();
    let (mime, csd, nal_length) = codec_config(&codec_type, extensions).ok_or_else(|| Mp4Error::Unsupported(codec.clone()))?;
    let (media_offset, empty_us) = child(trak, b"edts").and_then(|e| child(e, b"elst")).map(|e| edit_list(e, movie_timescale))
        .transpose()?.unwrap_or((0, 0));
    let samples = sample_table(stbl, timescale, media_offset, empty_us)?;
    if samples.is_empty() {
        return Err(Mp4Error::Damaged("sin fotogramas"));
    }
    let frame_us = samples.iter().map(|s| s.pts_us).max().unwrap_or(0);
    let last_delta = {
        let mut sorted: Vec<i64> = samples.iter().map(|s| s.pts_us).collect();
        sorted.sort_unstable();
        sorted.windows(2).last().map_or(0, |w| w[1] - w[0])
    };
    Ok(VideoTrack { mime, codec, width, height, rotation, csd, nal_length, samples, duration_us: frame_us + last_delta })
}

/// Giro de la matriz de `tkhd`, en grados horarios (igual que el extractor de Android).
fn tkhd_rotation(data: &[u8]) -> Result<u32, Mp4Error> {
    let (version, mut b) = full_box(data)?;
    b.skip(if version == 1 { 32 } else { 20 })?; // fechas, id, reservado, duración
    b.skip(8 + 2 + 2 + 2 + 2)?; // reservado, capa, grupo, volumen, reservado
    let a = b.u32()? as i32;
    let bb = b.u32()? as i32;
    b.skip(4)?;
    let c = b.u32()? as i32;
    let d = b.u32()? as i32;
    const ONE: i32 = 0x10000;
    Ok(match (a, bb, c, d) {
        (0, ONE, x, 0) if x == -ONE => 90,
        (x, 0, 0, y) if x == -ONE && y == -ONE => 180,
        (0, x, ONE, 0) if x == -ONE => 270,
        _ => 0,
    })
}

fn stsd_entry(data: &[u8]) -> Result<([u8; 4], &[u8]), Mp4Error> {
    let (_, mut b) = full_box(data)?;
    if b.u32()? == 0 {
        return Err(Mp4Error::Damaged("stsd vacío"));
    }
    boxes(&data[8..]).next().ok_or(Mp4Error::Damaged("stsd"))
}

/// MIME de Android, `csd-*` y tamaño del prefijo NAL de cada códec admitido.
type CodecConfig = (&'static str, Vec<Vec<u8>>, Option<u8>);

fn codec_config(kind: &[u8; 4], extensions: &[u8]) -> Option<CodecConfig> {
    const START: [u8; 4] = [0, 0, 0, 1];
    match kind {
        b"avc1" | b"avc3" => {
            let Some(avcc) = child(extensions, b"avcC") else {
                return (kind == b"avc3").then(|| ("video/avc", Vec::new(), Some(4)));
            };
            let mut b = Bytes::new(avcc);
            b.skip(4).ok()?;
            let nal = (b.u8().ok()? & 0x3) + 1;
            let mut sps = Vec::new();
            for _ in 0..(b.u8().ok()? & 0x1f) {
                let len = b.u16().ok()? as usize;
                sps.extend_from_slice(&START);
                sps.extend_from_slice(b.take(len).ok()?);
            }
            let mut pps = Vec::new();
            for _ in 0..b.u8().ok()? {
                let len = b.u16().ok()? as usize;
                pps.extend_from_slice(&START);
                pps.extend_from_slice(b.take(len).ok()?);
            }
            Some(("video/avc", vec![sps, pps], Some(nal)))
        }
        b"hvc1" | b"hev1" => {
            let Some(hvcc) = child(extensions, b"hvcC") else {
                return (kind == b"hev1").then(|| ("video/hevc", Vec::new(), Some(4)));
            };
            let mut b = Bytes::new(hvcc);
            b.skip(21).ok()?;
            let nal = (b.u8().ok()? & 0x3) + 1;
            let mut csd = Vec::new();
            for _ in 0..b.u8().ok()? {
                b.u8().ok()?;
                for _ in 0..b.u16().ok()? {
                    let len = b.u16().ok()? as usize;
                    csd.extend_from_slice(&START);
                    csd.extend_from_slice(b.take(len).ok()?);
                }
            }
            Some(("video/hevc", vec![csd], Some(nal)))
        }
        b"vp09" => Some(("video/x-vnd.on2.vp9", Vec::new(), None)),
        b"av01" => Some(("video/av01", child(extensions, b"av1C").map(|c| vec![c.to_vec()]).unwrap_or_default(), None)),
        b"mp4v" => Some(("video/mp4v-es", child(extensions, b"esds").and_then(esds_config).map(|c| vec![c]).unwrap_or_default(), None)),
        b"s263" | b"h263" => Some(("video/3gpp", Vec::new(), None)),
        _ => None,
    }
}

/// `DecoderSpecificInfo` de una caja `esds` (MPEG-4 parte 2).
fn esds_config(data: &[u8]) -> Option<Vec<u8>> {
    let mut b = Bytes::new(data.get(4..)?);
    let descriptor = |b: &mut Bytes| -> Option<(u8, usize)> {
        let tag = b.u8().ok()?;
        let mut len = 0usize;
        for _ in 0..4 {
            let c = b.u8().ok()?;
            len = (len << 7) | (c & 0x7f) as usize;
            if c & 0x80 == 0 {
                break;
            }
        }
        Some((tag, len))
    };
    let (tag, _) = descriptor(&mut b)?;
    if tag != 3 {
        return None;
    }
    b.skip(2).ok()?;
    let flags = b.u8().ok()?;
    if flags & 0x80 != 0 { b.skip(2).ok()?; }
    if flags & 0x40 != 0 { let n = b.u8().ok()? as usize; b.skip(n).ok()?; }
    if flags & 0x20 != 0 { b.skip(2).ok()?; }
    let (tag, _) = descriptor(&mut b)?;
    if tag != 4 {
        return None;
    }
    b.skip(13).ok()?;
    let (tag, len) = descriptor(&mut b)?;
    (tag == 5).then(|| b.take(len).ok().map(|s| s.to_vec())).flatten()
}

/// Primera edición con medios: desde qué instante de la pista empieza (en su escala) y el retraso inicial (µs).
fn edit_list(data: &[u8], movie_timescale: u32) -> Result<(i64, i64), Mp4Error> {
    let (version, mut b) = full_box(data)?;
    let mut empty_us = 0i64;
    for _ in 0..b.u32()? {
        let (duration, media_time) = if version == 1 { (b.u64()? as i64, b.u64()? as i64) } else { (b.u32()? as i64, b.u32()? as i32 as i64) };
        b.skip(4)?;
        if media_time == -1 {
            empty_us += duration * 1_000_000 / movie_timescale as i64;
        } else {
            return Ok((media_time, empty_us));
        }
    }
    Ok((0, empty_us))
}

fn sample_table(stbl: &[u8], timescale: u32, media_offset: i64, empty_us: i64) -> Result<Vec<Sample>, Mp4Error> {
    let damaged = Mp4Error::Damaged;
    // Tamaños.
    let sizes: Vec<u32> = if let Some(stsz) = child(stbl, b"stsz") {
        let (_, mut b) = full_box(stsz)?;
        let uniform = b.u32()?;
        let count = b.u32()? as usize;
        if count > 50_000_000 { return Err(damaged("demasiados fotogramas")); }
        if uniform != 0 { vec![uniform; count] } else { (0..count).map(|_| b.u32()).collect::<Result<_, _>>()? }
    } else if let Some(stz2) = child(stbl, b"stz2") {
        let (_, mut b) = full_box(stz2)?;
        b.skip(3)?;
        let field = b.u8()?;
        let count = b.u32()? as usize;
        match field {
            16 => (0..count).map(|_| b.u16().map(u32::from)).collect::<Result<_, _>>()?,
            8 => (0..count).map(|_| b.u8().map(u32::from)).collect::<Result<_, _>>()?,
            4 => {
                let mut v = Vec::with_capacity(count);
                for _ in 0..count.div_ceil(2) {
                    let x = b.u8()?;
                    v.push((x >> 4) as u32);
                    v.push((x & 0xf) as u32);
                }
                v.truncate(count);
                v
            }
            _ => return Err(damaged("stz2")),
        }
    } else {
        return Err(damaged("sin tamaños"));
    };
    // Trozos.
    let chunks: Vec<u64> = if let Some(stco) = child(stbl, b"stco") {
        let (_, mut b) = full_box(stco)?;
        (0..b.u32()?).map(|_| b.u32().map(u64::from)).collect::<Result<_, _>>()?
    } else if let Some(co64) = child(stbl, b"co64") {
        let (_, mut b) = full_box(co64)?;
        (0..b.u32()?).map(|_| b.u64()).collect::<Result<_, _>>()?
    } else {
        return Err(damaged("sin trozos"));
    };
    let stsc: Vec<(u32, u32)> = {
        let (_, mut b) = full_box(child(stbl, b"stsc").ok_or(damaged("sin stsc"))?)?;
        (0..b.u32()?).map(|_| -> Result<(u32, u32), Mp4Error> { let first = b.u32()?; let n = b.u32()?; b.skip(4)?; Ok((first, n)) })
            .collect::<Result<_, _>>()?
    };
    let mut offsets = Vec::with_capacity(sizes.len());
    for (ci, chunk_offset) in chunks.iter().enumerate() {
        let chunk_no = ci as u32 + 1;
        let per = stsc.iter().rev().find(|(first, _)| *first <= chunk_no).map_or(0, |(_, n)| *n);
        let mut off = *chunk_offset;
        for _ in 0..per {
            let Some(size) = sizes.get(offsets.len()) else { break };
            offsets.push(off);
            off += *size as u64;
        }
    }
    if offsets.len() != sizes.len() {
        return Err(damaged("tabla de trozos"));
    }
    // Tiempos.
    let mut dts = Vec::with_capacity(sizes.len());
    {
        let (_, mut b) = full_box(child(stbl, b"stts").ok_or(damaged("sin stts"))?)?;
        let mut t = 0i64;
        for _ in 0..b.u32()? {
            let count = b.u32()?;
            let delta = b.u32()? as i64;
            for _ in 0..count {
                if dts.len() == sizes.len() { break; }
                dts.push(t);
                t = t.saturating_add(delta);
            }
        }
        while dts.len() < sizes.len() { dts.push(t); }
    }
    let mut pts = dts.clone();
    if let Some(ctts) = child(stbl, b"ctts") {
        let (version, mut b) = full_box(ctts)?;
        let mut i = 0usize;
        for _ in 0..b.u32()? {
            let count = b.u32()?;
            let raw = b.u32()?;
            let offset = if version == 1 { raw as i32 as i64 } else { raw as i64 };
            for _ in 0..count {
                let Some(p) = pts.get_mut(i) else { break };
                *p = p.saturating_add(offset);
                i += 1;
            }
        }
    }
    let sync: Option<Vec<u32>> = child(stbl, b"stss").map(|stss| -> Result<Vec<u32>, Mp4Error> {
        let (_, mut b) = full_box(stss)?;
        (0..b.u32()?).map(|_| b.u32()).collect()
    }).transpose()?;
    let to_us = |t: i64| {
        let us = (t as i128 - media_offset as i128) * 1_000_000 / timescale as i128 + empty_us as i128;
        us.clamp(i64::MIN as i128 / 2, i64::MAX as i128 / 2) as i64
    };
    let mut sync_iter = sync.as_ref().map(|s| s.iter().peekable());
    Ok((0..sizes.len())
        .map(|i| {
            let is_sync = match sync_iter.as_mut() {
                None => true,
                Some(it) => {
                    while it.peek().is_some_and(|n| (**n as usize) < i + 1) { it.next(); }
                    it.peek().is_some_and(|n| **n as usize == i + 1)
                }
            };
            Sample { offset: offsets[i], size: sizes[i], pts_us: to_us(pts[i]), sync: is_sync }
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;

    fn open(name: &str) -> File {
        File::open(format!("{}/tests/fixtures/mp4/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// Referencia: `ffprobe -show_entries packet=pts_time,size,pos,flags` de los mismos archivos.
    #[test]
    fn h264_matches_ffprobe() {
        let info = probe(&mut open("h264_aac.mp4")).unwrap();
        let v = &info.video;
        assert_eq!((v.mime, v.width, v.height, v.rotation), ("video/avc", 160, 120, 0));
        assert!(info.has_audio);
        assert_eq!(info.duration_ms, 1000);
        assert_eq!(v.samples.len(), 10);
        let pts: Vec<i64> = v.samples.iter().map(|s| s.pts_us / 1000).collect();
        assert_eq!(pts, [0, 100, 200, 400, 300, 500, 600, 700, 800, 900]);
        assert_eq!((v.samples[0].offset, v.samples[0].size), (48, 2661));
        assert_eq!((v.samples[5].offset, v.samples[5].size), (4620, 2140));
        let sync: Vec<usize> = v.samples.iter().enumerate().filter(|(_, s)| s.sync).map(|(i, _)| i).collect();
        assert_eq!(sync, [0, 5]);
        assert_eq!(v.csd.len(), 2);
        assert!(v.csd[0].starts_with(&[0, 0, 0, 1, 0x67]), "SPS");
        assert!(v.csd[1].starts_with(&[0, 0, 0, 1, 0x68]), "PPS");
        assert_eq!(v.sync_before(450_000), 0);
        assert_eq!(v.sync_before(500_000), 5);
        assert_eq!(v.sync_before(950_000), 5);
    }

    #[test]
    fn samples_become_annex_b() {
        let mut f = open("h264_aac.mp4");
        let info = probe(&mut f).unwrap();
        let mut out = Vec::new();
        info.video.read_sample(&mut f, &info.video.samples[0], &mut out).unwrap();
        assert!(out.starts_with(&[0, 0, 0, 1]));
        assert_eq!(out.len(), 2661, "con prefijos de 4 bytes el tamaño no cambia");
        // Cada NAL empieza con un código de inicio: ningún prefijo de longitud queda dentro.
        let starts = out.windows(4).filter(|w| *w == [0, 0, 0, 1]).count();
        assert!(starts >= 1);
    }

    #[test]
    fn hevc_with_rotation_and_no_audio() {
        let info = probe(&mut open("hevc_rot.mp4")).unwrap();
        let v = &info.video;
        assert_eq!((v.mime, v.codec.as_str()), ("video/hevc", "hvc1"));
        // ffmpeg -display_rotation 90 gira en sentido antihorario: Android lo lee como 270.
        assert_eq!(v.rotation, 270);
        assert_eq!(v.display_size(), (120, 160));
        assert!(!info.has_audio);
        assert_eq!(v.samples.len(), 10);
        assert_eq!((v.samples[1].pts_us / 1000, v.samples[1].offset, v.samples[1].size), (200, 1535, 182));
        assert_eq!(v.csd.len(), 1);
        // Tipos de NAL tras cada código de inicio: VPS (32), SPS (33), PPS (34) y, de x265, un SEI (39).
        let types: Vec<u8> = v.csd[0].windows(5).filter(|w| w[..4] == [0, 0, 0, 1]).map(|w| (w[4] >> 1) & 0x3f).collect();
        assert_eq!(&types[..3], [32, 33, 34]);
    }

    #[test]
    fn fragmented_and_garbage_are_refused() {
        assert_eq!(probe(&mut open("frag.mp4")), Err(Mp4Error::Fragmented));
        assert_eq!(probe(&mut std::io::Cursor::new(b"hola, esto no es un video".to_vec())), Err(Mp4Error::NotMp4));
        // MP4 cortado a la mitad: error, nunca un cierre.
        let mut half = Vec::new();
        open("h264_aac.mp4").read_to_end(&mut half).unwrap();
        half.truncate(half.len() / 2);
        assert!(probe(&mut std::io::Cursor::new(half)).is_err());
    }

    #[test]
    fn audio_of_a_video_is_read_by_the_audio_decoder() {
        let pcm = crate::con_perdida::decodifica_archivo(open("h264_aac.mp4"), "mp4").unwrap();
        assert_eq!((pcm.sample_rate, pcm.channels), (44_100, 2));
    }

    #[test]
    fn altered_bytes_never_panic() {
        let mut data = Vec::new();
        open("h264_aac.mp4").read_to_end(&mut data).unwrap();
        let mut s = 17u32;
        for _ in 0..3000 {
            let mut m = data.clone();
            for _ in 0..4 {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                let i = s as usize % m.len();
                m[i] = (s >> 8) as u8;
            }
            if let Ok(info) = probe(&mut std::io::Cursor::new(&m)) {
                let mut out = Vec::new();
                for sample in info.video.samples.iter().take(3) {
                    let _ = info.video.read_sample(&mut std::io::Cursor::new(&m), sample, &mut out);
                }
            }
        }
    }
}
