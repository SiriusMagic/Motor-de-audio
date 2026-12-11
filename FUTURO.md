# Futuro del motor: plan y estado

Este documento dice hacia dónde va el motor, qué ya existe y qué falta. Se
actualiza con cada hito.

Leyenda: ✅ hecho y probado · 🟡 en curso · ⬜ pendiente · ❓ requiere decisión tuya

---

## 1. Objetivo

1. **Código 100% propio.** Ninguna dependencia de terceros en el núcleo del
   motor: ni bibliotecas de códecs, ni demuxers, ni transformadas copiadas.
   Lo que se toma de fuera es **solo lectura de especificaciones públicas**
   (tipo «sala limpia»), nunca código.
2. **Cero dependencias con licencia en el núcleo.** Hoy el motor arrastra
   104 crates (todos permisivos, ninguno copyleft), y se recortarán hasta que
   el núcleo no dependa de ninguno.
3. **Lenguaje rápido y sin recolector de basura.** Rust en todo el núcleo.
   Ninguna capa en Java, Kotlin ni otro lenguaje con GC dentro del camino de
   audio o vídeo.
4. **Seguro por construcción.** Sin `unsafe` salvo en la capa FFI, con
   pruebas de robustez (y fuzzing) en todo lo que lee datos de fuera.
5. **Patentes.** Ningún formato con pool de regalías como base. Esto no es lo
   mismo que «sin riesgo legal»: ver §5.

Principio de ejecución: **primero las bases** (audio sin pérdida, transformada,
lectura de formatos), después lo que depende de ellas (lossy, vídeo,
contenedor). Cada pieza nueva entra con pruebas que comparan contra una
referencia exacta cuando existe.

---

## 2. Estado actual

> Tras la limpieza de 2026-12-10 el repositorio contiene solo `crates/mmpt-core`. El código anterior
> (prototipos de códec, app Android previa, scripts de APK) está en la rama `archivo-antes-limpieza`.
> Las filas tachadas describen lo retirado.

### 2.1 Núcleo de audio

| Pieza | Estado | Dónde | Notas |
|---|---|---|---|
| Códec sin pérdida **GSBI** (LPC + Rice particionado + estéreo adaptable) | ✅ | `crates/mmpt-core/src/gosbi/` | 12 pruebas. Medido: 28 % menor que el MPT4 actual en música real; a la par con FLAC nivel 8. |
| **MDCT propia** en Rust (DCT-IV por FFT, ventana KBD, TDAC exacto) | ✅ | `crates/mmpt-core/src/dsp/mdct.rs` | Reemplaza la versión O(N²). 7 pruebas: reconstrucción exacta y Parseval. |
| **Lector FLAC propio** (decodificación desde la especificación) | ✅ | `crates/mmpt-core/src/flac.rs` | Exacto frente a ffmpeg en 16 y 24 bits, mono y estéreo. CRC-8/16. Sin `panic` con datos malformados. |
| ~~Hi-Fi de MMPT2 enrutado a GSBI~~ | 🗑️ | Retirado con el código antiguo; el contenedor MMPT v1 lo sustituye. |
| Prueba de robustez (bytes alterados, sin pánico) |
| Robustez de GSBI (corrección de desbordamiento con datos corruptos) | ✅ | `crates/mmpt-core/src/gosbi/subframe.rs` | La prueba de bytes alterados del contenedor encontró un `panic` (suma sin envolver). Corregido con aritmética envolvente; con datos válidos no cambia nada. |
| Lector **WAV** propio | ⬜ | — | Sencillo; primer candidato tras esta fase. |
| ~~Modo con pérdida **Balanceado**~~ | 🗑️ | Retirado en la limpieza: prototipo sin medir. Recuperable en la rama `archivo-antes-limpieza`. |
| ~~Modo **ECO**~~ | 🗑️ | Retirado en la limpieza (prototipo con 0.0 dB en estéreo). Se rehará sobre `dsp/`. |
| Modos Hi-Fi / Balanceado / ECO como opciones de usuario | ❓ | — | Propuesta: dos opciones visibles (sin pérdida y compacta). |

### 2.2 Vídeo (MMPT5)

