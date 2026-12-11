//! Lectura y escritura de MMPT desde el convertidor.
//!
//! Lectura: acepta v1 y v2 (`mmpt_core::v2::open_any`).
//! Escritura: `.mmpt2` (perfil música) con estos bloques en este orden; `.mmpt5` (`crate::video`) lleva los mismos
//! y además `VIDF`:
//!
//! - `HEAD` (crítico): ficha de 1024 bytes (título, artista, álbum, duración, Hz, canales, bits).
//! - `TRAK` (crítico): una pista de audio GSBI.
//! - `AUDF` (crítico): PCM sin pérdida en GSBI.
//! - `LOUD` (no crítico): sonoridad medida (BS.1770) y ganancia de pista.
//! - `HASH` (no crítico): MD5 del PCM.
//! - `SEEK` (no crítico): puntos de salto por bloque GSBI.
//! - `TAGS` (no crítico): etiquetas de la fuente, si las tiene.
//! - `PICT` (no crítico): portada de la fuente, si la tiene.
//! - `LYRC` (no crítico): letra de la fuente, si la tiene (sin tiempos: todas las líneas a 0 ms).
//! - `ORIG` (no crítico): de dónde vino la fuente.

use mmpt_core::container::KIND_AUDIO;
use mmpt_core::gosbi::{self, Pcm};
use mmpt_core::meta::{hash, head::Head, loud, lyrc::Lyrics, orig, pict::Picture, seek::SeekTable, tags::Tags, trak::Trak};
use mmpt_core::v2::{self, AnyContainer, Block, BLOCK_CRITICAL, PROFILE_MUSIC};

/// Bits de la máscara de módulos de HEAD.
const MOD_TAGS: u32 = 1 << 0;
const MOD_LOUD: u32 = 1 << 1;
const MOD_HASH: u32 = 1 << 2;
const MOD_SEEK: u32 = 1 << 3;
const MOD_ORIG: u32 = 1 << 4;
const MOD_PICT: u32 = 1 << 5;
const MOD_LYRC: u32 = 1 << 6;

/// Datos de la fuente que van a HEAD, TAGS y ORIG.
#[derive(Debug, Default)]
pub struct Ficha {
    pub titulo: String,
    pub artista: String,
    pub album: String,
    pub etiquetas: Vec<(String, String)>,
    pub origen: String,
    /// Año de la grabación (0 si no se sabe).
    pub anio: u16,
    pub portada: Option<Picture>,
    pub letras: Option<Lyrics>,
}

impl Ficha {
    /// Ficha con lo que trae la fuente; `titulo` es el de reserva si la fuente no trae título.
    pub fn con_extras(titulo: &str, origen: String, extras: crate::etiquetas::Extras) -> Ficha {
        let mut etiquetas = extras.etiquetas;
        etiquetas.push((crate::etiquetas::MARCA_FUENTE.into(), "1".into()));
        Ficha {
            titulo: extras.titulo.unwrap_or_else(|| titulo.into()),
            artista: extras.artista.unwrap_or_default(),
            album: extras.album.unwrap_or_default(),
            etiquetas,
            origen,
            anio: extras.anio,
            portada: extras.portada,
            letras: extras.letras.as_deref().and_then(crate::etiquetas::letras_lyrc),
        }
    }
}

/// Extrae el PCM de la primera pista de audio, sea v1 o v2.
pub fn pcm_from_mmpt(data: &[u8]) -> Result<Pcm, String> {
    match v2::open_any(data).map_err(|e| e.to_string())? {
        AnyContainer::V1(c) => {
            let i = c
                .tracks()
                .iter()
                .position(|t| t.kind == KIND_AUDIO)
                .ok_or("el contenedor no tiene pista de audio")?;
            c.decode_audio(i).map_err(|e| e.to_string())
        }
        AnyContainer::V2(c) => {
            if !c.is_playable() {
                return Err(format!("bloques críticos desconocidos: {:?}", c.unknown_critical()));
            }
            let audio = c.block(*b"AUDF").ok_or("sin bloque AUDF")?;
            gosbi::decode(audio.payload).map_err(|e| format!("decodificar GSBI: {e:?}"))
        }
    }
}

