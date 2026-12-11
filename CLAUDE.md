# Motor de audio: reglas para agentes

Estado, decisiones y plan: **`FUTURO.md`** (léelo antes de tocar nada).

## Qué hay en el repositorio

`crates/mmpt-core`, núcleo propio sin dependencias:

- `container.rs`: contenedor MMPT v1 (pistas de audio y vídeo, índice al final). Especificación en `FUTURO.md` §7.
- `gosbi/`: códec de audio sin pérdida propio.
- `dsp/mdct.rs`: MDCT propia, base del códec con pérdida.
- `v2.rs` y `escritor.rs`: contenedor MMPT v2 (`.mmpt2` y `.mmpt5`), en memoria o por partes.
- `video/`: códec de vídeo propio GSBV (cuadros I/P) y su pista `VIDF`. Ver `FUTURO.md` §2.2.

Formatos ajenos (WAV, FLAC, MP3, AAC, MP4, MKV, Opus, Vorbis...) **no** viven en `mmpt-core`. Están en
`convertidor/`, que es el único que los lee, escribe o combina. El motor y la app solo usan `.mmpt2` y
`.mmpt5`. Ver `FUTURO.md` §8.2 y `reglas.md` de Arka.

El código anterior (prototipos de códec, app Android previa, scripts de APK) está en la rama
`archivo-antes-limpieza`. No se reintroduce sin revisarlo primero.

## Reglas

1. **Sin dependencias en `mmpt-core`.** Una dependencia nueva exige justificarla en `FUTURO.md` y
   decidir su licencia antes de añadirla.
2. **Código de terceros: copiar solo lo que la licencia permita.** Se copia o porta código de otro proyecto solo si su licencia es permisiva (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense). Se conserva su aviso de copyright y la licencia en `THIRD_PARTY/`, y se anota el origen en `FUTURO.md` §8.4. Código GPL, LGPL, MPL o sin licencia clara no se copia ni se traduce. De esos proyectos solo se toma la idea o la arquitectura, y el código se escribe desde cero. Lo que se porta se revisa y se mejora antes de entrar.
3. **No se construye sobre bloques que fallan o no están medidos.** Un bloque nuevo se apoya solo en
   código con pruebas que pasan. Si una prueba falla, se corrige antes de seguir.
4. **Todo lector de datos externos** lleva: prueba contra referencia exacta cuando exista, prueba de
   datos truncados y prueba de bytes alterados sin `panic`. En las rutas que procesan datos de fuera
   se usa aritmética envolvente o comprobada.
5. **Herramientas externas** (ffmpeg, ffprobe) solo como oráculo de pruebas. Nunca en tiempo de
   ejecución ni en la app.
6. **Lo que no se usa se borra.** Lo borrado queda en git y en la rama de archivo.
7. **Sin reescribir historia** de ramas compartidas.

## Comandos

```
cargo test -p mmpt-core          # debe pasar todo; no desactivar pruebas
```

Fixtures FLAC y WAV en `convertidor/tests/fixtures/` (se generaron con ffmpeg y se comprueban con
`ffprobe`). Las pruebas de importación viven en `convertidor/`: `cargo test -p convertidor` (el crate no
está en el workspace; ejecutar desde `convertidor/`).

## Relación con Stone

Desde Stone 1.8.18, Stone depende de `mmpt-core` y `convertidor` de este repositorio por commit fijo (ver
`android-native/motor/Cargo.toml` en Stone). Ya no usa `motor-audio` (`e48a50a`) ni `.mpt4`.

- No borrar ni reescribir el commit que Stone fija; para subirlo, Stone cambia su `rev` y pasa sus pruebas.
- Un cambio de formato en `.mmpt2`/`.mmpt5` debe seguir leyendo los archivos que ya tiene la gente.

## Licencia

Pendiente de decisión del dueño. No se publica el crate hasta fijarla.