| Pieza | Estado | Notas |
|---|---|---|
| DCT 8x8 ortonormal | 🟡 | `crates/mmpt-core/src/video/dct.rs`. Portada del prototipo; ida y vuelta medida (error ≤ 2). Corregida la escala, que estaba mal (×0,0625). |
| Huffman con tabla y flujo de bits | 🟡 | `crates/mmpt-core/src/video/huffman.rs`. Ida y vuelta medida. Corregido un choque de códigos de distinta longitud y un desbordamiento al decodificar 32 bits. Las tablas de `get_*_table_luma` son de demostración, no definitivas. |
| Codificador/decodificador MMPT5 completo | ⬜ | El prototipo archivado no se porta: su decodificador «simplificado» y su `simd_dct` no son SIMD real (escalar con comentario de ejemplo). Se escribe de nuevo, medido de ida y vuelta. |
| Ciclo I/P/B | ⬜ | Sin medir. El prototipo (`archivo-antes-limpieza`) no tiene prueba de ida y vuelta de vídeo completo. |
| Vídeo: propio (MMPT5) o AV1 | ❓ | AV1 tiene un pool de patentes (VDP). Propio evita el pool pero exige patentes propias o tiempo de validación. |

### 2.3 Contenedor (MMPT2)

| Pieza | Estado | Notas |
|---|---|---|
| ~~Formato MMPT2 actual~~ | 🗑️ | Superado por el contenedor MMPT v1 (§7). |
| Perfil sobre Matroska o ISOBMFF | ❓ | Reproducible por herramientas externas; más trabajo de demux. |
| **Contenedor MMPT v1** (un solo formato para audio y vídeo, con pistas) | ✅ | `crates/mmpt-core/src/container.rs` | Escritor y lector en memoria, pistas audio/vídeo, códec GSBI decodificable, índice al final, validación de todos los desplazamientos. 8 pruebas, incluida robustez. Especificación en §7. |

### 2.4 Calidad y seguridad

| Pieza | Estado | Notas |
|---|---|---|
| Suite de pruebas de `mmpt-core` (38) | ✅ | Pasa completa, sin dependencias. |
| Fuzzing con `cargo-fuzz` (FLAC, GSBI, WAV, contenedor) | ✅ | `crates/mmpt-core/fuzz/`. Encontró: GSBI reservaba la memoria declarada en la cabecera (hasta 8 GB con 2^31 muestras). Corregido: la memoria crece con los bloques decodificados; prueba de regresión. |
| Sin `unsafe` fuera de la capa FFI | ⬜ | Auditar cuando se limpie el código existente. |
| Eliminar código muerto y duplicados | ✅ | Hecho en la limpieza: el motor antiguo sale del árbol y queda en la rama `archivo-antes-limpieza`. |

### 2.5 Licencias y dependencias

| Pieza | Estado | Notas |
|---|---|---|
| Inventario de licencias (104 crates) | ✅ | Todos permisivos (MIT, Apache-2.0, BSD, Unlicense, Zlib). Ninguno copyleft. |
| Recortar dependencias del núcleo | ✅ | `mmpt-core` no tiene ninguna. Las 104 dependencias del motor antiguo salieron con él. |
| Archivo `LICENSE` del repo | ❓ | El `Cargo.toml` declara MIT, pero no hay archivo. Tu decisión: Apache-2.0 u otra. |
| Revisión de patentes antes de vender | ⬜ | Necesaria; ver §5. |

---

## 3. Hoja de ruta

**Fase A: bases (en curso)**
1. ✅ GSBI sin pérdida.
2. ✅ MDCT propia.
3. ✅ Lector FLAC propio.
4. ✅ Lector WAV propio (PCM 8/16/24/32 bits; referencia contra ffmpeg, truncado y bytes alterados).
5. ✅ Fuzzing de FLAC, GSBI, WAV y contenedor MMPT (`crates/mmpt-core/fuzz`, `cargo-fuzz` con nightly). 120 s por objetivo, sin fallos tras corregir GSBI (ver abajo).
6. ✅ Recorte de dependencias del núcleo: `mmpt-core` tiene cero (antes 104).

