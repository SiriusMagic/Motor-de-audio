//! Lectura y escritura de MMPT desde el convertidor.
//!
//! Lectura: acepta v1 y v2 (`mmpt_core::v2::open_any`).
//! Escritura: siempre `.mmpt2` (perfil música), con estos bloques:
//!
//! - `HEAD` (crítico): ficha en texto `titulo=...`, dentro de 4 KB.
//! - `TRAK` (crítico): `tipo=1 (audio)` · `códec=1 (GSBI)` · canales u8 · Hz u32 LE · bits u8.
//! - `AUDF` (crítico): flujo GSBI sin pérdida del PCM.
//! - `ORIG` (no crítico): de dónde vino la fuente, por ejemplo «AAC (M4A), con pérdida».

use mmpt_core::container::{self, KIND_AUDIO};
use mmpt_core::gosbi::{self, Pcm};
use mmpt_core::v2::{self, AnyContainer, Block, BLOCK_CRITICAL, PROFILE_MUSIC};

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
pub fn write_mmpt2(pcm: &Pcm, title: &str, origin: &str) -> Result<Vec<u8>, String> {
    let gsb = gosbi::encode(pcm).map_err(|e| format!("codificar GSBI: {e:?}"))?;

    let mut head = format!("titulo={title}").into_bytes();
    head.truncate(1000);
    let mut trak = Vec::with_capacity(9);
    trak.push(KIND_AUDIO);
    trak.push(container::CODEC_GSBI);
    trak.push(pcm.channels);
    trak.extend_from_slice(&pcm.sample_rate.to_le_bytes());
    trak.push(pcm.bits);
    let orig = origin.as_bytes().to_vec();

    let blocks = [
        Block { ty: *b"HEAD", flags: BLOCK_CRITICAL, version: 1, payload: &head },
        Block { ty: *b"TRAK", flags: BLOCK_CRITICAL, version: 1, payload: &trak },
        Block { ty: *b"AUDF", flags: BLOCK_CRITICAL, version: 1, payload: &gsb },
        Block { ty: *b"ORIG", flags: 0, version: 1, payload: &orig },
    ];
    v2::write(PROFILE_MUSIC, 0, &blocks).map_err(|e| e.to_string())
}
