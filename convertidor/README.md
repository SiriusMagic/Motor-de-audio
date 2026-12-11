# convertidor

Único lugar donde viven los formatos ajenos. El motor y la app solo leen y escriben `.mmpt2` y `.mmpt5`.

    cargo build --release
    ./target/release/convertidor aac entrada.m4a salida.mmpt2     # importa AAC (M4A/MP4)
    ./target/release/convertidor mp3 entrada.mmpt2 salida.mp3 [kbps]   # exporta a MP3 para compartir

Requiere `libmp3lame0` del sistema para exportar MP3 (`apt install libmp3lame0`).
La decodificación AAC no necesita bibliotecas del sistema: va dentro del binario (Symphonia, MPL-2.0).

Pruebas: `cargo test`. Usan `ffmpeg` y `ffprobe` solo como oráculo; sin ellos, esas comprobaciones se omiten.
Las licencias están en `LICENCIAS.md`.