**Fase B: audio con pérdida**
7. 🟡 Balanceado sobre la MDCT propia, con cuantización perceptual y medición
   de calidad (SNR y escucha A/B).
8. ⬜ ECO rehecho (mono correcto, estéreo sin pérdida de canal).
9. ❓ Decidir la presentación de modos al usuario.

**Fase C: vídeo y contenedor**
10. 🟡 DCT y Huffman de vídeo portadas y medidas (hecho). ⬜ Ciclo I/P/B medido.
11. ❓ Decidir vídeo propio frente a AV1.
12. ❓ Decidir contenedor propio frente a Matroska/ISOBMFF.

**Fase D: integración en Stone y familia**
13. ⬜ Migrar Stone desde MPT4 al motor nuevo.
14. ⬜ Retirar MPT4 por completo cuando el motor nuevo pase las pruebas.
15. ❓ Carpeta compartida: `Descargas/Gosbi` o `Descargas/model/gosbi/stone`.
16. ⬜ Grabadora escribe en la carpeta compartida.

---

## 4. Reglas del proyecto

- **Código de terceros: copiar solo lo que la licencia permita.** Se copia o porta código de otro
  proyecto solo con licencia permisiva (MIT, Apache-2.0, BSD, ISC, Zlib, Unlicense), conservando su aviso
  de copyright en `THIRD_PARTY/` y anotando el origen en §8.4. Código GPL, LGPL, MPL o sin licencia clara
  no se copia ni se traduce: de ahí solo se toma la idea, y el código se escribe desde cero. Lo que se
  porta se revisa y se mejora.
- **Sin dependencias nuevas en el núcleo** sin justificarlas en este documento.
- **Cada decodificador de datos externos** debe tener: pruebas contra una
  referencia exacta cuando exista, prueba de datos truncados y prueba de bytes
  alterados sin pánico.
- **Herramientas externas solo como oráculo de pruebas** (por ejemplo, ffmpeg
  para generar fixtures), nunca en tiempo de ejecución ni en la app.
- **Sin reescribir historial** en ramas compartidas.

---

## 5. Lo que el código no resuelve

- **Patentes ≠ licencias.** Un códec propio puede infringir una patente de
  terceros aunque no use su código. Los formatos abiertos (FLAC, Opus,
  AV1) tienen pools de patentes asociados. Reducir ese riesgo es
  decisión legal, no técnica.
- **Antes de vender o distribuir** el motor fuera de la familia, hace falta una
  revisión de patentes con un abogado especializado.
- Esto no es asesoría legal; es un recordatorio para que la decisión sea
  informada.

---

## 6. Referencias de diseño (leídas, no copiadas)

- FLAC: especificación pública del formato (lectura y escritura).
- Vorbis, MP4: especificaciones públicas, solo para entender estructura.
- Symphonia (MPL-2.0): leída para arquitectura. No se copió código.
  Ningún archivo del motor viene de él.

---

## 7. Contenedor MMPT v1 (un solo formato)

**Por qué:** hoy hay formatos sueltos (MP4 para leer, MPT4 para escribir, MMPT2 y MMPT5 sin
terminar). Un solo contenedor propio significa un solo lector, un solo juego de pruebas de
robustez y un solo fuzzing, para Stone, Stone Video, Grabadora y Archivos.

**Lo que NO cambia:** los vídeos del teléfono y de otras apps siguen siendo MP4. Ese lector se
conserva. Lo que se unifica es la interfaz: un solo pipeline de decodificación que recibe paquetes
de pistas, venga el archivo de MP4 o de MMPT.

### 7.1 Disposición del archivo

```
[cabecera  16 bytes]
[datos de la pista 0][datos de la pista 1]...      (cada pista, en orden)
[índice    24 bytes por pista]                      (al final)
```

Cabecera (16 bytes, little-endian):

| Campo | Tamaño | Valor |
|---|---|---|
| Firma | 4 | `MMPT` |
| Versión | 1 | `1` |
| Reservado | 1 | `0` |
| Número de pistas | 2 | u16 |
| Desplazamiento del índice | 8 | u64, absoluto |

Entrada del índice (24 bytes por pista):

