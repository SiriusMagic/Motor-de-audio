//! Contenedor MMPT v2: cabecera fija, bloques con tipo y tabla de bloques.
//!
//! Formato (especificación en `FUTURO.md` §8):
//!
//! ```text
//! [Cabecera 32 B]  "MMPT" · versión 2 · perfil (2 música | 5 vídeo) · banderas u16
//!                  · número de bloques u32 · desplazamiento de la tabla u64
//!                  · desplazamiento de HEAD u64 (0 si no hay) · CRC32 de los 28 bytes anteriores
//! [HEAD]           ficha rápida, dentro de los primeros 4 KB
//! [bloques]        cada uno: cabecera 16 B (tipo, banderas, versión, longitud u64) + carga
//! [tabla]          por bloque: tipo[4] · desplazamiento u64 · longitud u64 · CRC32 de la carga
//! ```
//!
//! La tabla va al final por defecto. Con la bandera `FLAG_TABLE_FIRST` va justo tras la
//! cabecera (como el *faststart* de MP4), para streaming.
//!
//! Reglas de lectura:
//! - Todo desplazamiento y longitud se comprueba contra el tamaño del archivo; nunca hay `panic`.
//! - Un bloque no crítico desconocido se salta. Uno crítico desconocido deja la pista sin reproducir.
//! - Un bloque con CRC incorrecto es error.
//!
//! Sin dependencias externas. El CRC32 es propio (polinomio IEEE, el mismo que usa ZIP).

use crate::container::{self, MAGIC};

/// Versión de este contenedor.
pub const VERSION: u8 = 2;
/// Longitud de la cabecera fija.
pub const HEADER_LEN: usize = 32;
/// Longitud de la cabecera de cada bloque.
pub const BLOCK_HEADER_LEN: usize = 16;
/// Longitud de cada entrada de la tabla.
pub const ENTRY_LEN: usize = 24;
/// HEAD debe quedar dentro de estos bytes del archivo.
pub const HEAD_WINDOW: usize = 4096;

/// Perfil música.
pub const PROFILE_MUSIC: u8 = 2;
/// Perfil vídeo.
pub const PROFILE_VIDEO: u8 = 5;

/// La tabla va justo tras la cabecera (streaming).
pub const FLAG_TABLE_FIRST: u16 = 1;

/// Banderas de bloque.
pub const BLOCK_CRITICAL: u8 = 1;
pub const BLOCK_COMPRESSED: u8 = 2;
pub const BLOCK_PRIVATE: u8 = 4;

/// Tipos de bloque que este lector conoce.
pub const KNOWN_TYPES: [[u8; 4]; 15] = [
    *b"HEAD", *b"TRAK", *b"AUDF", *b"VIDF", *b"SEEK", *b"TAGS", *b"PICT", *b"THMB", *b"LYRC",
    *b"SUBT", *b"CHAP", *b"LOUD", *b"WAVE", *b"HASH", *b"ORIG",
];

/// Tipos que son críticos: sin ellos la pista no se reproduce.
/// Errores de lectura o escritura de MMPT v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum V2Error {
    BadMagic,
    UnsupportedVersion(u8),
    BadProfile(u8),
    Truncated,
    HeaderCrc,
    BadTable(&'static str),
    BadBlock { ty: [u8; 4], reason: &'static str },
    HeadOutsideWindow,
    BadType,
    TooManyBlocks,
    /// Error al leer un contenedor v1 desde `open_any`.
    V1(container::ContainerError),
}

impl std::fmt::Display for V2Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            V2Error::BadMagic => write!(f, "no es un archivo MMPT"),
            V2Error::UnsupportedVersion(v) => write!(f, "versión {v} no soportada aquí"),
            V2Error::BadProfile(p) => write!(f, "perfil {p} no válido"),
            V2Error::Truncated => write!(f, "archivo truncado"),
            V2Error::HeaderCrc => write!(f, "CRC de la cabecera incorrecto"),
            V2Error::BadTable(m) => write!(f, "tabla de bloques inválida: {m}"),
            V2Error::BadBlock { ty, reason } => {
                write!(f, "bloque {} inválido: {reason}", String::from_utf8_lossy(ty))
            }
            V2Error::HeadOutsideWindow => write!(f, "HEAD fuera de los primeros 4 KB"),
            V2Error::BadType => write!(f, "tipo de bloque no válido (cuatro letras mayúsculas o dígitos)"),
            V2Error::TooManyBlocks => write!(f, "demasiados bloques"),
            V2Error::V1(e) => write!(f, "contenedor v1: {e}"),
        }
    }
}

