//! Índice de biblioteca (fase 3 de `FUTURO.md` §8.5): búsqueda por texto con prefijos y
//! errores de tipeo, filtros por faceta y órdenes por título, artista y fecha.
//!
//! Formato de `biblioteca.idx` v2 (little endian). Cabecera y directorio van primero y son fijos:
//!
//! ```text
//! cabecera:  "GIDX" · versión u8 (2) · relleno 3 · canciones u32 · secciones u32 (7)     16 bytes
//! directorio: por sección: etiqueta u8 · desplazamiento u64 · longitud u64 · CRC32 u32   7 × 21
//!             CRC32 de cabecera y directorio u32                                          4 bytes
//! secciones (cada una verificada con su CRC la primera vez que se usa):
//!   TERM  n u32 · desplazamiento u32 de cada término (7 × n) · términos: longitud u16, texto,
//!         desplazamiento u32 en POST, cuenta u32. Ordenados, para búsqueda binaria.
//!   POST  n_bloques u32 · CRC32 de cada bloque (4 × n) · datos: listas de canciones (ids en varint
//!         con deltas), en bloques de 16 KB. El CRC del directorio cubre n_bloques y la tabla de CRC;
//!         cada bloque se verifica la primera vez que se lee.
//!   FACE  facetas: n u32; por faceta: clave (longitud u16 + texto), cuenta u32, ids en varint.
//!   SONG  n_bloques u32 · CRC32 de cada bloque · datos: n u32 · desplazamiento u32 de cada registro ·
//!         registros (ruta, mtime, hash, título, artista, álbum, año, género, idioma, duración).
//!         En bloques de 16 KB, como POST.
//!   ORDT, ORDA, ORDD: orden por título, artista y fecha (ids u32).
//! ```
//!
//! Arranque: `abre_archivo` lee solo la cabecera y el directorio (167 bytes). No lee ni verifica
//! ninguna sección hasta que una consulta la necesita. `verifica()` las comprueba todas.
//!
//! Lo que cambia frente a la idea original, y por qué:
//! - El diccionario es ordenado con búsqueda binaria, no un FST. Da lo mismo para prefijos y es mucho
//!   más simple de verificar.
//! - Los errores de tipeo se buscan recorriendo el diccionario con distancia de Levenshtein acotada,
//!   no con un autómata. Ese recorrido carga todo el término; es el coste de la primera consulta con erratas.
//! - Sin `mmap` (requiere `unsafe` o dependencias). Las secciones se leen con `read_exact_at`.
//! - Las facetas son listas de ids, no mapas de bits: un mapa de bits por artista ocupaba decenas de
//!   megabytes con miles de artistas.
//! - No hay segmentos incrementales: se reconstruye.
//!
//! Sin dependencias externas.

pub mod texto;

use std::cell::{Cell, OnceCell};
use std::collections::BTreeMap;
use std::fs::File;
use std::path::Path;

use crate::meta::head::{Head, LEN as HEAD_LEN};
use crate::v2;

pub const MAGIC: &[u8; 4] = b"GIDX";
pub const VERSION: u8 = 2;

const TAG_TERM: u8 = b'T';
const TAG_POST: u8 = b'P';
const TAG_FACE: u8 = b'F';
const TAG_SONG: u8 = b'S';
const TAG_ORDT: u8 = b'1';
const TAG_ORDA: u8 = b'2';
const TAG_ORDD: u8 = b'3';

const NSEC: usize = 7;
const CABECERA_LEN: usize = 16;
const ENTRADA_LEN: usize = 1 + 8 + 8 + 4;
/// Final de cabecera y directorio, sin su CRC.
const DIR_CUERPO: usize = CABECERA_LEN + NSEC * ENTRADA_LEN;
/// Cabecera + directorio + CRC: el arranque lee exactamente esto.
pub const DIR_LEN: usize = DIR_CUERPO + 4;

/// Tamaño de bloque de la sección POST: cada bloque lleva su CRC y se verifica solo al usarlo.
pub const POST_BLOQUE: usize = 16 * 1024;

const I_TERM: usize = 0;
const I_POST: usize = 1;
const I_FACE: usize = 2;
const I_SONG: usize = 3;
const I_ORDEN: usize = 4; // ORDT, ORDA, ORDD son I_ORDEN + 0, 1, 2.
const TAGS: [u8; NSEC] = [TAG_TERM, TAG_POST, TAG_FACE, TAG_SONG, TAG_ORDT, TAG_ORDA, TAG_ORDD];

/// Error de índice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexError {
    BadMagic,
    UnsupportedVersion(u8),
    Truncated,
    BadCrc,
    Corrupt(&'static str),
    TooLarge(&'static str),
    Io(String),
}

impl std::fmt::Display for IndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IndexError::BadMagic => write!(f, "no es un índice GIDX"),
            IndexError::UnsupportedVersion(v) => write!(f, "versión de índice {v} no soportada"),
            IndexError::Truncated => write!(f, "índice truncado"),
            IndexError::BadCrc => write!(f, "CRC de una sección del índice incorrecto"),
            IndexError::Corrupt(m) => write!(f, "índice corrupto: {m}"),
            IndexError::TooLarge(m) => write!(f, "demasiado grande: {m}"),
            IndexError::Io(m) => write!(f, "error de lectura: {m}"),
        }
    }
}

impl std::error::Error for IndexError {}

