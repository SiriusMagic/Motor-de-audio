//! Lectores con pérdida para el convertidor: AAC (MP4/M4A), MP3 y Vorbis (Ogg).
//!
//! Decodifica con Symphonia (MPL-2.0, Rust puro, usado sin modificar) y entrega PCM de 24 bits
//! listo para `.mmpt2`. Estos formatos nunca salen de esta carpeta: el motor y la app no los leen.
//! La pérdida de la fuente no se recupera; `ORIG` deja anotado el origen.
//!
//! Limitaciones actuales: no aplica el recorte de retardo del codificador (gapless), así que la
//! duración puede diferir de la de la fuente en unos milisegundos. Opus no está: Symphonia no
//! trae decodificador de Opus.

use std::io::Cursor;
use std::path::Path;

use mmpt_core::gosbi::Pcm;
use symphonia::core::audio::sample::Sample;
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::errors::Error as SymError;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

/// Decodifica la primera pista de audio de un archivo con pérdida a PCM de 24 bits.
/// El formato se reconoce por el contenido; la extensión solo es una pista.
pub fn decodifica(path: &Path) -> Result<Pcm, String> {
    let data = std::fs::read(path).map_err(|e| format!("abrir entrada: {e}"))?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    decodifica_bytes(data, ext)
}

/// Igual que [`decodifica`], desde bytes en memoria (sirve también para descriptores de Android).
pub fn decodifica_bytes(data: Vec<u8>, extension: &str) -> Result<Pcm, String> {
    decodifica_fuente(MediaSourceStream::new(Box::new(Cursor::new(data)), Default::default()), extension)
}

/// Igual que [`decodifica_bytes`], leyendo del archivo por partes (para el sonido de vídeos grandes).
pub fn decodifica_archivo(archivo: std::fs::File, extension: &str) -> Result<Pcm, String> {
    decodifica_fuente(MediaSourceStream::new(Box::new(archivo), Default::default()), extension)
}

fn decodifica_fuente(mss: MediaSourceStream<'static>, extension: &str) -> Result<Pcm, String> {

    let mut hint = Hint::new();
    if !extension.is_empty() {
        hint.with_extension(extension);
    }

    let mut format = symphonia::default::get_probe()
        .probe(&hint, mss, FormatOptions::default(), MetadataOptions::default())
        .map_err(|e| format!("formato no reconocido: {e}"))?;

    let track = format
        .default_track(TrackType::Audio)
        .ok_or("el archivo no tiene pista de audio")?;
    let track_id = track.id;
    let params = track
        .codec_params
        .as_ref()
        .and_then(|p| p.audio())
        .ok_or("la pista de audio no tiene parámetros de códec")?;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(|e| format!("códec no soportado: {e}"))?;

    let mut rate = 0u32;
    let mut channels = 0u8;
    let mut samples_f32: Vec<f32> = Vec::new();

    loop {
        let packet = match format.next_packet() {
            Ok(Some(p)) => p,
            Ok(None) => break,
            Err(SymError::ResetRequired) => break,
            Err(e) => return Err(format!("leer paquete: {e}")),
        };
        if packet.track_id != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(buf) => {
                let spec = buf.spec();
                rate = spec.rate();
                channels = u8::try_from(spec.channels().count()).map_err(|_| "demasiados canales")?;
                let n = buf.samples_interleaved();
                let start = samples_f32.len();
                samples_f32.resize(start + n, f32::MID);
                buf.copy_to_slice_interleaved(&mut samples_f32[start..]);
            }
            // Un paquete corrupto se salta; el resto del audio sigue.
            Err(SymError::DecodeError(_)) => continue,
            Err(e) => return Err(format!("decodificar: {e}")),
        }
    }

    if rate == 0 || channels == 0 {
        return Err("no se decodificó ningún audio".into());
    }
    let samples: Vec<i32> = samples_f32.iter().map(|&x| f32_to_i24(x)).collect();
    Ok(Pcm { sample_rate: rate, channels, bits: 24, samples })
}

/// Convierte un flotante en [-1, 1] a entero de 24 bits con redondeo y recorte.
fn f32_to_i24(x: f32) -> i32 {
    let scaled = (x.clamp(-1.0, 1.0) as f64 * 8_388_607.0).round();
    scaled as i32
}