impl std::error::Error for V2Error {}

pub type Result<T> = std::result::Result<T, V2Error>;

/// Un bloque: tipo, banderas, versión del bloque y su carga.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block<'a> {
    pub ty: [u8; 4],
    pub flags: u8,
    pub version: u8,
    pub payload: &'a [u8],
}

impl Block<'_> {
    /// `true` si el bloque tiene la bandera crítica.
    pub fn is_critical(&self) -> bool {
        self.flags & BLOCK_CRITICAL != 0
    }
}

/// Un contenedor v2 abierto y validado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mmpt2<'a> {
    profile: u8,
    flags: u16,
    blocks: Vec<Block<'a>>,
}

impl<'a> Mmpt2<'a> {
    /// Abre y valida un contenedor v2. No decodifica ninguna carga.
    pub fn open(data: &'a [u8]) -> Result<Self> {
        if data.len() < 4 || &data[..4] != MAGIC {
            return Err(V2Error::BadMagic);
        }
        if data.len() < HEADER_LEN {
            return Err(V2Error::Truncated);
        }
        if data[4] != VERSION {
            return Err(V2Error::UnsupportedVersion(data[4]));
        }
        let profile = data[5];
        if profile != PROFILE_MUSIC && profile != PROFILE_VIDEO {
            return Err(V2Error::BadProfile(profile));
        }
        if crc32(&data[..28]) != read_u32(data, 28) {
            return Err(V2Error::HeaderCrc);
        }
        let flags = read_u16(data, 6);
        let count = read_u32(data, 8) as usize;
        let table_off = read_u64(data, 12);
        let head_off = read_u64(data, 20);

        let table_off = to_usize(table_off).ok_or(V2Error::BadTable("desplazamiento fuera del archivo"))?;
        if table_off < HEADER_LEN {
            return Err(V2Error::BadTable("tabla dentro de la cabecera"));
        }
        let table_len = count.checked_mul(ENTRY_LEN).ok_or(V2Error::TooManyBlocks)?;
        table_off
            .checked_add(table_len)
            .filter(|&e| e <= data.len())
            .ok_or(V2Error::Truncated)?;

        let mut blocks = Vec::with_capacity(count.min(1024));
        let mut offsets = Vec::with_capacity(count.min(1024));
        for i in 0..count {
            let e = table_off + i * ENTRY_LEN;
            let ty = [data[e], data[e + 1], data[e + 2], data[e + 3]];
            let off = to_usize(read_u64(data, e + 4)).ok_or(V2Error::BadTable("bloque fuera del archivo"))?;
            let len = to_usize(read_u64(data, e + 12)).ok_or(V2Error::BadTable("bloque fuera del archivo"))?;
            let crc = read_u32(data, e + 20);
            blocks.push(read_block(data, ty, off, len, crc)?);
            offsets.push(off);
        }

        if head_off != 0 {
            let head_off = to_usize(head_off).ok_or(V2Error::BadTable("HEAD fuera del archivo"))?;
            let i = blocks
                .iter()
                .position(|b| b.ty == *b"HEAD")
                .ok_or(V2Error::BadTable("HEAD anunciado y ausente"))?;
            if offsets[i] != head_off {
                return Err(V2Error::BadTable("HEAD no coincide con la tabla"));
            }
            if offsets[i] + BLOCK_HEADER_LEN + blocks[i].payload.len() > HEAD_WINDOW {
                return Err(V2Error::HeadOutsideWindow);
            }
        }

        Ok(Mmpt2 { profile, flags, blocks })
    }

    /// Perfil del archivo: 2 (música) o 5 (vídeo).
    pub fn profile(&self) -> u8 {
        self.profile
    }

    /// Banderas de cabecera.
    pub fn flags(&self) -> u16 {
        self.flags
    }

    /// Todos los bloques, en el orden de la tabla.
    pub fn blocks(&self) -> &[Block<'a>] {
        &self.blocks
    }