pub type Result<T> = std::result::Result<T, IndexError>;

fn io_err(e: std::io::Error) -> IndexError {
    IndexError::Io(e.to_string())
}

/// Una canción tal como la guarda el índice.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Song {
    pub path: String,
    pub mtime: u64,
    pub hash: [u8; 16],
    pub title: String,
    pub artist: String,
    pub album: String,
    pub year: u16,
    pub genre: u16,
    pub lang: [u8; 3],
    pub duration_frames: u64,
}

/// Escribe un índice nuevo a partir de canciones.
#[derive(Default)]
pub struct Builder {
    songs: Vec<Song>,
}

impl Builder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, song: Song) {
        self.songs.push(song);
    }

    /// Construye los bytes de `biblioteca.idx`. El id de cada canción es su posición en `add`.
    pub fn build(self) -> Result<Vec<u8>> {
        let n = u32::try_from(self.songs.len()).map_err(|_| IndexError::TooLarge("canciones"))?;

        // Términos: id de canción por término, sin repetir.
        let mut postings: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        let mut facetas: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for (id, s) in self.songs.iter().enumerate() {
            let id = id as u32;
            for campo in [&s.title, &s.artist, &s.album] {
                for palabra in texto::palabras(campo) {
                    let lista = postings.entry(palabra).or_default();
                    if lista.last() != Some(&id) {
                        lista.push(id);
                    }
                }
            }
            for clave in facetas_de(s) {
                facetas.entry(clave).or_default().push(id);
            }
        }

        let mut post = Vec::new();
        let mut entradas = Vec::new();
        let mut desplazamientos_termino = Vec::with_capacity(postings.len());
        for (palabra, ids) in &postings {
            let off = post.len() as u32;
            post.extend_from_slice(&varints(ids));
            desplazamientos_termino.push(entradas.len() as u32);
            put_str(&mut entradas, palabra)?;
            put_u32(&mut entradas, off);
            put_u32(&mut entradas, ids.len() as u32);
        }
        let mut term = Vec::new();
        put_u32(&mut term, postings.len() as u32);
        term.extend_from_slice(&u32s(&desplazamientos_termino));
        term.extend_from_slice(&entradas);

        let mut face = Vec::new();
        put_u32(&mut face, facetas.len() as u32);
        for (clave, ids) in &facetas {
            put_str(&mut face, clave)?;
            put_u32(&mut face, ids.len() as u32);
            face.extend_from_slice(&varints(ids));
        }

        let mut registros = Vec::new();
        let mut desplazamientos = Vec::with_capacity(self.songs.len());
        for s in &self.songs {
            desplazamientos.push(u32::try_from(registros.len()).map_err(|_| IndexError::TooLarge("canciones"))?);
            put_str(&mut registros, &s.path)?;
            registros.extend_from_slice(&s.mtime.to_le_bytes());
            registros.extend_from_slice(&s.hash);
            put_str(&mut registros, &s.title)?;
            put_str(&mut registros, &s.artist)?;
            put_str(&mut registros, &s.album)?;
            registros.extend_from_slice(&s.year.to_le_bytes());
            registros.extend_from_slice(&s.genre.to_le_bytes());
            registros.extend_from_slice(&s.lang);
            registros.extend_from_slice(&s.duration_frames.to_le_bytes());
        }
        let mut song = Vec::new();
        put_u32(&mut song, n);
        song.extend_from_slice(&u32s(&desplazamientos));
        song.extend_from_slice(&registros);

        let ids: Vec<u32> = (0..n).collect();
        let mut por_titulo = ids.clone();
        por_titulo.sort_by(|&a, &b| clave_titulo(&self.songs[a as usize]).cmp(&clave_titulo(&self.songs[b as usize])));
        let mut por_artista = ids.clone();
        por_artista.sort_by(|&a, &b| {
            texto::normaliza(&self.songs[a as usize].artist)
                .cmp(&texto::normaliza(&self.songs[b as usize].artist))
                .then_with(|| clave_titulo(&self.songs[a as usize]).cmp(&clave_titulo(&self.songs[b as usize])))
        });
        let mut por_fecha = ids;
        por_fecha.sort_by_key(|&a| (self.songs[a as usize].year, clave_titulo(&self.songs[a as usize])));

        // Mismo orden que `TAGS`.
        let secciones: [(u8, Vec<u8>); NSEC] = [
            (TAG_TERM, term),
            (TAG_POST, empaqueta_bloques(&post)),
            (TAG_FACE, face),
            (TAG_SONG, empaqueta_bloques(&song)),
            (TAG_ORDT, u32s(&por_titulo)),
            (TAG_ORDA, u32s(&por_artista)),
            (TAG_ORDD, u32s(&por_fecha)),
        ];

        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.push(VERSION);
        out.extend_from_slice(&[0, 0, 0]);
        put_u32(&mut out, n);
        put_u32(&mut out, NSEC as u32);
        let mut cursor = DIR_LEN as u64;
        for (tag, datos) in &secciones {
            out.push(*tag);
            out.extend_from_slice(&cursor.to_le_bytes());
            out.extend_from_slice(&(datos.len() as u64).to_le_bytes());
            put_u32(&mut out, crc_directorio(*tag, datos));
            cursor += datos.len() as u64;
        }
        debug_assert_eq!(out.len(), DIR_CUERPO);
        let crc = v2::crc32(&out);
        put_u32(&mut out, crc);
        for (_, datos) in &secciones {
            out.extend_from_slice(datos);
        }
        Ok(out)
    }
}