/// Escribe un `.mmpt2` con el PCM dado, sin pérdida.
pub fn write_mmpt2(pcm: &Pcm, ficha: &Ficha) -> Result<Vec<u8>, String> {
    let partes = PartesAudio::de(pcm, ficha)?;
    v2::write(PROFILE_MUSIC, 0, &partes.bloques()).map_err(|e| e.to_string())
}

/// Bloques de audio y ficha ya codificados (HEAD, TRAK, AUDF, LOUD, HASH, SEEK, TAGS, PICT, LYRC, ORIG): los mismos
/// en `.mmpt2` y en `.mmpt5`.
pub(crate) struct PartesAudio {
    head: Vec<u8>,
    trak: Vec<u8>,
    gsb: Vec<u8>,
    loud: Vec<u8>,
    hash: Vec<u8>,
    seek: Vec<u8>,
    meta: BloquesFicha,
    origen: Option<Vec<u8>>,
}

impl PartesAudio {
    pub(crate) fn de(pcm: &Pcm, ficha: &Ficha) -> Result<Self, String> {
        let (gsb, indice) = gosbi::encode_indexed(pcm).map_err(|e| format!("codificar GSBI: {e:?}"))?;
        let ch = pcm.channels as u64;
        let fotogramas = pcm.samples.len() as u64 / ch.max(1);

        let mut modulos = MOD_LOUD | MOD_HASH | MOD_SEEK;
        let meta = BloquesFicha::de(ficha)?;
        modulos |= meta.modulos;
        let origen = (!ficha.origen.is_empty()).then(|| orig::encode(&ficha.origen));
        if origen.is_some() {
            modulos |= MOD_ORIG;
        }

        let head = Head {
            title: recorta(&ficha.titulo, 255),
            artist: recorta(&ficha.artista, 255),
            album: recorta(&ficha.album, 255),
            duration_frames: fotogramas,
            sample_rate: pcm.sample_rate,
            channels: pcm.channels,
            bits: pcm.bits,
            year: ficha.anio,
            genre_id: 0,
            lang: *b"und",
            modules: modulos,
        }
        .encode()
        .map_err(|e| e.to_string())?;

        let trak = Trak {
            kind: KIND_AUDIO,
            codec: trak_codec(),
            channels: pcm.channels,
            sample_rate: pcm.sample_rate,
            bits: pcm.bits,
            lang: *b"und",
        }
        .encode();

        let seek = SeekTable { points: indice.iter().map(|&(muestra, bit)| (muestra, bit)).collect() }
            .encode()
            .map_err(|e| e.to_string())?;
        Ok(PartesAudio { head, trak, gsb, loud: loud::measure(pcm).encode(), hash: hash::encode(pcm), seek, meta, origen })
    }

    /// Bloques en el orden del archivo (HEAD primero).
    pub(crate) fn bloques(&self) -> Vec<Block<'_>> {
        let mut bloques = vec![
            Block { ty: *b"HEAD", flags: BLOCK_CRITICAL, version: 1, payload: &self.head },
            Block { ty: *b"TRAK", flags: BLOCK_CRITICAL, version: 1, payload: &self.trak },
            Block { ty: *b"AUDF", flags: BLOCK_CRITICAL, version: 1, payload: &self.gsb },
            Block { ty: *b"LOUD", flags: 0, version: 1, payload: &self.loud },
            Block { ty: *b"HASH", flags: 0, version: 1, payload: &self.hash },
            Block { ty: *b"SEEK", flags: 0, version: 1, payload: &self.seek },
        ];
        self.meta.anade(&mut bloques);
        if let Some(o) = &self.origen {
            bloques.push(Block { ty: *b"ORIG", flags: 0, version: 1, payload: o });
        }
        bloques
    }
}