| Campo | Tamaño | Notas |
|---|---|---|
| Tipo | 1 | 1 = audio, 2 = vídeo |
| Códec | 1 | ver 7.2 |
| Canales | 1 | solo audio |
| Bits | 1 | solo audio |
| Frecuencia | 4 | Hz, solo audio |
| Desplazamiento de datos | 8 | u64, absoluto, dentro de la zona de datos |
| Longitud de datos | 8 | bytes |

### 7.2 Códecs

| Id | Códec | Estado |
|---|---|---|
| 1 | GSBI (audio sin pérdida) | ✅ decodifica |
| 2 | MDCT propia (audio con pérdida) | ⬜ reservado |
| 3 | MMPT5 (vídeo propio) | ⬜ reservado; piezas DCT y Huffman medidas, códec completo sin escribir |
| 4 a 127 | futuros códecs propios | reservado |
| 128 a 255 | sin asignar | un lector antiguo los lista y no los decodifica |

Un identificador desconocido **no** impide abrir el archivo: se lista y se devuelve
`UnsupportedCodec`. Así un lector viejo sigue funcionando con archivos nuevos.

### 7.3 Reglas de seguridad

- Todo desplazamiento y longitud se comprueba contra el tamaño del archivo antes de usarse, con
  aritmética comprobada (sin desbordamientos).
- Los datos de cada pista deben caer entre la cabecera y el índice.
- Un archivo corrupto devuelve `ContainerError`. Nunca `panic`.
- El fuzzing (pendiente) se hace sobre `Container::open` y `decode_audio`.

### 7.4 Compatibilidad

- Archivos `.mpt4` existentes: se leen con el códec antiguo hasta que se conviertan. Después se
  retira `motor-audio`.
- MMPT2 (cabecera de 64 bytes del apartado «Formato de archivo MMPT2») queda **superado** por este
  contenedor para archivos nuevos. Su código salió del repositorio en la limpieza de 2026-12-10 y
  queda en la rama `archivo-antes-limpieza`.

### 7.5 Orden de trabajo

1. ✅ Contenedor v1 con GSBI (`crates/mmpt-core/src/container.rs`).
2. ⬜ Stone escribe MMPT v1 en vez de MPT4 (solo Hi-Fi, con GSBI).
3. ⬜ Interfaz común de pistas (MP4 y MMPT detrás de la misma API).
4. ⬜ Balanceado (MDCT) como códec 2.
5. ⬜ MMPT5 como códec 3, solo cuando se mida de ida y vuelta.

---

## 8. Plan GOSBIN: MMPT2 (música) y MMPT5 (vídeo)

Origen: documento «GOSBIN Motor: MMPT2 y MMPT5, todo hacia tu motor» (dic 2026).
Este §8 recoge el plan y lo ajusta a las reglas de §4 y de `CLAUDE.md`, que siguen vigentes.

### 8.1 Decisiones

- **Formatos propios:** `.mmpt2` para música y `.mmpt5` para vídeo, en un solo contenedor MMPT v2
  (evolución de v1 de §7). Los archivos v1 siguen abriéndose.
- **Guardar una vez, sin pérdida:** cada pista conserva la frecuencia y profundidad de su fuente. Nunca
  se recomprime al cambiar de modo.
- **Modos = perfiles de salida:** Ahorro, Balanceado, Cine, Dormilón y Deportes actúan al reproducir
  (remuestreo, efectos, volumen), no sobre el archivo.
- **Importación:** cada formato ajeno tiene su lector propio en Rust, escrito desde su especificación
  pública. Los lectores solo leen; el motor escribe un formato ajeno únicamente al compartir (copia
  temporal a FLAC; vídeo a MP4 para entregar).
- **Índice de biblioteca** (`.gosbin/biblioteca.idx`, FST + listas + bitsets): fase 3, medido contra FTS5.
- **Fuentes con pérdida** (MP3, AAC, Opus, Vorbis): se importan tal cual suenan; `ORIG` deja anotada la
  fuente. La pérdida original no se recupera.

### 8.2 Reglas que se mantienen