/// Empaqueta una sección en bloques de `POST_BLOQUE` con su tabla de CRC.
fn empaqueta_bloques(raw: &[u8]) -> Vec<u8> {
    let crcs: Vec<u32> = raw.chunks(POST_BLOQUE).map(v2::crc32).collect();
    let mut out = Vec::with_capacity(4 + 4 * crcs.len() + raw.len());
    put_u32(&mut out, crcs.len() as u32);
    out.extend_from_slice(&u32s(&crcs));
    out.extend_from_slice(raw);
    out
}

/// CRC que guarda el directorio: la sección entera, salvo las que van por bloques (POST, SONG), que
/// solo cubre su cabecera y su tabla de CRC (cada bloque se verifica aparte).
fn crc_directorio(tag: u8, datos: &[u8]) -> u32 {
    if tag == TAG_POST || tag == TAG_SONG {
        let nb = u32_en(datos, 0).unwrap_or(0) as usize;
        let fin = (4 + 4 * nb).min(datos.len());
        v2::crc32(&datos[..fin])
    } else {
        v2::crc32(datos)
    }
}

/// Facetas de una canción: género, idioma, artista (texto normalizado) y década.
fn facetas_de(s: &Song) -> Vec<String> {
    let mut v = vec![format!("genero:{}", s.genre)];
    v.push(format!("idioma:{}", String::from_utf8_lossy(&s.lang)));
    let artista = texto::palabras(&s.artist).join(" ");
    if !artista.is_empty() {
        v.push(format!("artista:{artista}"));
    }
    if s.year > 0 {
        v.push(format!("decada:{}", s.year / 10 * 10));
    }
    v
}

fn clave_titulo(s: &Song) -> String {
    texto::normaliza(&s.title).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Entrada del directorio: dónde está una sección y cómo se verifica.
#[derive(Debug, Clone, Copy, Default)]
struct Entrada {
    off: u64,
    len: u64,
    crc: u32,
}

/// Origen de los bytes del índice.
enum Fuente {
    /// Archivo abierto; cada sección se lee aparte la primera vez que hace falta.
    Archivo { file: File },
    /// Bytes en memoria; las secciones son subslices, sin copiar.
    Memoria(Vec<u8>),
}

/// Índice abierto y listo para consultar. Las secciones se leen y verifican bajo demanda.
pub struct Index {
    fuente: Fuente,
    n: usize,
    dir: [Entrada; NSEC],
    /// Secciones ya leídas (solo con `Fuente::Archivo`).
    cargada: [OnceCell<Vec<u8>>; NSEC],
    /// Secciones ya verificadas (solo con `Fuente::Memoria`).
    verificada: [Cell<bool>; NSEC],
    facetas: OnceCell<BTreeMap<String, Vec<u32>>>,
    ordenes: [OnceCell<Vec<u32>>; 3],
    rango_titulo: OnceCell<Vec<u32>>,
    /// Cabecera de cada sección por bloques (POST, SONG): se lee la primera vez.
    bloques_meta: [OnceCell<Bloques>; NSEC],
    /// Bloques ya leídos y verificados de cada sección por bloques.
    bloques_cajas: [OnceCell<Vec<OnceCell<Vec<u8>>>>; NSEC],
}

/// Cabecera de una sección por bloques ya verificada.
struct Bloques {
    nb: usize,
    crcs: Vec<u32>,
    /// Desplazamiento absoluto en el archivo (o en el vector) de los datos de la sección.
    datos_off: u64,
    /// Bytes de datos de la sección (sin la cabecera).
    raw_len: usize,
}

/// `true` si la sección se lee y verifica por bloques (POST y SONG).
fn por_bloques(i: usize) -> bool {
    i == I_POST || i == I_SONG
}

/// Lee `buf.len()` bytes en `off` sin mover ningún cursor. Solo unix (Android y Linux).
fn lee_en(file: &File, off: u64, buf: &mut [u8]) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        std::os::unix::fs::FileExt::read_exact_at(file, buf, off)
    }
    #[cfg(not(unix))]
    {
        let _ = (file, off, buf);
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "lectura por desplazamiento solo en unix"))
    }
}

/// Lee la cabecera y el directorio de `cab` (al menos `DIR_LEN` bytes) y valida sus límites
/// contra el tamaño total del archivo. No toca las secciones.
fn lee_directorio(cab: &[u8], total: u64) -> Result<(usize, [Entrada; NSEC])> {
    if cab.len() >= 4 && &cab[..4] != MAGIC {
        return Err(IndexError::BadMagic);
    }
    if cab.len() < DIR_LEN {
        return Err(IndexError::Truncated);
    }
    if cab[4] != VERSION {
        return Err(IndexError::UnsupportedVersion(cab[4]));
    }
    let crc = Lector::new(&cab[DIR_CUERPO..DIR_LEN]).u32()?;
    if v2::crc32(&cab[..DIR_CUERPO]) != crc {
        return Err(IndexError::BadCrc);
    }
    let mut r = Lector::new(&cab[..DIR_CUERPO]);
    r.take(8)?;
    let n = r.u32()? as usize;
    if r.u32()? as usize != NSEC {
        return Err(IndexError::Corrupt("número de secciones"));
    }
    let mut dir = [Entrada::default(); NSEC];
    for (i, tag_esperada) in TAGS.iter().enumerate() {
        let tag = r.u8()?;
        if tag != *tag_esperada {
            return Err(IndexError::Corrupt("orden de secciones"));
        }
        let off = r.u64()?;
        let len = r.u64()?;
        let crc = r.u32()?;
        let fin = off.checked_add(len).ok_or(IndexError::Corrupt("sección fuera del archivo"))?;
        if off < DIR_LEN as u64 || fin > total {
            return Err(IndexError::Corrupt("sección fuera del archivo"));
        }
        dir[i] = Entrada { off, len, crc };
    }
    Ok((n, dir))
}