    /// Primer bloque de ese tipo.
    pub fn block(&self, ty: [u8; 4]) -> Option<&Block<'a>> {
        self.blocks.iter().find(|b| b.ty == ty)
    }

    /// Tipos críticos que este lector no conoce. Si hay alguno, la pista no se reproduce.
    pub fn unknown_critical(&self) -> Vec<[u8; 4]> {
        self.blocks
            .iter()
            .filter(|b| b.is_critical() && !KNOWN_TYPES.contains(&b.ty))
            .map(|b| b.ty)
            .collect()
    }

    /// `true` si todos los bloques críticos son conocidos.
    pub fn is_playable(&self) -> bool {
        self.unknown_critical().is_empty()
    }
}

/// Un contenedor de cualquier versión que este crate sabe leer.
#[derive(Debug)]
pub enum AnyContainer<'a> {
    /// Contenedor MMPT v1 (lo que ya escriben Stone y compañía).
    V1(container::Container<'a>),
    /// Contenedor MMPT v2.
    V2(Mmpt2<'a>),
}

/// Abre un archivo MMPT de la versión que tenga: v1 o v2.
pub fn open_any(data: &[u8]) -> Result<AnyContainer<'_>> {
    if data.len() < 5 {
        return Err(V2Error::Truncated);
    }
    if &data[..4] != MAGIC {
        return Err(V2Error::BadMagic);
    }
    match data[4] {
        1 => container::Container::open(data)
            .map(AnyContainer::V1)
            .map_err(V2Error::V1),
        VERSION => Mmpt2::open(data).map(AnyContainer::V2),
        v => Err(V2Error::UnsupportedVersion(v)),
    }
}

/// Escribe un contenedor v2 nuevo con los bloques dados, en ese orden.
///
/// Si `FLAG_TABLE_FIRST` no está, la tabla va al final. Si hay un bloque HEAD, debe
/// quedar dentro de los primeros 4 KB.
pub fn write(profile: u8, flags: u16, blocks: &[Block<'_>]) -> Result<Vec<u8>> {
    if profile != PROFILE_MUSIC && profile != PROFILE_VIDEO {
        return Err(V2Error::BadProfile(profile));
    }
    if blocks.len() > u32::MAX as usize {
        return Err(V2Error::TooManyBlocks);
    }
    for b in blocks {
        check_type(b.ty)?;
    }
    let table_first = flags & FLAG_TABLE_FIRST != 0;
    let table_len = blocks.len() * ENTRY_LEN;

    let mut out = vec![0u8; HEADER_LEN];
    if table_first {
        out.resize(HEADER_LEN + table_len, 0);
    }
    let mut offsets = Vec::with_capacity(blocks.len());
    for b in blocks {
        offsets.push(out.len());
        out.extend_from_slice(&b.ty);
        out.push(b.flags);
        out.push(b.version);
        out.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&(b.payload.len() as u64).to_le_bytes());
        out.extend_from_slice(b.payload);
    }
    let table_off = if table_first { HEADER_LEN } else { out.len() };
    if !table_first {
        out.resize(out.len() + table_len, 0);
    }
    let head_off = blocks
        .iter()
        .zip(&offsets)
        .find(|(b, _)| b.ty == *b"HEAD")
        .map(|(b, &off)| {
            if off + BLOCK_HEADER_LEN + b.payload.len() > HEAD_WINDOW {
                Err(V2Error::HeadOutsideWindow)
            } else {
                Ok(off as u64)
            }
        })
        .transpose()?
        .unwrap_or(0);

    write_table(&mut out, table_off, blocks, &offsets);
    write_header(&mut out, profile, flags, blocks.len(), table_off, head_off);
    Ok(out)
}

