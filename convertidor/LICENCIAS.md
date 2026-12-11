# Licencias y dependencias de `convertidor`

`convertidor` importa formatos ajenos (WAV, FLAC, AAC, MP3, Vorbis) a `.mmpt2` y exporta pistas a MP3
para compartir. Los formatos ajenos solo viven aquí; el motor nunca guarda MP3 ni otro formato ajeno.

## Dependencias en tiempo de ejecución

| Pieza | Licencia | Cómo se usa | Dónde están los avisos |
|---|---|---|---|
| libmp3lame (LAME) 3.100 | LGPL-2.1 | Enlace dinámico con la biblioteca del sistema (`libmp3lame0`), sin modificarla | `THIRD_PARTY/libmp3lame0/` |
| mmpt-core | Propio del repositorio | Lectura del contenedor y decodificación GSBI | `../crates/mmpt-core` |
| Symphonia 0.6.1 (decodificadores AAC, MP3 y Vorbis; lectores MP4, Ogg) | MPL-2.0 | Crate de Rust sin modificar; funciones `aac`, `mp3`, `vorbis`, `ogg` e `isomp4` | `THIRD_PARTY/symphonia/` |
| Biblioteca estándar de Rust | MIT o Apache-2.0 | Lo incluye el compilador | Avisos del toolchain de Rust |

Notas de cumplimiento MPL-2.0 (Symphonia): no modificamos sus archivos. Si algún día se modifican, esos archivos
quedan bajo MPL-2.0 y su código fuente debe ofrecerse. El texto de la licencia está en `THIRD_PARTY/symphonia/`.

Notas de cumplimiento LGPL-2.1:

- No se modifica libmp3lame; el enlace es dinámico, así que quien distribuya un binario puede
  cambiar la biblioteca del sistema por otra versión compatible.
- El binario debe ir con el texto de la licencia (`THIRD_PARTY/libmp3lame0/LGPL-2.1.txt`) y con
  el aviso de copyright de LAME.
- El código de LAME no se copia en este crate: el enlace de FFI está escrito a mano en `src/lame.rs`,
  con solo las funciones que se usan.

## Dependencias solo de pruebas

| Pieza | Licencia | Uso |
|---|---|---|
| ffprobe (FFmpeg) | LGPL-2.1 con partes GPL | Comprueba en `tests/exporta.rs` que el MP3 es válido. No se distribuye ni se enlaza. |
| ffmpeg (FFmpeg) | LGPL-2.1 con partes GPL | Genera el M4A de prueba en `tests/aac.rs`. No se distribuye ni se enlaza. |

## Qué no hay aquí

- El motor no tiene ningún códec ajeno ni lector ajeno: todo eso vive aquí.
- Opus: no hay decodificador en Symphonia ni un crate con licencia aceptada. Pendiente (`FUTURO.md` §8.5, fase 4).
- Exportación a MP4 para compartir: pendiente (ver `FUTURO.md` §8.6).