impl Index {
    /// Abre un índice que ya está en memoria. Solo lee el directorio.
    pub fn open(data: &[u8]) -> Result<Self> {
        Self::open_owned(data.to_vec())
    }

    /// Igual que `open`, sin copiar el vector.
    pub fn open_owned(data: Vec<u8>) -> Result<Self> {
        let total = data.len() as u64;
        let (n, dir) = lee_directorio(&data, total)?;
        Ok(Self::nuevo(Fuente::Memoria(data), n, dir))
    }

    /// Abre `biblioteca.idx` desde disco. Lee solo la cabecera y el directorio (167 bytes); las
    /// secciones se leen la primera vez que una consulta las necesita.
    pub fn abre_archivo(ruta: &Path) -> Result<Self> {
        let file = File::open(ruta).map_err(io_err)?;
        let len = file.metadata().map_err(io_err)?.len();
        if len < DIR_LEN as u64 {
            return Err(IndexError::Truncated);
        }
        let mut cab = [0u8; DIR_LEN];
        lee_en(&file, 0, &mut cab).map_err(io_err)?;
        let (n, dir) = lee_directorio(&cab, len)?;
        Ok(Self::nuevo(Fuente::Archivo { file }, n, dir))
    }

    fn nuevo(fuente: Fuente, n: usize, dir: [Entrada; NSEC]) -> Self {
        Index {
            fuente,
            n,
            dir,
            cargada: Default::default(),
            verificada: Default::default(),
            facetas: OnceCell::new(),
            ordenes: Default::default(),
            rango_titulo: OnceCell::new(),
            bloques_meta: Default::default(),
            bloques_cajas: Default::default(),
        }
    }

    /// Bytes de la sección `i`, verificados con su CRC la primera vez que se piden.
    fn seccion(&self, i: usize) -> Result<&[u8]> {
        if por_bloques(i) {
            return Err(IndexError::Corrupt("sección por bloques"));
        }
        let e = self.dir[i];
        match &self.fuente {
            Fuente::Memoria(v) => {
                let s = &v[e.off as usize..(e.off + e.len) as usize];
                if !self.verificada[i].get() {
                    if v2::crc32(s) != e.crc {
                        return Err(IndexError::BadCrc);
                    }
                    self.verificada[i].set(true);
                }
                Ok(s)
            }
            Fuente::Archivo { file } => {
                if let Some(v) = self.cargada[i].get() {
                    return Ok(v);
                }
                let mut buf = vec![0u8; e.len as usize];
                lee_en(file, e.off, &mut buf).map_err(io_err)?;
                if v2::crc32(&buf) != e.crc {
                    return Err(IndexError::BadCrc);
                }
                let _ = self.cargada[i].set(buf);
                self.cargada[i].get().map(Vec::as_slice).ok_or(IndexError::Corrupt("caché de sección"))
            }
        }
    }

    /// Cuántas secciones se han leído (archivo) o verificado (memoria) hasta ahora. Diagnóstico:
    /// tras abrir con `abre_archivo` debe ser 0.
    pub fn secciones_cargadas(&self) -> usize {
        match &self.fuente {
            Fuente::Archivo { .. } => self.cargada.iter().filter(|c| c.get().is_some()).count(),
            Fuente::Memoria(_) => self.verificada.iter().filter(|c| c.get()).count(),
        }
    }

    /// Bloques ya leídos y verificados de la sección `i` (POST o SONG). Diagnóstico.
    pub fn bloques_cargados(&self, i: usize) -> usize {
        self.bloques_cajas[i].get().map_or(0, |v| v.iter().filter(|c| c.get().is_some()).count())
    }

    /// Número de bloques de la sección `i` (0 si aún no se ha leído su cabecera).
    pub fn bloques_totales(&self, i: usize) -> usize {
        self.bloques_meta[i].get().map_or(0, |m| m.nb)
    }

    /// Número de canciones.
    pub fn len(&self) -> usize {
        self.n
    }

