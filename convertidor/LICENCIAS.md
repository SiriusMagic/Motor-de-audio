# Licencias y dependencias de `convertidor`

`convertidor` exporta pistas de un contenedor MMPT a MP3 para compartir. Solo se usa para eso;
el motor nunca guarda MP3.

## Dependencias en tiempo de ejecución

| Pieza | Licencia | Cómo se usa | Dónde están los avisos |
|---|---|---|---|
| libmp3lame (LAME) 3.100 | LGPL-2.1 | Enlace dinámico con la biblioteca del sistema (`libmp3lame0`), sin modificarla | `THIRD_PARTY/libmp3lame0/` |
| mmpt-core | Propio del repositorio | Lectura del contenedor y decodificación GSBI | `../crates/mmpt-core` |
| Biblioteca estándar de Rust | MIT o Apache-2.0 | Lo incluye el compilador | Avisos del toolchain de Rust |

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

## Qué no hay aquí

- No hay códec propio para MP3 ni para MP4: el motor no lo tiene, y este crate tampoco.
- Sin MP4 por ahora: el sistema actual solo exporta MP3. MP4 queda pendiente de decidir (ver `FUTURO.md` §8).
