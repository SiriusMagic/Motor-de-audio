//! Índice de biblioteca (fase 3 de `FUTURO.md` §8.5): búsqueda por texto con prefijos y
//! errores de tipeo, filtros por faceta y órdenes por título, artista y fecha.
//!
//! Formato de `biblioteca.idx` (todo little endian; sección = etiqueta u8 · longitud u64 · datos):
//!
//! ```text
//! cabecera: "GIDX" · versión 1 · canciones u32 · secciones u32
//! TERM  diccionario ordenado: n u32; por término: longitud u16, texto, desplazamiento u32, cuenta u32
//! POST  listas de canciones: enteros con deltas en varint; al inicio de cada término, su longitud
//! FACE  facetas: n u32; por faceta: clave (longitud u16 + texto), cuenta u32, ids en varint con deltas
//! SONG  canciones: n u32, desplazamiento u32 de cada registro, y los registros: ruta, mtime, hash,
//!       título, artista, álbum, año, género, idioma, duración. Se leen bajo demanda.
//! ORDT  orden por título (ids u32) · ORDA  por artista · ORDD  por fecha
//! CRC32 de todo lo anterior (u32)
//! ```
//!
//! Lo que cambia frente a la idea original, y por qué:
//! - El diccionario es ordenado con búsqueda binaria, no un FST. Da lo mismo para prefijos y es mucho
//!   más simple de verificar. Un FST queda como mejora si las medidas lo piden.
//! - Los errores de tipeo se buscan recorriendo el diccionario con distancia de Levenshtein acotada,
//!   no con un autómata. El coste crece con el número de términos distintos, no con las canciones.
//! - El archivo se lee entero en memoria. Sin `mmap` (requiere `unsafe` o dependencias).
//! - Las facetas son listas de ids, no mapas de bits: un mapa de bits por artista ocupaba decenas de
//!   megabytes con miles de artistas. La búsqueda construye una máscara solo cuando hay filtros.
//! - No hay segmentos incrementales: se reconstruye. El escaneo (`escanea_cabecera`) sí lee solo
//!   los primeros 4 KB de cada archivo.
//!
//! Sin dependencias externas.

pub mod texto;

use std::collections::BTreeMap;

use crate::meta::head::{Head, LEN as HEAD_LEN};
use crate::v2;

pub const MAGIC: &[u8; 4] = b"GIDX";
pub const VERSION: u8 = 1;

const TAG_TERM: u8 = b'T';
const TAG_POST: u8 = b'P';
const TAG_FACE: u8 = b'F';
const TAG_SONG: u8 = b'S';
const TAG_ORDT: u8 = b'1';
const TAG_ORDA: u8 = b'2';
const TAG_ORDD: u8 = b'3';

/// Error de índice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexError {
    BadMagic,
    UnsupportedVersion(u8),
    Truncated,
    BadCrc,
    Corrupt(&'static str),
    TooLarge(&'static str),
}

impl std::fmt::Display for IndexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            IndexError::BadMagic => write!(f, "no es un índice GIDX"),
            IndexError::UnsupportedVersion(v) => write!(f, "versión de índice {v} no soportada"),
            IndexError::Truncated => write!(f, "índice truncado"),
            IndexError::BadCrc => write!(f, "CRC del índice incorrecto"),
            IndexError::Corrupt(m) => write!(f, "índice corrupto: {m}"),
            IndexError::TooLarge(m) => write!(f, "demasiado grande: {m}"),
        }
    }
}

impl std::error::Error for IndexError {}