/// Añade un bloque al final de un contenedor v2 existente sin tocar el audio.
///
/// Escribe el bloque y una tabla nueva al final. La bandera `FLAG_TABLE_FIRST` se quita
/// porque la tabla ya no va al inicio. La tabla anterior, si estaba al final, se descarta.
pub fn append(data: &[u8], block: &Block<'_>) -> Result<Vec<u8>> {
    let existing = Mmpt2::open(data)?;
    check_type(block.ty)?;
    if block.ty == *b"HEAD" {
        return Err(V2Error::BadBlock { ty: block.ty, reason: "HEAD no se puede añadir al final" });
    }
    let table_off = to_usize(read_u64(data, 12)).ok_or(V2Error::BadTable("tabla fuera del archivo"))?;
    let count = existing.blocks.len();
    let table_end = table_off + count * ENTRY_LEN;
    // La tabla anterior se descarta solo si va al final; si va al inicio, el archivo queda entero.
    let base = if table_off > HEADER_LEN && table_end == data.len() {
        table_off
    } else {
        data.len()
    };
    let mut out = data[..base].to_vec();

    // Desplazamientos reales de cada bloque existente, leídos de la tabla.
    let mut blocks: Vec<Block<'_>> = existing.blocks.clone();
    let mut offsets: Vec<usize> = (0..count)
        .map(|i| to_usize(read_u64(data, table_off + i * ENTRY_LEN + 4)).unwrap_or(0))
        .collect();

    offsets.push(out.len());
    blocks.push(block.clone());
    out.extend_from_slice(&block.ty);
    out.push(block.flags);
    out.push(block.version);
    out.extend_from_slice(&[0, 0]);
    out.extend_from_slice(&(block.payload.len() as u64).to_le_bytes());
    out.extend_from_slice(block.payload);

    let new_table_off = out.len();
    out.resize(out.len() + blocks.len() * ENTRY_LEN, 0);
    write_table(&mut out, new_table_off, &blocks, &offsets);
    let flags = existing.flags & !FLAG_TABLE_FIRST;
    let head_off = read_u64(data, 20);
    write_header(&mut out, existing.profile, flags, blocks.len(), new_table_off, head_off);
    Ok(out)
}

pub(crate) fn check_type(ty: [u8; 4]) -> Result<()> {
    if ty.iter().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
        Ok(())
    } else {
        Err(V2Error::BadType)
    }
}

fn read_block<'a>(data: &'a [u8], ty: [u8; 4], off: usize, len: usize, crc: u32) -> Result<Block<'a>> {
    if off < HEADER_LEN {
        return Err(V2Error::BadBlock { ty, reason: "dentro de la cabecera" });
    }
    let end = off
        .checked_add(BLOCK_HEADER_LEN)
        .and_then(|h| h.checked_add(len))
        .filter(|&e| e <= data.len())
        .ok_or(V2Error::BadBlock { ty, reason: "fuera del archivo" })?;
    if data[off..off + 4] != ty {
        return Err(V2Error::BadBlock { ty, reason: "el tipo no coincide con la tabla" });
    }
    let block_len = read_u64(data, off + 8);
    if to_usize(block_len) != Some(len) {
        return Err(V2Error::BadBlock { ty, reason: "la longitud no coincide con la tabla" });
    }
    let payload = &data[off + BLOCK_HEADER_LEN..end];
    if crc32(payload) != crc {
        return Err(V2Error::BadBlock { ty, reason: "CRC de la carga incorrecto" });
    }
    Ok(Block {
        ty,
        flags: data[off + 4],
        version: data[off + 5],
        payload,
    })
}

fn write_table(out: &mut [u8], table_off: usize, blocks: &[Block<'_>], offsets: &[usize]) {
    for (i, (b, &off)) in blocks.iter().zip(offsets).enumerate() {
        let e = table_off + i * ENTRY_LEN;
        out[e..e + 4].copy_from_slice(&b.ty);
        out[e + 4..e + 12].copy_from_slice(&(off as u64).to_le_bytes());
        out[e + 12..e + 20].copy_from_slice(&(b.payload.len() as u64).to_le_bytes());
        out[e + 20..e + 24].copy_from_slice(&crc32(b.payload).to_le_bytes());
    }
}

pub(crate) fn write_header(out: &mut [u8], profile: u8, flags: u16, count: usize, table_off: usize, head_off: u64) {
    out[..4].copy_from_slice(MAGIC);
    out[4] = VERSION;
    out[5] = profile;
    out[6..8].copy_from_slice(&flags.to_le_bytes());
    out[8..12].copy_from_slice(&(count as u32).to_le_bytes());
    out[12..20].copy_from_slice(&(table_off as u64).to_le_bytes());
    out[20..28].copy_from_slice(&head_off.to_le_bytes());
    let crc = crc32(&out[..28]);
    out[28..32].copy_from_slice(&crc.to_le_bytes());
}

/// Cabecera fija leída sin cargar el resto del archivo (para streaming desde disco).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header {
    pub profile: u8,
    pub flags: u16,
    /// Número de bloques de la tabla.
    pub count: u32,
    /// Desplazamiento de la tabla en el archivo.
    pub table_off: u64,
    /// Desplazamiento de HEAD (0 si no hay).
    pub head_off: u64,
}

