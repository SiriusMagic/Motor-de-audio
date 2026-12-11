//! Etiquetas, portada y letras de la fuente (MP3, AAC/M4A, Vorbis, FLAC) para guardarlas en el `.mmpt2`.
//!
//! Solo lee metadatos: no decodifica audio. Vive en el convertidor porque es el único lugar que conoce formatos
//! ajenos; el motor y la app solo leen los bloques `HEAD`, `TAGS`, `PICT` y `LYRC` del `.mmpt2`.
//!
//! - MP3: ID3v2 (TIT2, TPE1, TALB, TPE2, TCON, TDRC/TYER, TRCK, TPOS, TCOM, COMM, USLT, APIC).
//! - AAC/M4A/MP4: átomos `ilst` (©nam, ©ART, ©alb, aART, ©gen, ©day, trkn, disk, ©wrt, ©cmt, ©lyr, covr).
//! - Vorbis (Ogg) y FLAC: comentarios Vorbis (TITLE, ARTIST…, LYRICS) e imagen (`METADATA_BLOCK_PICTURE` o bloque
//!   `PICTURE` de FLAC).
//!
//! Nunca entra en pánico con datos dañados: lo que no se entiende se ignora.

use std::io::Cursor;

use mmpt_core::meta::lyrc::{Line, Lyrics};
use mmpt_core::meta::pict::{Picture, ROL_PORTADA};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::{MetadataOptions, MetadataRevision, RawValue, StandardTag, StandardVisualKey, Tag};

use crate::importa::flac;

/// Portada más grande que esto no se guarda (una portada normal pesa entre 50 KB y 2 MB).
pub const MAX_PORTADA: usize = 8 * 1024 * 1024;
/// Letras más largas que esto se cortan.
const MAX_LINEAS: usize = 4000;
/// Texto máximo de una línea de letra (el bloque LYRC admite 65 535 bytes por línea).
const MAX_LINEA: usize = 2000;
/// Etiqueta que dice «las etiquetas de la fuente ya se leyeron» (para no volver a hacerlo).
pub const MARCA_FUENTE: &str = "FUENTE_LEIDA";

/// Lo que se saca de la fuente. Todo es opcional.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Extras {
    pub titulo: Option<String>,
    pub artista: Option<String>,
    pub album: Option<String>,
    /// Año (de la fecha de grabación o publicación), 0 si no hay.
    pub anio: u16,
    /// Etiquetas normalizadas (`TITLE`, `ARTIST`, `ALBUM`, `ALBUMARTIST`, `GENRE`, `DATE`, `TRACKNUMBER`,
    /// `DISCNUMBER`, `COMPOSER`, `COMMENT`), sin repetir clave.
    pub etiquetas: Vec<(String, String)>,
    pub portada: Option<Picture>,
    pub letras: Option<String>,
}

impl Extras {
    /// Guarda una etiqueta normalizada si aún no está y no viene vacía.
    fn pon(&mut self, clave: &str, valor: &str) {
        let valor = valor.trim();
        if valor.is_empty() || self.etiquetas.iter().any(|(k, _)| k == clave) {
            return;
        }
        let valor = recorta(valor, 4000);
        match clave {
            "TITLE" if self.titulo.is_none() => self.titulo = Some(valor.clone()),
            "ARTIST" if self.artista.is_none() => self.artista = Some(valor.clone()),
            "ALBUM" if self.album.is_none() => self.album = Some(valor.clone()),
            "DATE" if self.anio == 0 => self.anio = anio_de(&valor),
            _ => {}
        }
        self.etiquetas.push((clave.to_owned(), valor));
    }

    fn pon_letras(&mut self, texto: &str) {
        if self.letras.is_none() && !texto.trim().is_empty() {
            self.letras = Some(texto.to_owned());
        }
    }