pub type Result<T> = std::result::Result<T, IndexError>;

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

        let mut term = Vec::new();
        put_u32(&mut term, postings.len() as u32);
        let mut post = Vec::new();
        for (palabra, ids) in &postings {
            let bytes = varints(ids);
            let off = post.len() as u32;
            put_u16(&mut term, u16::try_from(palabra.len()).map_err(|_| IndexError::TooLarge("término"))?);
            term.extend_from_slice(palabra.as_bytes());
            put_u32(&mut term, off);
            put_u32(&mut term, ids.len() as u32);
            post.extend_from_slice(&bytes);
        }

        let mut face = Vec::new();
        put_u32(&mut face, facetas.len() as u32);
        for (clave, ids) in &facetas {
            put_u16(&mut face, u16::try_from(clave.len()).map_err(|_| IndexError::TooLarge("faceta"))?);
            face.extend_from_slice(clave.as_bytes());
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

        let secciones: [(u8, Vec<u8>); 7] = [
            (TAG_TERM, term),
            (TAG_POST, post),
            (TAG_FACE, face),
            (TAG_SONG, song),
            (TAG_ORDT, u32s(&por_titulo)),
            (TAG_ORDA, u32s(&por_artista)),
            (TAG_ORDD, u32s(&por_fecha)),
        ];
        let mut out = Vec::new();
        out.extend_from_slice(MAGIC);
        out.push(VERSION);
        put_u32(&mut out, n);
        put_u32(&mut out, secciones.len() as u32);
        for (tag, datos) in &secciones {
            out.push(*tag);
            out.extend_from_slice(&(datos.len() as u64).to_le_bytes());
            out.extend_from_slice(datos);
        }
        let crc = v2::crc32(&out);
        put_u32(&mut out, crc);
        Ok(out)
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

/// Índice abierto y listo para consultar. Guarda el archivo entero y solo rangos dentro de él.
pub struct Index {
    data: Vec<u8>,
    n: usize,
    registros: std::ops::Range<usize>,
    desplazamientos: Vec<u32>,
    terms: Vec<(String, u32, u32)>,
    post: std::ops::Range<usize>,
    facets: BTreeMap<String, Vec<u32>>,
    order_title: Vec<u32>,
    order_artist: Vec<u32>,
    order_date: Vec<u32>,
    /// Posición de cada canción en el orden por título (inverso de `order_title`).
    rango_titulo: Vec<u32>,
}

/// Rango de `parte` dentro de `base`. `parte` debe ser un subslice de `base`.
fn rango(base: &[u8], parte: &[u8]) -> std::ops::Range<usize> {
    let inicio = parte.as_ptr() as usize - base.as_ptr() as usize;
    inicio..inicio + parte.len()
}

/// Secciones ya validadas, con rangos dentro del archivo.
struct Partes {
    n: usize,
    desplazamientos: Vec<u32>,
    registros: std::ops::Range<usize>,
    terms: Vec<(String, u32, u32)>,
    post: std::ops::Range<usize>,
    facets: BTreeMap<String, Vec<u32>>,
    order_title: Vec<u32>,
    order_artist: Vec<u32>,
    order_date: Vec<u32>,
}

impl Partes {
    fn leer(data: &[u8]) -> Result<Self> {
        if data.len() < 4 || &data[..4] != MAGIC {
            return Err(IndexError::BadMagic);
        }
        if data.len() < 13 + 4 {
            return Err(IndexError::Truncated);
        }
        if data[4] != VERSION {
            return Err(IndexError::UnsupportedVersion(data[4]));
        }
        let cuerpo = &data[..data.len() - 4];
        let crc = u32::from_le_bytes([data[data.len() - 4], data[data.len() - 3], data[data.len() - 2], data[data.len() - 1]]);
        if v2::crc32(cuerpo) != crc {
            return Err(IndexError::BadCrc);
        }
        let mut r = Lector::new(&cuerpo[5..]);
        let n = r.u32()? as usize;
        let secciones = r.u32()? as usize;
        let mut term = None;
        let mut post = None;
        let mut face = None;
        let mut song = None;
        let mut ordt = None;
        let mut orda = None;
        let mut ordd = None;
        for _ in 0..secciones {
            let tag = r.u8()?;
            let len = r.u64()? as usize;
            let datos = r.take(len)?;
            match tag {
                TAG_TERM => term = Some(datos),
                TAG_POST => post = Some(datos),
                TAG_FACE => face = Some(datos),
                TAG_SONG => song = Some(datos),
                TAG_ORDT => ordt = Some(datos),
                TAG_ORDA => orda = Some(datos),
                TAG_ORDD => ordd = Some(datos),
                _ => return Err(IndexError::Corrupt("sección desconocida")),
            }
        }
        if !r.is_done() {
            return Err(IndexError::Corrupt("bytes sobrantes"));
        }
        let falta = || IndexError::Corrupt("falta una sección");

        let (desplazamientos, registros) = leer_canciones(song.ok_or_else(falta)?, n)?;
        let registros = rango(data, registros);
        let post_slice = post.ok_or_else(falta)?;
        let post = rango(data, post_slice);
        let terms = leer_terminos(term.ok_or_else(falta)?, post.len())?;
        let facets = leer_facetas(face.ok_or_else(falta)?, n)?;
        let order_title = leer_orden(ordt.ok_or_else(falta)?, n)?;
        let order_artist = leer_orden(orda.ok_or_else(falta)?, n)?;
        let order_date = leer_orden(ordd.ok_or_else(falta)?, n)?;
        Ok(Partes { n, desplazamientos, registros, terms, post, facets, order_title, order_artist, order_date })
    }
}

impl Index {
    /// Abre y valida un índice (copia el archivo una vez).
    pub fn open(data: &[u8]) -> Result<Self> {
        Self::open_owned(data.to_vec())
    }

    /// Abre y valida un índice sin copiar el archivo. Comprueba el CRC y los límites de cada sección.
    pub fn open_owned(data: Vec<u8>) -> Result<Self> {
        let p = Partes::leer(&data)?;
        let mut rango_titulo = vec![0u32; p.n];
        for (pos, &id) in p.order_title.iter().enumerate() {
            rango_titulo[id as usize] = pos as u32;
        }
        Ok(Index {
            rango_titulo,
            n: p.n,
            registros: p.registros,
            desplazamientos: p.desplazamientos,
            terms: p.terms,
            post: p.post,
            facets: p.facets,
            order_title: p.order_title,
            order_artist: p.order_artist,
            order_date: p.order_date,
            data,
        })
    }

    /// Número de canciones.
    pub fn len(&self) -> usize {
        self.n
    }

    /// `true` si el índice no tiene canciones.
    pub fn is_empty(&self) -> bool {
        self.n == 0
    }

    /// Lee la canción `id` del archivo. `None` si el id no existe o el registro está dañado.
    pub fn song(&self, id: u32) -> Option<Song> {
        let off = *self.desplazamientos.get(id as usize)? as usize;
        let reg = self.data.get(self.registros.clone())?;
        let mut r = Lector::new(reg.get(off..)?);
        let path = r.str_u16().ok()?;
        let mtime = r.u64().ok()?;
        let hash = r.arr16().ok()?;
        let title = r.str_u16().ok()?;
        let artist = r.str_u16().ok()?;
        let album = r.str_u16().ok()?;
        let year = r.u16().ok()?;
        let genre = r.u16().ok()?;
        let l = r.take(3).ok()?;
        let lang = [l[0], l[1], l[2]];
        let duration_frames = r.u64().ok()?;
        Some(Song { path, mtime, hash, title, artist, album, year, genre, lang, duration_frames })
    }

    /// Canciones en orden de título.
    pub fn by_title(&self) -> &[u32] {
        &self.order_title
    }

    /// Canciones en orden de artista y luego de título.
    pub fn by_artist(&self) -> &[u32] {
        &self.order_artist
    }

    /// Canciones en orden de año y luego de título.
    pub fn by_date(&self) -> &[u32] {
        &self.order_date
    }

    /// Búsqueda con erratas: cada palabra debe aparecer (la última admite prefijo); si una palabra no
    /// aparece, se admiten erratas de 1 o 2 letras, según su longitud. Los filtros son claves de
    /// faceta (`genero:17`, `idioma:spa`, `decada:1990`, `artista:nombre`) y se combinan con AND.
    ///
    /// Devuelve los ids en orden de título.
    pub fn search(&self, consulta: &str, filtros: &[&str]) -> Vec<u32> {
        self.busca(consulta, filtros, true)
    }

    /// Búsqueda exacta: igual que `search`, sin erratas. Es la que se compara con FTS5.
    pub fn search_exacta(&self, consulta: &str, filtros: &[&str]) -> Vec<u32> {
        self.busca(consulta, filtros, false)
    }

    fn busca(&self, consulta: &str, filtros: &[&str], erratas: bool) -> Vec<u32> {
        let palabras = texto::palabras(consulta);
        let mut conjunto: Option<Vec<u32>> = None;
        for (i, p) in palabras.iter().enumerate() {
            let es_ultima = i + 1 == palabras.len();
            let ids = self.ids_de_palabra(p, es_ultima, erratas);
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
            let mut m = vec![u64::MAX; self.n.div_ceil(64)];
            for clave in filtros {
                let Some(ids) = self.facets.get(*clave) else {
                    return Vec::new();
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
            None => self.order_title.iter().copied().filter(|&id| filtrar(id)).collect(),
            // Con palabras: se ordenan solo los resultados, no todo el índice.
            Some(ids) => {
                let mut resultado: Vec<u32> = ids
                    .into_iter()
                    .filter(|&id| (id as usize) < self.n && filtrar(id))
                    .collect();
                resultado.sort_unstable_by_key(|&id| self.rango_titulo[id as usize]);
                resultado
            }
        }
    }

    fn ids_de_palabra(&self, p: &str, prefijo: bool, erratas: bool) -> Vec<u32> {
        let mut ids = self.exactas(p, prefijo);
        if ids.is_empty() && erratas {
            // Palabras de 6 letras o más admiten 2 erratas (incluye intercambio de letras);
            // de 4 a 5, una; más cortas, ninguna.
            let max = match p.chars().count() {
                n if n >= 6 => 2,
                n if n >= 4 => 1,
                _ => 0,
            };
            if max > 0 {
                for (t, off, cnt) in &self.terms {
                    if texto::distancia_acotada(p, t, max).is_some() {
                        ids.extend(self.lista(*off, *cnt));
                    }
                }
                ids.sort_unstable();
                ids.dedup();
            }
        }
        ids
    }

    fn exactas(&self, p: &str, prefijo: bool) -> Vec<u32> {
        let inicio = self.terms.partition_point(|(t, _, _)| t.as_str() < p);
        let mut ids = Vec::new();
        for (t, off, cnt) in &self.terms[inicio..] {
            if prefijo {
                if !t.starts_with(p) {
                    break;
                }
            } else if t != p {
                break;
            }
            ids.extend(self.lista(*off, *cnt));
        }
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    fn lista(&self, off: u32, cnt: u32) -> Vec<u32> {
        let mut out = Vec::with_capacity(cnt as usize);
        let post = &self.data[self.post.clone()];
        let mut pos = off as usize;
        let mut anterior = 0u32;
        for _ in 0..cnt {
            let Some((delta, sig)) = leer_varint(post, pos) else { break };
            pos = sig;
            anterior = anterior.wrapping_add(delta as u32);
            out.push(anterior);
        }
        out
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

fn leer_canciones(datos: &[u8], n: usize) -> Result<(Vec<u32>, &[u8])> {
    let mut r = Lector::new(datos);
    if r.u32()? as usize != n {
        return Err(IndexError::Corrupt("número de canciones"));
    }
    let tabla = r.take(n.checked_mul(4).ok_or(IndexError::TooLarge("canciones"))?)?;
    let desplazamientos: Vec<u32> = tabla.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    let registros = &datos[r.pos..];
    if desplazamientos.iter().any(|&o| o as usize > registros.len()) {
        return Err(IndexError::Corrupt("desplazamiento de canción fuera de rango"));
    }
    if n > 0 && desplazamientos[0] != 0 {
        return Err(IndexError::Corrupt("primer registro no está al inicio"));
    }
    Ok((desplazamientos, registros))
}

fn leer_terminos(datos: &[u8], largo_post: usize) -> Result<Vec<(String, u32, u32)>> {
    let mut r = Lector::new(datos);
    let n = r.u32()? as usize;
    let mut out = Vec::with_capacity(n.min(65_536));
    let mut anterior: Option<String> = None;
    for _ in 0..n {
        let t = r.str_u16()?;
        if anterior.as_ref().is_some_and(|a| *a >= t) {
            return Err(IndexError::Corrupt("diccionario desordenado"));
        }
        let off = r.u32()?;
        let cnt = r.u32()?;
        if off as usize > largo_post {
            return Err(IndexError::Corrupt("lista fuera de rango"));
        }
        anterior = Some(t.clone());
        out.push((t, off, cnt));
    }
    if !r.is_done() {
        return Err(IndexError::Corrupt("bytes sobrantes en términos"));
    }
    Ok(out)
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

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

fn put_u16(out: &mut Vec<u8>, v: u16) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_u32(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_str(out: &mut Vec<u8>, s: &str) -> Result<()> {
    put_u16(out, u16::try_from(s.len()).map_err(|_| IndexError::TooLarge("texto"))?);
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

    fn str_u16(&mut self) -> Result<String> {
        let n = self.u16()? as usize;
        let b = self.take(n)?;
        std::str::from_utf8(b).map(str::to_owned).map_err(|_| IndexError::Corrupt("texto no UTF-8"))
    }

    fn is_done(&self) -> bool {
        self.pos == self.d.len()
    }
}