/// Una entrada de la tabla: tipo, desplazamiento de la cabecera del bloque, longitud de la carga y su CRC.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    pub ty: [u8; 4],
    pub off: u64,
    pub len: u64,
    pub crc: u32,
}

/// Valida los primeros [`HEADER_LEN`] bytes de un archivo v2 (magia, versión, perfil y CRC).
pub fn read_header(h: &[u8]) -> Result<Header> {
    if h.len() < 4 || &h[..4] != MAGIC {
        return Err(V2Error::BadMagic);
    }
    if h.len() < HEADER_LEN {
        return Err(V2Error::Truncated);
    }
    if h[4] != VERSION {
        return Err(V2Error::UnsupportedVersion(h[4]));
    }
    let profile = h[5];
    if profile != PROFILE_MUSIC && profile != PROFILE_VIDEO {
        return Err(V2Error::BadProfile(profile));
    }
    if crc32(&h[..28]) != read_u32(h, 28) {
        return Err(V2Error::HeaderCrc);
    }
    Ok(Header {
        profile,
        flags: read_u16(h, 6),
        count: read_u32(h, 8),
        table_off: read_u64(h, 12),
        head_off: read_u64(h, 20),
    })
}

/// Decodifica la tabla de `count` entradas. `t` debe tener exactamente `count * ENTRY_LEN` bytes.
pub fn read_table(t: &[u8], count: u32) -> Result<Vec<Entry>> {
    let n = count as usize;
    if n.checked_mul(ENTRY_LEN) != Some(t.len()) {
        return Err(V2Error::Truncated);
    }
    Ok((0..n)
        .map(|i| {
            let e = i * ENTRY_LEN;
            Entry {
                ty: [t[e], t[e + 1], t[e + 2], t[e + 3]],
                off: read_u64(t, e + 4),
                len: read_u64(t, e + 12),
                crc: read_u32(t, e + 20),
            }
        })
        .collect())
}

fn to_usize(v: u64) -> Option<usize> {
    usize::try_from(v).ok()
}

fn read_u16(d: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([d[at], d[at + 1]])
}

fn read_u32(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]])
}

fn read_u64(d: &[u8], at: usize) -> u64 {
    let mut b = [0u8; 8];
    b.copy_from_slice(&d[at..at + 8]);
    u64::from_le_bytes(b)
}

/// Tablas del CRC32 IEEE (reflejado, polinomio 0xEDB88320) para «slicing-by-16»: la tabla `k`
/// avanza el CRC `k + 1` bytes, así se procesan 16 bytes por vuelta.
const CRC_TABLAS: [[u32; 256]; 16] = {
    let mut t = [[0u32; 256]; 16];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        t[0][i] = c;
        i += 1;
    }
    let mut n = 1;
    while n < 16 {
        let mut i = 0;
        while i < 256 {
            let previo = t[n - 1][i];
            t[n][i] = (previo >> 8) ^ t[0][(previo & 0xFF) as usize];
            i += 1;
        }
        n += 1;
    }
    t
};

/// CRC32 IEEE (reflejado, polinomio 0xEDB88320), «slicing-by-16». Mismo resultado que la versión
/// de un byte por vuelta (`crc32_lento`).
pub fn crc32(data: &[u8]) -> u32 {
    !crc32_sigue(0xFFFF_FFFF, data)
}