    fn pon_portada(&mut self, mime: Option<&str>, datos: &[u8], frontal: bool) {
        if datos.is_empty() || datos.len() > MAX_PORTADA {
            return;
        }
        // Una portada frontal sustituye a cualquier otra imagen; la primera imagen sirve si no hay frontal.
        if self.portada.is_some() && !frontal {
            return;
        }
        let Some(mime) = mime.filter(|m| m.starts_with("image/")).map(str::to_owned).or_else(|| mime_de(datos)) else {
            return;
        };
        if mime.len() > 255 {
            return;
        }
        if frontal || self.portada.is_none() {
            self.portada = Some(Picture { role: ROL_PORTADA, mime, data: datos.to_vec() });
        }
    }

    /// true si no trae nada que guardar.
    pub fn vacio(&self) -> bool {
        self.etiquetas.is_empty() && self.portada.is_none() && self.letras.is_none()
    }
}

/// Lee etiquetas, portada y letras de una fuente, reconociendo el formato por el contenido. Sin decodificar audio.
pub fn leer(data: &[u8], extension: &str) -> Extras {
    if data.starts_with(b"fLaC") {
        return de_flac(data);
    }
    if data.len() >= 12 && &data[..4] == b"RIFF" && &data[8..12] == b"WAVE" {
        return Extras::default();
    }
    let mss = MediaSourceStream::new(Box::new(Cursor::new(data.to_vec())), Default::default());
    let mut hint = Hint::new();
    if !extension.is_empty() {
        hint.with_extension(extension);
    }
    match symphonia::default::get_probe().probe(&hint, mss, FormatOptions::default(), MetadataOptions::default()) {
        Ok(mut format) => de_formato(format.as_mut()),
        Err(_) => Extras::default(),
    }
}

/// Recorre todas las revisiones de metadatos que el lector de formato ya tiene (las de ID3 delante del MP3 incluidas).
pub fn de_formato(format: &mut dyn FormatReader) -> Extras {
    let mut extras = Extras::default();
    let mut log = format.metadata();
    loop {
        if let Some(rev) = log.current() {
            de_revision(rev, &mut extras);
        }
        if log.pop().is_none() {
            break;
        }
    }
    extras
}

fn de_revision(rev: &MetadataRevision, extras: &mut Extras) {
    let contenedores = std::iter::once(&rev.media).chain(rev.per_track.iter().map(|t| &t.metadata));
    for meta in contenedores {
        for tag in &meta.tags {
            de_tag(tag, extras);
        }
        for visual in &meta.visuals {
            let frontal = matches!(visual.usage, Some(StandardVisualKey::FrontCover));
            extras.pon_portada(visual.media_type.as_deref(), &visual.data, frontal);
        }
    }
}

fn de_tag(tag: &Tag, extras: &mut Extras) {
    if let Some(std) = &tag.std {
        match std {
            StandardTag::TrackTitle(v) => extras.pon("TITLE", v),
            StandardTag::Artist(v) => extras.pon("ARTIST", v),
            StandardTag::Album(v) => extras.pon("ALBUM", v),
            StandardTag::AlbumArtist(v) => extras.pon("ALBUMARTIST", v),
            StandardTag::Genre(v) => extras.pon("GENRE", v),
            StandardTag::Composer(v) => extras.pon("COMPOSER", v),
            StandardTag::Comment(v) => extras.pon("COMMENT", v),
            StandardTag::RecordingDate(v) | StandardTag::ReleaseDate(v) | StandardTag::OriginalReleaseDate(v) => {
                extras.pon("DATE", v)
            }
            StandardTag::RecordingYear(y) | StandardTag::ReleaseYear(y) | StandardTag::OriginalReleaseYear(y) => {
                extras.pon("DATE", &y.to_string())
            }
            StandardTag::TrackNumber(n) => extras.pon("TRACKNUMBER", &n.to_string()),
            StandardTag::DiscNumber(n) => extras.pon("DISCNUMBER", &n.to_string()),
            StandardTag::Lyrics(v) => extras.pon_letras(v),
            _ => {}
        }
        return;
    }
    // Lo que Symphonia no traduce: la letra de ID3 (USLT) y las etiquetas Vorbis/ID3 con su clave original.
    let texto = match &tag.raw.value {
        RawValue::String(s) => s.as_str().to_owned(),
        RawValue::StringList(l) => l.join("; "),
        _ => return,
    };
    let mut clave = tag.raw.key.to_ascii_uppercase();
    // TXXX («texto libre»): lo que cuenta es su descripción (ffmpeg guarda la letra como TXXX «USLT» o «lyrics»).
    if clave == "TXXX" {
        if let Some(desc) = tag.raw.sub_fields.iter().flat_map(|f| f.iter()).find_map(|f| match &f.value {
            RawValue::String(d) => Some(d.to_ascii_uppercase()),
            _ => None,
        }) {
            clave = desc;
        }
    }
    match clave.as_str() {
        "USLT" | "ULT" | "LYRICS" | "UNSYNCEDLYRICS" | "©LYR" => extras.pon_letras(&texto),
        "TITLE" | "TIT2" => extras.pon("TITLE", &texto),
        "ARTIST" | "TPE1" => extras.pon("ARTIST", &texto),
        "ALBUM" | "TALB" => extras.pon("ALBUM", &texto),
        _ => {}
    }
}