    /// `true` si el índice no tiene canciones.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Lee la canción `id`. `Ok(None)` si el id no existe; `Err` si su bloque está dañado.
    pub fn song(&self, id: u32) -> Result<Option<Song>> {
        let id = id as usize;
        if id >= self.n {
            return Ok(None);
        }
        if self.u32_seccion(I_SONG, 0)? as usize != self.n {
            return Err(IndexError::Corrupt("número de canciones"));
        }
        let base = 4 + 4 * self.n;
        let inicio = base + self.u32_seccion(I_SONG, 4 + 4 * id)? as usize;
        let fin = if id + 1 < self.n {
            base + self.u32_seccion(I_SONG, 4 + 4 * (id + 1))? as usize
        } else {
            self.bloques_meta(I_SONG)?.raw_len
        };
        let len = fin.checked_sub(inicio).ok_or(IndexError::Corrupt("registro de canción"))?;
        let reg = self.bytes_seccion(I_SONG, inicio, len)?;
        let mut r = Lector::new(&reg);
        let path = r.str_u16()?;
        let mtime = r.u64()?;
        let hash = r.arr16()?;
        let title = r.str_u16()?;
        let artist = r.str_u16()?;
        let album = r.str_u16()?;
        let year = r.u16()?;
        let genre = r.u16()?;
        let l = r.take(3)?;
        let lang = [l[0], l[1], l[2]];
        let duration_frames = r.u64()?;
        Ok(Some(Song { path, mtime, hash, title, artist, album, year, genre, lang, duration_frames }))
    }

    /// Canciones en orden de título.
    pub fn by_title(&self) -> Result<&[u32]> {
        self.orden(0)
    }

    /// Canciones en orden de artista y luego de título.
    pub fn by_artist(&self) -> Result<&[u32]> {
        self.orden(1)
    }

    /// Canciones en orden de año y luego de título.
    pub fn by_date(&self) -> Result<&[u32]> {
        self.orden(2)
    }

    fn orden(&self, k: usize) -> Result<&[u32]> {
        if let Some(v) = self.ordenes[k].get() {
            return Ok(v);
        }
        let v = leer_orden(self.seccion(I_ORDEN + k)?, self.n)?;
        let _ = self.ordenes[k].set(v);
        self.ordenes[k].get().map(Vec::as_slice).ok_or(IndexError::Corrupt("caché de orden"))
    }

    /// Posición de cada canción en el orden por título (inverso de `by_title`).
    fn rango_titulo(&self) -> Result<&[u32]> {
        if let Some(v) = self.rango_titulo.get() {
            return Ok(v);
        }
        let mut rango = vec![0u32; self.n];
        for (pos, &id) in self.by_title()?.iter().enumerate() {
            rango[id as usize] = pos as u32;
        }
        let _ = self.rango_titulo.set(rango);
        self.rango_titulo.get().map(Vec::as_slice).ok_or(IndexError::Corrupt("caché de rango"))
    }

    fn facetas(&self) -> Result<&BTreeMap<String, Vec<u32>>> {
        if let Some(m) = self.facetas.get() {
            return Ok(m);
        }
        let m = leer_facetas(self.seccion(I_FACE)?, self.n)?;
        let _ = self.facetas.set(m);
        self.facetas.get().ok_or(IndexError::Corrupt("caché de facetas"))
    }

    /// Búsqueda con erratas: cada palabra debe aparecer (la última admite prefijo); si una palabra no
    /// aparece, se admiten erratas de 1 o 2 letras, según su longitud. Los filtros son claves de
    /// faceta (`genero:17`, `idioma:spa`, `decada:1990`, `artista:nombre`) y se combinan con AND.
    ///
    /// Devuelve los ids en orden de título.
    pub fn search(&self, consulta: &str, filtros: &[&str]) -> Result<Vec<u32>> {
        self.busca(consulta, filtros, true)
    }

    /// Búsqueda exacta: igual que `search`, sin erratas. Es la que se compara con FTS5.
    pub fn search_exacta(&self, consulta: &str, filtros: &[&str]) -> Result<Vec<u32>> {
        self.busca(consulta, filtros, false)
    }

    /// Comprueba todo el índice: CRC de cada sección y estructura de cada una. Es lento a
    /// propósito; no se llama al abrir.
    pub fn verifica(&self) -> Result<()> {
        for i in (0..NSEC).filter(|&i| !por_bloques(i)) {
            self.seccion(i)?;
        }
        for i in [I_POST, I_SONG] {
            for k in 0..self.bloques_meta(i)?.nb {
                self.bloque(i, k)?;
            }
        }
        let d = Diccionario::abre(self.seccion(I_TERM)?)?;
        let largo_post = self.bloques_meta(I_POST)?.raw_len;
        let mut anterior: Option<&str> = None;
        for i in 0..d.n {
            let (t, off, _) = d.entrada(i)?;
            if anterior.is_some_and(|a| a >= t) {
                return Err(IndexError::Corrupt("diccionario desordenado"));
            }
            if off as usize > largo_post {
                return Err(IndexError::Corrupt("lista fuera de rango"));
            }
            anterior = Some(t);
        }
        for id in 0..self.n {
            self.song(id as u32)?.ok_or(IndexError::Corrupt("canción"))?;
        }
        self.facetas()?;
        self.by_title()?;
        self.by_artist()?;
        self.by_date()?;
        self.rango_titulo()?;
        Ok(())
    }

    /// Bytes `[off, off + len)` del archivo o del vector, sin verificar nada.
    fn leer_rango(&self, off: u64, len: usize) -> Result<Vec<u8>> {
        match &self.fuente {
            Fuente::Archivo { file } => {
                let mut buf = vec![0u8; len];
                lee_en(file, off, &mut buf).map_err(io_err)?;
                Ok(buf)
            }
            Fuente::Memoria(v) => {
                let inicio = usize::try_from(off).map_err(|_| IndexError::Truncated)?;
                let fin = inicio.checked_add(len).ok_or(IndexError::Truncated)?;
                v.get(inicio..fin).map(<[u8]>::to_vec).ok_or(IndexError::Truncated)
            }
        }
    }