- Cada lector se escribe desde la especificación pública. Si se lee código de otro proyecto para entender
  su arquitectura, **su fuente se anota en este documento** (regla 2 de `CLAUDE.md`). No se traduce código
  de terceros ni se oculta de dónde viene.
- Sin dependencias en `mmpt-core`. Cada dependencia nueva se justifica aquí con su licencia antes de entrar.
- Cada lector de datos externos: prueba contra referencia exacta, prueba de datos truncados, prueba de
  bytes alterados sin `panic`, y fuzzing.
- ffmpeg/ffprobe solo como oráculo de pruebas (regla 5).
- **Formatos ajenos solo en `convertidor/`.** El motor, la app y `mmpt-core` nunca leen, escriben ni combinan AAC, FLAC, MP3, MP4, MKV, Opus, Vorbis ni ningún otro formato o contenedor ajeno. Solo `.mmpt2` y `.mmpt5`. El convertidor lee esos formatos y los traduce a `.mmpt2` o `.mmpt5` según haga falta. Lo mismo aplica a contenedores, formatos y diseños: de ellos se toman ideas, escritas de nuevo.

### 8.3 Patentes y licencias

Ver §5. El documento de origen indica que AAC, H.264, HEVC, Opus y AV1 tienen pools de patentes
conocidos, y que escribir el códec en Rust no evita esas patentes. Por eso:

- Importar esos formatos con pérdida (fases 4 y 5) queda sujeto a la revisión de patentes de §2.5 y §5.
- ❓ Usar el decodificador del propio teléfono (`AMediaCodec`, API C del NDK) para AAC, H.264 y HEVC: decisión
  tuya, porque cambia la dependencia de plataforma.
- ❓ El documento de origen dice que FLAC no tiene pool de patentes conocido; §5 aún lo lista como si lo
  tuviera. Corregir §5 cuando lo decidas.

### 8.4 Inventario de dependencias (Fase 0)

| Pieza | Licencia | Uso | Estado |
|---|---|---|---|
| `mmpt-core` | — | Núcleo | Sin dependencias |
| ffmpeg / ffprobe | LGPL con partes GPL | Oráculo de pruebas, no se enlaza ni se ejecuta en la app | Permitido solo en pruebas |
| libmp3lame (LAME) 3.100 | LGPL-2.1 | Solo en `convertidor/` (exportar a MP3 para compartir). Enlace dinámico al sistema, sin modificar | Hecho |
| Especificaciones: RFC 9639 (FLAC), RFC 9043 (FFV1), RFC 9559 (Matroska), ISO 11172-3 (MP3) | Públicas | Referencia para lectores y escritores | Lectura |

### 8.5 Fases (ajustadas a la regla de formatos ajenos)

Regla: el motor y la app solo leen y escriben `.mmpt2` y `.mmpt5`. Todo formato ajeno (WAV, FLAC, MP3,
AAC, MP4, MKV, Opus, Vorbis...) vive en `convertidor/`. Lo que hoy está en `mmpt-core` y lee formatos
ajenos (`wav.rs`, `flac.rs`) se mueve a `convertidor/` en la fase 2.

1. ✅ Fase 0: plan fijado (este §8).
2. ✅ Fase 1: contenedor v2 (`crates/mmpt-core/src/v2.rs`). Listo cuando pasan ida y vuelta, truncado,
   bytes alterados y fuzzing. El fuzzing es con entradas deterministas; cargo-fuzz queda para más adelante.