fn de_flac(data: &[u8]) -> Extras {
    let mut extras = Extras::default();
    for (k, v) in flac::read_comments(data) {
        match k.as_str() {
            "LYRICS" | "UNSYNCEDLYRICS" => extras.pon_letras(&v),
            "TITLE" | "ARTIST" | "ALBUM" | "ALBUMARTIST" | "GENRE" | "DATE" | "TRACKNUMBER" | "DISCNUMBER"
            | "COMPOSER" | "COMMENT" => extras.pon(&k, &v),
            "YEAR" => extras.pon("DATE", &v),
            _ => {}
        }
    }
    if let Some(p) = flac::read_picture(data) {
        extras.pon_portada(Some(&p.mime), &p.data, p.front);
    }
    extras
}

/// Letras a bloque `LYRC`. Con marcas `[mm:ss.cc]` (LRC) cada línea lleva su instante; sin marcas, todas las líneas
/// van a 0 ms (letra sin tiempos). Las líneas de datos LRC (`[ar:…]`, `[ti:…]`) se descartan.
pub fn letras_lyrc(texto: &str) -> Option<Lyrics> {
    let mut con_tiempo: Vec<Line> = Vec::new();
    let mut sin_tiempo: Vec<Line> = Vec::new();
    for linea in texto.lines() {
        let mut resto = linea.trim();
        let mut marcas = Vec::new();
        while let Some(cuerpo) = resto.strip_prefix('[') {
            let Some(fin) = cuerpo.find(']') else { break };
            match marca_ms(&cuerpo[..fin]) {
                Some(ms) => marcas.push(ms),
                None if marcas.is_empty() && cuerpo[..fin].contains(':') => {
                    resto = "";
                    break;
                }
                None => break,
            }
            resto = cuerpo[fin + 1..].trim_start();
        }
        let texto = recorta(resto.trim(), MAX_LINEA);
        if marcas.is_empty() {
            if !(texto.is_empty() && sin_tiempo.is_empty()) {
                sin_tiempo.push(Line { start_ms: 0, text: texto, words: Vec::new() });
            }
        } else {
            for ms in marcas {
                con_tiempo.push(Line { start_ms: ms, text: texto.clone(), words: Vec::new() });
            }
        }
    }
    let mut lines = if con_tiempo.is_empty() {
        while sin_tiempo.last().is_some_and(|l| l.text.is_empty()) {
            sin_tiempo.pop();
        }
        sin_tiempo
    } else {
        con_tiempo.sort_by_key(|l| l.start_ms);
        con_tiempo
    };
    lines.truncate(MAX_LINEAS);
    if lines.iter().all(|l| l.text.is_empty()) {
        return None;
    }
    Some(Lyrics { lang: *b"und", lines })
}

/// `mm:ss`, `mm:ss.c`, `mm:ss.cc` o `mm:ss.ccc` a milisegundos.
fn marca_ms(s: &str) -> Option<u32> {
    let (min, resto) = s.split_once(':')?;
    let (seg, frac) = resto.split_once('.').unwrap_or((resto, ""));
    let min: u32 = min.trim().parse().ok()?;
    let seg: u32 = seg.trim().parse().ok()?;
    if seg >= 60 || frac.len() > 3 || !frac.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let frac_ms = match frac.len() {
        0 => 0,
        1 => frac.parse::<u32>().ok()? * 100,
        2 => frac.parse::<u32>().ok()? * 10,
        _ => frac.parse::<u32>().ok()?,
    };
    min.checked_mul(60_000)?.checked_add(seg * 1000 + frac_ms)
}