    /// Cabecera de una sección por bloques: número de bloques y su CRC. Se verifica con el CRC del
    /// directorio.
    fn bloques_meta(&self, i: usize) -> Result<&Bloques> {
        if !por_bloques(i) {
            return Err(IndexError::Corrupt("sección sin bloques"));
        }
        if let Some(m) = self.bloques_meta[i].get() {
            return Ok(m);
        }
        let e = self.dir[i];
        if e.len < 4 {
            return Err(IndexError::Corrupt("sección por bloques truncada"));
        }
        let nb_bytes = self.leer_rango(e.off, 4)?;
        let nb = u32_en(&nb_bytes, 0)? as usize;
        let cabecera = 4usize
            .checked_add(nb.checked_mul(4).ok_or(IndexError::TooLarge("bloques"))?)
            .ok_or(IndexError::TooLarge("bloques"))?;
        if cabecera as u64 > e.len {
            return Err(IndexError::Corrupt("tabla de bloques fuera de la sección"));
        }
        let tabla = self.leer_rango(e.off + 4, cabecera - 4)?;
        let mut cuerpo = nb_bytes;
        cuerpo.extend_from_slice(&tabla);
        if v2::crc32(&cuerpo) != e.crc {
            return Err(IndexError::BadCrc);
        }
        let crcs: Vec<u32> = tabla.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
        let raw_len = e.len as usize - cabecera;
        if nb != raw_len.div_ceil(POST_BLOQUE) {
            return Err(IndexError::Corrupt("número de bloques"));
        }
        let _ = self.bloques_meta[i].set(Bloques { nb, crcs, datos_off: e.off + cabecera as u64, raw_len });
        self.bloques_meta[i].get().ok_or(IndexError::Corrupt("caché de bloques"))
    }

    /// Bloque `k` de la sección `i`, verificado con su CRC la primera vez que se pide.
    fn bloque(&self, i: usize, k: usize) -> Result<&[u8]> {
        let m = self.bloques_meta(i)?;
        if k >= m.nb {
            return Err(IndexError::Corrupt("bloque fuera de rango"));
        }
        let cajas = self.bloques_cajas[i].get_or_init(|| (0..m.nb).map(|_| OnceCell::new()).collect());
        if let Some(b) = cajas[k].get() {
            return Ok(b);
        }
        let inicio = k * POST_BLOQUE;
        let len = (m.raw_len - inicio).min(POST_BLOQUE);
        let bytes = self.leer_rango(m.datos_off + inicio as u64, len)?;
        if v2::crc32(&bytes) != m.crcs[k] {
            return Err(IndexError::BadCrc);
        }
        let _ = cajas[k].set(bytes);
        cajas[k].get().map(Vec::as_slice).ok_or(IndexError::Corrupt("caché de bloque"))
    }

    /// Bytes `[pos, pos + len)` de la sección `i`, juntando los bloques que haga falta.
    fn bytes_seccion(&self, i: usize, pos: usize, len: usize) -> Result<Vec<u8>> {
        let raw_len = self.bloques_meta(i)?.raw_len;
        let fin = pos.checked_add(len).ok_or(IndexError::Corrupt("rango fuera de la sección"))?;
        if fin > raw_len {
            return Err(IndexError::Corrupt("rango fuera de la sección"));
        }
        let mut out = Vec::with_capacity(len);
        let mut p = pos;
        while p < fin {
            let b = self.bloque(i, p / POST_BLOQUE)?;
            let ini = p % POST_BLOQUE;
            let take = (fin - p).min(b.len().saturating_sub(ini));
            if take == 0 {
                return Err(IndexError::Corrupt("bloque más corto de lo esperado"));
            }
            out.extend_from_slice(&b[ini..ini + take]);
            p += take;
        }
        Ok(out)
    }

    fn u32_seccion(&self, i: usize, pos: usize) -> Result<u32> {
        let b = self.bytes_seccion(i, pos, 4)?;
        u32_en(&b, 0)
    }

    fn busca(&self, consulta: &str, filtros: &[&str], erratas: bool) -> Result<Vec<u32>> {
        let palabras = texto::palabras(consulta);
        let mut conjunto: Option<Vec<u32>> = None;
        for (i, p) in palabras.iter().enumerate() {
            let es_ultima = i + 1 == palabras.len();
            let ids = self.ids_de_palabra(p, es_ultima, erratas)?;
            conjunto = Some(match conjunto {
                None => ids,
                Some(prev) => interseca(&prev, &ids),
            });
            if conjunto.as_ref().is_some_and(Vec::is_empty) {
                break;
            }
        }
        // Máscara de filtros: solo se construye si hay filtros.
        let mascara = if filtros.is_empty() {
            None
        } else {
            let facetas = self.facetas()?;
            let mut m = vec![u64::MAX; self.n.div_ceil(64)];
            for clave in filtros {
                let Some(ids) = facetas.get(*clave) else {
                    return Ok(Vec::new());
                };
                let mut bits = vec![0u64; m.len()];
                for &id in ids {
                    if let Some(w) = bits.get_mut(id as usize / 64) {
                        *w |= 1u64 << (id % 64);
                    }
                }
                for (a, b) in m.iter_mut().zip(bits) {
                    *a &= b;
                }
            }
            Some(m)
        };
        let filtrar = |id: u32| match &mascara {
            None => true,
            Some(m) => m.get(id as usize / 64).is_some_and(|w| w & (1u64 << (id % 64)) != 0),
        };
        match conjunto {
            // Sin palabras: ya está en orden de título.
            None => Ok(self.by_title()?.iter().copied().filter(|&id| filtrar(id)).collect()),
            // Con palabras: se ordenan solo los resultados, no todo el índice.
            Some(ids) => {
                let mut resultado: Vec<u32> = ids
                    .into_iter()
                    .filter(|&id| (id as usize) < self.n && filtrar(id))
                    .collect();
                // El rango de título solo hace falta si hay algo que ordenar.
                if resultado.len() > 1 {
                    let rango = self.rango_titulo()?;
                    resultado.sort_unstable_by_key(|&id| rango[id as usize]);
                }
                Ok(resultado)
            }
        }
    }