/// CRC32 por partes: empieza con `0xFFFF_FFFF`, pasa cada trozo y al final niega (`!estado`).
/// `!crc32_sigue(crc32_sigue(0xFFFF_FFFF, a), b) == crc32(a ++ b)`.
pub fn crc32_sigue(estado: u32, data: &[u8]) -> u32 {
    let t = &CRC_TABLAS;
    let mut crc = estado;
    let mut bloques = data.chunks_exact(16);
    for b in &mut bloques {
        let uno = crc ^ u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let dos = u32::from_le_bytes([b[4], b[5], b[6], b[7]]);
        let tres = u32::from_le_bytes([b[8], b[9], b[10], b[11]]);
        let cuatro = u32::from_le_bytes([b[12], b[13], b[14], b[15]]);
        crc = t[15][(uno & 0xFF) as usize]
            ^ t[14][((uno >> 8) & 0xFF) as usize]
            ^ t[13][((uno >> 16) & 0xFF) as usize]
            ^ t[12][(uno >> 24) as usize]
            ^ t[11][(dos & 0xFF) as usize]
            ^ t[10][((dos >> 8) & 0xFF) as usize]
            ^ t[9][((dos >> 16) & 0xFF) as usize]
            ^ t[8][(dos >> 24) as usize]
            ^ t[7][(tres & 0xFF) as usize]
            ^ t[6][((tres >> 8) & 0xFF) as usize]
            ^ t[5][((tres >> 16) & 0xFF) as usize]
            ^ t[4][(tres >> 24) as usize]
            ^ t[3][(cuatro & 0xFF) as usize]
            ^ t[2][((cuatro >> 8) & 0xFF) as usize]
            ^ t[1][((cuatro >> 16) & 0xFF) as usize]
            ^ t[0][(cuatro >> 24) as usize];
    }
    for &byte in bloques.remainder() {
        crc = t[0][((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    crc
}

/// Referencia lenta (un byte por vuelta). Solo para comprobar `crc32` en las pruebas.
#[cfg(test)]
pub(crate) fn crc32_lento(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &byte in data {
        crc = CRC_TABLAS[0][((crc ^ byte as u32) & 0xFF) as usize] ^ (crc >> 8);
    }
    !crc
}

#[cfg(test)]
mod crc_tests {
    use super::*;

    #[test]
    fn vectores_conocidos() {
        assert_eq!(crc32(b""), 0);
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    }

    #[test]
    fn igual_que_la_referencia_en_todas_las_longitudes() {
        let datos: Vec<u8> = (0..1000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
        for n in 0..datos.len() {
            assert_eq!(crc32(&datos[..n]), crc32_lento(&datos[..n]), "longitud {n}");
        }
    }
}


#[cfg(test)]
mod lectura_por_partes {
    use super::*;

    /// La cabecera y la tabla leídas por partes dan lo mismo que `open` sobre el archivo entero.
    #[test]
    fn cabecera_y_tabla_coinciden_con_open() {
        let uno = [1u8, 2, 3, 4, 5];
        let dos = [9u8; 40];
        let blocks = [
            Block { ty: *b"HEAD", flags: BLOCK_CRITICAL, version: 1, payload: &uno },
            Block { ty: *b"AUDF", flags: BLOCK_CRITICAL, version: 1, payload: &dos },
        ];
        let bytes = write(PROFILE_MUSIC, FLAG_TABLE_FIRST, &blocks).unwrap();
        let h = read_header(&bytes[..HEADER_LEN]).unwrap();
        assert_eq!(h.profile, PROFILE_MUSIC);
        assert_eq!(h.count, 2);
        let t0 = h.table_off as usize;
        let tabla = read_table(&bytes[t0..t0 + h.count as usize * ENTRY_LEN], h.count).unwrap();
        let audio = tabla.iter().find(|e| e.ty == *b"AUDF").unwrap();
        let ini = audio.off as usize + BLOCK_HEADER_LEN;
        assert_eq!(&bytes[ini..ini + audio.len as usize], &dos[..]);
        assert_eq!(crc32(&dos), audio.crc);
    }

    #[test]
    fn cabecera_alterada_o_corta_es_error() {
        let bytes = write(PROFILE_MUSIC, 0, &[]).unwrap();
        assert!(read_header(&bytes[..10]).is_err());
        let mut malo = bytes.clone();
        malo[9] ^= 1;
        assert!(read_header(&malo[..HEADER_LEN]).is_err());
        assert!(read_table(&[0u8; 5], 1).is_err());
    }
}