/// Bloques TAGS, PICT y LYRC ya codificados, y sus bits de módulo en HEAD.
struct BloquesFicha {
    tags: Option<Vec<u8>>,
    pict: Option<Vec<u8>>,
    lyrc: Option<Vec<u8>>,
    modulos: u32,
}

impl BloquesFicha {
    fn de(ficha: &Ficha) -> Result<Self, String> {
        let mut modulos = 0;
        let tags = if ficha.etiquetas.is_empty() {
            None
        } else {
            modulos |= MOD_TAGS;
            Some(Tags { entries: ficha.etiquetas.clone() }.encode().map_err(|e| e.to_string())?)
        };
        // Una portada o una letra que no se pueda codificar no impide convertir la canción.
        let pict = ficha.portada.as_ref().and_then(|p| p.encode().ok());
        if pict.is_some() {
            modulos |= MOD_PICT;
        }
        let lyrc = ficha.letras.as_ref().and_then(|l| l.encode().ok());
        if lyrc.is_some() {
            modulos |= MOD_LYRC;
        }
        Ok(BloquesFicha { tags, pict, lyrc, modulos })
    }

    fn anade<'a>(&'a self, bloques: &mut Vec<Block<'a>>) {
        for (ty, datos) in [(*b"TAGS", &self.tags), (*b"PICT", &self.pict), (*b"LYRC", &self.lyrc)] {
            if let Some(d) = datos {
                bloques.push(Block { ty, flags: 0, version: 1, payload: d });
            }
        }
    }
}

/// Reescribe la ficha (HEAD, TAGS, PICT, LYRC) de un `.mmpt2` sin tocar el audio: los demás bloques se copian tal
/// cual. Lo que la ficha nueva no trae (por ejemplo, sin portada) desaparece; el resto de HEAD (duración, formato) se
/// conserva. Sirve para completar archivos convertidos antes de que el convertidor guardara etiquetas.
pub fn reescribe_ficha(mmpt2: &[u8], ficha: &Ficha) -> Result<Vec<u8>, String> {
    let c = v2::Mmpt2::open(mmpt2).map_err(|e| e.to_string())?;
    if c.profile() != PROFILE_MUSIC {
        return Err("no es un .mmpt2 de música".into());
    }
    let vieja = c.block(*b"HEAD").ok_or("sin bloque HEAD")?;
    let vieja = Head::decode(vieja.payload).map_err(|e| e.to_string())?;
    let meta = BloquesFicha::de(ficha)?;
    let head = Head {
        title: recorta(&ficha.titulo, 255),
        artist: recorta(&ficha.artista, 255),
        album: recorta(&ficha.album, 255),
        year: if ficha.anio != 0 { ficha.anio } else { vieja.year },
        modules: (vieja.modules & !(MOD_TAGS | MOD_PICT | MOD_LYRC)) | meta.modulos,
        ..vieja
    }
    .encode()
    .map_err(|e| e.to_string())?;
    let mut bloques = vec![Block { ty: *b"HEAD", flags: BLOCK_CRITICAL, version: 1, payload: &head }];
    for b in c.blocks() {
        if !matches!(&b.ty, b"HEAD" | b"TAGS" | b"PICT" | b"LYRC") {
            bloques.push(Block { ty: b.ty, flags: b.flags, version: b.version, payload: b.payload });
        }
    }
    meta.anade(&mut bloques);
    v2::write(PROFILE_MUSIC, c.flags() & !v2::FLAG_TABLE_FIRST, &bloques).map_err(|e| e.to_string())
}

fn trak_codec() -> u8 {
    mmpt_core::meta::trak::CODEC_GSBI
}

/// Recorta un texto a `max` bytes sin partir ningún carácter.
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