    fn ids_de_palabra(&self, p: &str, prefijo: bool, erratas: bool) -> Result<Vec<u32>> {
        let mut ids = self.exactas(p, prefijo)?;
        if ids.is_empty() && erratas {
            // Palabras de 6 letras o más admiten 2 erratas (incluye intercambio de letras);
            // de 4 a 5, una; más cortas, ninguna.
            let max = match p.chars().count() {
                n if n >= 6 => 2,
                n if n >= 4 => 1,
                _ => 0,
            };
            if max > 0 {
                let d = Diccionario::abre(self.seccion(I_TERM)?)?;
                for i in 0..d.n {
                    let (t, off, cnt) = d.entrada(i)?;
                    if texto::distancia_acotada(p, t, max).is_some() {
                        ids.extend(self.lista(off, cnt)?);
                    }
                }
                ids.sort_unstable();
                ids.dedup();
            }
        }
        Ok(ids)
    }

    /// Canciones que tienen el término `p` (o que empiezan por él, si `prefijo`).
    fn exactas(&self, p: &str, prefijo: bool) -> Result<Vec<u32>> {
        let d = Diccionario::abre(self.seccion(I_TERM)?)?;
        // Búsqueda binaria: primer término >= p.
        let (mut lo, mut hi) = (0usize, d.n);
        while lo < hi {
            let mid = lo + (hi - lo) / 2;
            let (t, _, _) = d.entrada(mid)?;
            if t < p {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut ids = Vec::new();
        for i in lo..d.n {
            let (t, off, cnt) = d.entrada(i)?;
            let coincide = if prefijo { t.starts_with(p) } else { t == p };
            if !coincide {
                break;
            }
            ids.extend(self.lista(off, cnt)?);
        }
        ids.sort_unstable();
        ids.dedup();
        Ok(ids)
    }

    fn lista(&self, off: u32, cnt: u32) -> Result<Vec<u32>> {
        let mut out = Vec::with_capacity(cnt as usize);
        // Cursor sobre el bloque actual: la caché de bloques se consulta solo al cambiar de bloque.
        let mut pos = off as usize;
        let mut k_actual = usize::MAX;
        let mut bloque: &[u8] = &[];
        let mut anterior = 0u32;
        for _ in 0..cnt {
            let mut v = 0u64;
            let mut shift = 0u32;
            loop {
                let k = pos / POST_BLOQUE;
                if k != k_actual {
                    bloque = self.bloque(I_POST, k)?;
                    k_actual = k;
                }
                let b = *bloque.get(pos % POST_BLOQUE).ok_or(IndexError::Corrupt("lista fuera de rango"))?;
                pos += 1;
                if shift >= 64 {
                    return Err(IndexError::Corrupt("varint demasiado largo"));
                }
                v |= ((b & 0x7F) as u64) << shift;
                if b & 0x80 == 0 {
                    break;
                }
                shift += 7;
            }
            anterior = anterior.wrapping_add(v as u32);
            out.push(anterior);
        }
        Ok(out)
    }
}

/// Vista del diccionario de términos sobre los bytes de la sección TERM.
struct Diccionario<'a> {
    d: &'a [u8],
    n: usize,
    /// Donde empiezan las entradas (después de la tabla de desplazamientos).
    entradas: usize,
}

impl<'a> Diccionario<'a> {
    fn abre(d: &'a [u8]) -> Result<Self> {
        let n = u32_en(d, 0)? as usize;
        let entradas = n.checked_mul(4).and_then(|t| t.checked_add(4)).ok_or(IndexError::TooLarge("términos"))?;
        if d.len() < entradas {
            return Err(IndexError::Corrupt("diccionario truncado"));
        }
        Ok(Diccionario { d, n, entradas })
    }

    /// Término `i`: texto, desplazamiento de su lista y su cuenta.
    fn entrada(&self, i: usize) -> Result<(&'a str, u32, u32)> {
        if i >= self.n {
            return Err(IndexError::Corrupt("término fuera de rango"));
        }
        let o = u32_en(self.d, 4 + 4 * i)? as usize;
        let pos = self.entradas.checked_add(o).ok_or(IndexError::Corrupt("término fuera de rango"))?;
        let d: &'a [u8] = self.d;
        let mut r = Lector::new(d.get(pos..).ok_or(IndexError::Corrupt("término fuera de rango"))?);
        let t = r.str_ref()?;
        let off = r.u32()?;
        let cnt = r.u32()?;
        Ok((t, off, cnt))
    }
}

/// Intersección de dos listas ordenadas.
fn interseca(a: &[u32], b: &[u32]) -> Vec<u32> {
    let (mut i, mut j) = (0, 0);
    let mut out = Vec::new();
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => {
                out.push(a[i]);
                i += 1;
                j += 1;
            }
        }
    }
    out
}