/// Año de una fecha («2019», «2019-05-03», «2019/05»). 0 si no se entiende.
pub fn anio_de(fecha: &str) -> u16 {
    let digitos: String = fecha.trim().chars().take(4).collect();
    match digitos.parse::<u16>() {
        Ok(y) if (1000..=9999).contains(&y) && digitos.len() == 4 => y,
        _ => 0,
    }
}

/// Tipo de imagen por sus primeros bytes (JPEG, PNG, WebP, GIF).
fn mime_de(datos: &[u8]) -> Option<String> {
    let m = if datos.starts_with(&[0xFF, 0xD8, 0xFF]) {
        "image/jpeg"
    } else if datos.starts_with(b"\x89PNG") {
        "image/png"
    } else if datos.len() >= 12 && &datos[..4] == b"RIFF" && &datos[8..12] == b"WEBP" {
        "image/webp"
    } else if datos.starts_with(b"GIF8") {
        "image/gif"
    } else {
        return None;
    };
    Some(m.to_owned())
}

/// Recorta a `max` bytes sin partir ningún carácter.
fn recorta(s: &str, max: usize) -> String {
    if s.len() <= max {
        return s.to_owned();
    }
    let mut fin = max;
    while !s.is_char_boundary(fin) {
        fin -= 1;
    }
    s[..fin].to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_con_tiempos_se_ordena_y_descarta_datos() {
        let l = letras_lyrc("[ar:Alguien]\n[00:12.50]Hola\n[00:05.00][01:00.1]Coro\nsin marca").unwrap();
        let v: Vec<_> = l.lines.iter().map(|x| (x.start_ms, x.text.as_str())).collect();
        assert_eq!(v, vec![(5000, "Coro"), (12500, "Hola"), (60100, "Coro")]);
    }

    #[test]
    fn letra_sin_tiempos_va_a_cero_y_conserva_estrofas() {
        let l = letras_lyrc("\nUno\n\nDos\n\n").unwrap();
        let v: Vec<_> = l.lines.iter().map(|x| (x.start_ms, x.text.as_str())).collect();
        assert_eq!(v, vec![(0, "Uno"), (0, ""), (0, "Dos")]);
        assert!(letras_lyrc("  \n \n").is_none());
    }

    #[test]
    fn anio_y_tipo_de_imagen() {
        assert_eq!(anio_de("2019-05-03"), 2019);
        assert_eq!(anio_de("19"), 0);
        assert_eq!(anio_de("abcd"), 0);
        assert_eq!(mime_de(&[0xFF, 0xD8, 0xFF, 0xE0]).as_deref(), Some("image/jpeg"));
        assert_eq!(mime_de(b"\x89PNG\r\n"), Some("image/png".into()));
        assert_eq!(mime_de(b"basura"), None);
    }

    #[test]
    fn la_portada_frontal_gana_y_las_enormes_se_ignoran() {
        let mut e = Extras::default();
        e.pon_portada(None, b"\x89PNGotra", false);
        e.pon_portada(None, &[0xFF, 0xD8, 0xFF, 1], true);
        assert_eq!(e.portada.as_ref().unwrap().mime, "image/jpeg");
        e.pon_portada(None, b"\x89PNGdespues", false);
        assert_eq!(e.portada.as_ref().unwrap().mime, "image/jpeg");
        let mut g = Extras::default();
        g.pon_portada(Some("image/png"), &vec![0u8; MAX_PORTADA + 1], true);
        assert!(g.portada.is_none());
    }

    #[test]
    fn basura_no_hace_panico() {
        assert!(leer(b"", "mp3").vacio());
        assert!(leer(&[0u8; 300], "m4a").vacio());
        assert!(leer(b"fLaC\x86\x00\x00\x05abc", "flac").vacio());
    }
}
