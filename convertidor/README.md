# convertidor

Exporta una pista de audio de un contenedor MMPT a MP3, solo para compartir.

    cargo build --release
    ./target/release/convertidor entrada.mmpt salida.mp3 [kbps]

Requiere la biblioteca `libmp3lame` del sistema (`libmp3lame0` en Debian/Ubuntu;
`libmp3lame-dev` no hace falta, porque el enlace se pide por nombre de archivo).

Pruebas: `cargo test`. Las licencias están en `LICENCIAS.md`.