/// Escaneo de solo la cabecera: lee el bloque HEAD de los primeros 4 KB de un `.mmpt2`.
/// No verifica el CRC de la tabla (no está en esos 4 KB); la validación completa se hace al abrir.
pub fn escanea_cabecera(prefijo: &[u8]) -> Option<Head> {
    if prefijo.len() < v2::HEADER_LEN || &prefijo[..4] != b"MMPT" || prefijo[4] != v2::VERSION {
        return None;
    }
    let head_off = u64::from_le_bytes(prefijo[20..28].try_into().ok()?) as usize;
    if head_off == 0 {
        return None;
    }
    let inicio = head_off.checked_add(v2::BLOCK_HEADER_LEN)?;
    let fin = inicio.checked_add(HEAD_LEN)?;
    if fin > prefijo.len() || fin > v2::HEAD_WINDOW || &prefijo[head_off..head_off + 4] != b"HEAD" {
        return None;
    }
    Head::decode(&prefijo[inicio..fin]).ok()
}

fn leer_facetas(datos: &[u8], n: usize) -> Result<BTreeMap<String, Vec<u32>>> {
    let mut r = Lector::new(datos);
    let total = r.u32()? as usize;
    let mut out = BTreeMap::new();
    for _ in 0..total {
        let clave = r.str_u16()?;
        let cuenta = r.u32()? as usize;
        let mut ids = Vec::with_capacity(cuenta.min(65_536));
        let mut pos = r.pos;
        let mut anterior = 0u32;
        for _ in 0..cuenta {
            let (delta, sig) = leer_varint(datos, pos).ok_or(IndexError::Truncated)?;
            pos = sig;
            anterior = anterior.wrapping_add(delta as u32);
            if anterior as usize >= n {
                return Err(IndexError::Corrupt("id de faceta fuera de rango"));
            }
            ids.push(anterior);
        }
        r.pos = pos;
        out.insert(clave, ids);
    }
    if !r.is_done() {
        return Err(IndexError::Corrupt("bytes sobrantes en facetas"));
    }
    Ok(out)
}

fn leer_orden(datos: &[u8], n: usize) -> Result<Vec<u32>> {
    if datos.len() != n * 4 {
        return Err(IndexError::Corrupt("longitud de orden"));
    }
    let v: Vec<u32> = datos.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    if v.iter().any(|&id| id as usize >= n) {
        return Err(IndexError::Corrupt("id de orden fuera de rango"));
    }
    Ok(v)
}

fn varints(ids: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(ids.len());
    let mut anterior = 0u32;
    for &id in ids {
        put_varint(&mut out, (id - anterior) as u64);
        anterior = id;
    }
    out
}

fn put_varint(out: &mut Vec<u8>, mut v: u64) {
    loop {
        let b = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            out.push(b);
            return;
        }
        out.push(b | 0x80);
    }
}

/// Lee un varint en `pos`. Devuelve el valor y la posición siguiente; nunca entra en pánico.
fn leer_varint(d: &[u8], mut pos: usize) -> Option<(u64, usize)> {
    let mut v = 0u64;
    let mut shift = 0u32;
    loop {
        let b = *d.get(pos)?;
        pos += 1;
        if shift >= 64 {
            return None;
        }
        v |= ((b & 0x7F) as u64) << shift;
        if b & 0x80 == 0 {
            return Some((v, pos));
        }
        shift += 7;
    }
}

/// Lee un u32 little endian en `pos` con comprobación de límites.
fn u32_en(d: &[u8], pos: usize) -> Result<u32> {
    let fin = pos.checked_add(4).ok_or(IndexError::Truncated)?;
    let b = d.get(pos..fin).ok_or(IndexError::Truncated)?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_str(out: &mut Vec<u8>, s: &str) -> Result<()> {
    let n = u16::try_from(s.len()).map_err(|_| IndexError::TooLarge("texto"))?;
    out.extend_from_slice(&n.to_le_bytes());
    out.extend_from_slice(s.as_bytes());
    Ok(())
}

/// Lector con comprobación de límites para el índice.
struct Lector<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Lector<'a> {
    fn new(d: &'a [u8]) -> Self {
        Lector { d, pos: 0 }
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let fin = self.pos.checked_add(n).ok_or(IndexError::Truncated)?;
        let s = self.d.get(self.pos..fin).ok_or(IndexError::Truncated)?;
        self.pos = fin;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    fn arr16(&mut self) -> Result<[u8; 16]> {
        let b = self.take(16)?;
        let mut a = [0u8; 16];
        a.copy_from_slice(b);
        Ok(a)
    }

    /// Texto con longitud u16, prestado del búfer original.
    fn str_ref(&mut self) -> Result<&'a str> {
        let n = self.u16()? as usize;
        let b = self.take(n)?;
        std::str::from_utf8(b).map_err(|_| IndexError::Corrupt("texto no UTF-8"))
    }

    fn str_u16(&mut self) -> Result<String> {
        self.str_ref().map(str::to_owned)
    }

    fn is_done(&self) -> bool {
        self.pos == self.d.len()
    }
}