3. ✅ Fase 2: módulos del motor en `crates/mmpt-core/src/meta/` (HEAD, TRAK, TAGS, PICT, THMB, LYRC, LOUD, SEEK, HASH, ORIG; MD5 propio, sonoridad BS.1770 con oráculo ebur128 en `convertidor/tests/importa.rs`). Importadores WAV y FLAC movidos a `convertidor/` (ya no están en el motor). Los lectores de WAV y FLAC reproducen el PCM de referencia bit a bit. Límites: el pico de LOUD es de muestra, no pico real (4×); no hay ganancia de álbum; THMB existe como módulo pero ningún importador le escribe miniaturas todavía (PICT sí: ver «Etiquetas de la fuente» abajo); CHAP no entra en esta fase.
   - **Etiquetas de la fuente (convertidor, `src/etiquetas.rs`)**: el convertidor copia al `.mmpt2` título, artista,
     álbum, año (HEAD), etiquetas normalizadas (TAGS: `TITLE`, `ARTIST`, `ALBUM`, `ALBUMARTIST`, `GENRE`, `DATE`,
     `TRACKNUMBER`, `DISCNUMBER`, `COMPOSER`, `COMMENT`, más `FUENTE_LEIDA=1`), la portada (PICT, rol portada, hasta
     8 MB) y la letra (LYRC) de MP3 (ID3v2), AAC/M4A (`ilst`), Vorbis y FLAC (comentarios y bloque `PICTURE`).
     Bits de módulo de HEAD: TAGS 0, LOUD 1, HASH 2, SEEK 3, ORIG 4, **PICT 5, LYRC 6**. Letra sin tiempos: todas las
     líneas a 0 ms; con marcas LRC, cada línea con su instante. `completa_ficha` reescribe HEAD/TAGS/PICT/LYRC de un
     `.mmpt2` ya convertido sin tocar el audio (para los convertidos antes de esto). Symphonia gana la función `id3v2`
     (misma familia MPL-2.0, sin modificar). Pruebas: `convertidor/tests/etiquetas.rs` (ffmpeg como oráculo).
4. ◐ Fase 3: índice de biblioteca en `crates/mmpt-core/src/indice/`, medido contra FTS5 (`bench/indice/`, resultados en `bench/indice/RESULTADOS.md`). Formato GIDX v2: directorio de 167 bytes al inicio; cada sección verificada con CRC la primera vez que se usa; POST y SONG por bloques de 16 KB. Apertura desde disco: 0,0010 ms frente a 0,0308 ms de FTS5 (**cumple** ≤ 0,10 ms). Primera consulta exacta: 0,072 ms frente a 0,265 ms (**cumple**). Primera consulta con erratas: 0,47 ms (ids en orden de título; sin ORDT). Búsqueda en caliente: gana en consultas de muchos resultados, pierde en las de pocos. SONG también por bloques: abrir y leer la primera canción cuesta 0,026 ms. Los ids van en orden de título (sin sección de título).
5. ◐ Fase 4: perfiles de reproducción en `crates/mmpt-core/src/perfil.rs` (Ahorro, Balanceado, Cine, Dormilón, Deportes; funciones puras con pruebas, valores en la tabla de ese módulo y **pendientes de confirmar por el dueño**). Hecho: lectores MP3 y Vorbis (Ogg) en `convertidor/` vía Symphonia (MPL-2.0, sin modificar), comparados con ffmpeg (energía dentro del 2 %, cruces por cero dentro de ±4), y pruebas de truncado y bytes alterados sin pánico. No hecho: **Opus** (no hay decodificador con licencia aceptada; decidir: crate permisivo o implementación propia desde la especificación). No hecho: remuestreo para Ahorro (hoy Ahorro solo baja a mono), y la medida de batería, que no se puede tomar en este contenedor. Las pistas no se reproducen aquí: el plan se aplica en la app.
6. ⬜ Fase 5: vídeo `.mmpt5` en el motor (ciclo I/P/B medido, modo sin pérdida para grabaciones propias).
   Lectores de MP4 y MKV en `convertidor/`. Listo cuando la ida y vuelta de vídeo completo está medida.
7. ⬜ Fase 6: compartir y migrar. Exportación desde `convertidor/` (MP3 hecho; MP4 pendiente; FLAC si se
   pide). Stone, Stone Video, Grabadora y Archivos pasan al motor nuevo y se retira MPT4. Esta fase toca
   otros repositorios.

### 8.6 Convertidor (solo para compartir)

- ✅ `convertidor/`: `.mmpt` → MP3 con LAME del sistema (CBR). Crate aparte, fuera del workspace; `mmpt-core` no cambia.
- ⬜ MP4 para compartir (pendiente de decisión de códec de audio; ver `convertidor/LICENCIAS.md`).
- Licencias y avisos: `convertidor/LICENCIAS.md` y `convertidor/THIRD_PARTY/`.
