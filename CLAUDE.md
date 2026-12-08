# Motor de Audio - MMPT (Modular Multimedia Platform Technology)

## Visión
Motor de audio profesional en Rust para plataformas Android con codec propietario modular. Sistema **kit-based** donde metadata se incrustra incrementalmente dentro del archivo. Enfoque en streaming, latencia baja, máxima calidad sin garbage collector.

## Especificación de Formatos

### MMPT2 (Audio) - Kit Modular

**Concepto**: Archivo base (solo audio) + módulos incrustados opcionalmente
- **Base**: Solo stream de audio (peso mínimo)
- **+ Cover Module**: Portada embebida
- **+ Lyrics Module**: Letras sincronizadas
- **+ Metadata Module**: Artista, género, duración, copyright
- **+ Extended Metadata**: Tags adicionales, thumbnails

**Ventaja**: Búsqueda local ultra-rápida. 2000-3000 canciones = búsqueda en ms, no segundos.

### MMPT5 (Vídeo) - En desarrollo (Fase 2)
Estructura similar a MMPT2 pero con stream de vídeo + audio

---

## Modos de Compresión (aplican a MMPT2 y MMPT5)

| Modo | Codec | Bitrate | Sample Rate | Channels | Uso |
|------|-------|---------|-------------|----------|-----|
| **Hi-Fi** | MMPT2-HF | 320kbps+ | 48kHz | Stereo | Altavoces profesionales, referencia, cero compresión |
| **Balanceado** | MMPT2-BAL | 128-192kbps | 44.1kHz | Stereo | Streaming normal, balance calidad-peso |
| **Ahorro Batería** | MMPT2-ECO | 48-64kbps | 22.05kHz | Mono | Máxima compresión, buena calidad, mínimo consumo |

---

## MMPT2 - Estructura Binaria Completa

### Formato de Archivo MMPT2

```
MMPT2 FILE LAYOUT (Binary)
==========================

[MMPT2 HEADER - 64 bytes]
  - Magic: "MMPT" (4 bytes) = 0x4D 0x4D 0x50 0x54
  - Version: u8 (1 byte) = 0x02 (MMPT2)
  - Compression Mode: u8 (1 byte) = 0x00(Hi-Fi) | 0x01(Balanceado) | 0x02(ECO)
  - Sample Rate: u32 LE (4 bytes) = 48000, 44100, 22050
  - Channels: u8 (1 byte) = 1(mono), 2(stereo)
  - Bit Depth: u8 (1 byte) = 16, 24, 32
  - Duration in ms: u32 LE (4 bytes)
  - Module Flags: u16 LE (2 bytes) bitfield:
    - Bit 0: Has Cover (1=sí, 0=no)
    - Bit 1: Has Lyrics (1=sí, 0=no)
    - Bit 2: Has Metadata (1=sí, 0=no)
    - Bit 3: Has Extended Metadata (1=sí, 0=no)
    - Bits 4-15: Reserved
  - Audio Frame Count: u32 LE (4 bytes)
  - Offset to Audio Data: u64 LE (8 bytes)
  - Offset to Cover Module: u64 LE (8 bytes) [0 si no existe]
  - Offset to Lyrics Module: u64 LE (8 bytes) [0 si no existe]
  - Offset to Metadata Module: u64 LE (8 bytes) [0 si no existe]
  - Offset to Extended Metadata: u64 LE (8 bytes) [0 si no existe]
  - CRC32 of Header: u32 LE (4 bytes)

[AUDIO DATA SECTION - Variable]
  - Frame 1 (variable size)
    - Frame Header (1 byte): 0xFF 0xFE (sync + flags)
    - Frame Data (compressed audio)
    - Frame CRC: u16
  - Frame 2...N (mismo formato)
  - Audio End Marker: 0xFF 0xFF (End of audio frames)

[COVER MODULE - Opcional, si flag bit 0 = 1]
  - Module Header (8 bytes):
    - Type ID: u8 = 0x01 (Cover)
    - Format: u8 = 0x00(JPEG), 0x01(PNG), 0x02(WEBP)
    - Width: u16 LE
    - Height: u16 LE
    - Data Size: u32 LE
  - Image Binary Data (JPEG/PNG/WEBP)
  - Module CRC: u32 LE

[LYRICS MODULE - Opcional, si flag bit 1 = 1]
  - Module Header (8 bytes):
    - Type ID: u8 = 0x02 (Lyrics)
    - Encoding: u8 = 0x00(UTF-8), 0x01(UTF-16)
    - Sync Format: u8 = 0x00(LRC), 0x01(SRT)
    - Total Lines: u16 LE
    - Data Size: u32 LE
  - Lyrics Data (UTF-8 LRC format or SRT):
    [00:12.00] Line 1 of lyrics
    [00:15.50] Line 2 of lyrics
    ...
  - Module CRC: u32 LE

[METADATA MODULE - Opcional, si flag bit 2 = 1]
  - Module Header (8 bytes):
    - Type ID: u8 = 0x03 (Metadata)
    - Reserved: u8
    - Field Count: u16 LE
    - Data Size: u32 LE
  - Metadata Fields (key-value pairs):
    - For each field:
      - Key Length: u8
      - Key: UTF-8 string
      - Value Length: u16 LE
      - Value: UTF-8 string
  - Predefined keys:
    - "ARTIST" (artista)
    - "TITLE" (título)
    - "ALBUM" (álbum)
    - "GENRE" (género)
    - "YEAR" (año)
    - "COPYRIGHT" (copyright)
    - "COMPOSER" (compositor)
  - Module CRC: u32 LE

[EXTENDED METADATA - Opcional, si flag bit 3 = 1]
  - Module Header (8 bytes):
    - Type ID: u8 = 0x04 (Extended)
    - Thumbnail Count: u8
    - Custom Tags Count: u16 LE
    - Data Size: u32 LE
  - Thumbnails (si Thumbnail Count > 0):
    - For each thumbnail:
      - Width: u16 LE
      - Height: u16 LE
      - Data Size: u32 LE
      - Thumbnail Data (JPEG compressed)
  - Custom Tags (si Custom Tags Count > 0):
    - For each tag:
      - Tag ID: u8
      - Value Length: u16 LE
      - Value: bytes
  - Module CRC: u32 LE

[FILE END]
```

### Tamaños Típicos (sin compresión)

```
Base (solo audio Hi-Fi @ 48kHz 320kbps, 3 minutos):
  - Header: 64 bytes
  - Audio: ~1.44 MB (3 min × 320kbps ÷ 8)
  - Total: ~1.44 MB

+ Cover Module (1920x1080 JPEG):
  - Cover: ~200-400 KB
  - Total: ~1.64-1.84 MB

+ Lyrics Module (500 líneas UTF-8):
  - Lyrics: ~15-30 KB
  - Total: ~1.65-1.87 MB

+ Metadata Module (básico):
  - Metadata: ~1-2 KB
  - Total: ~1.65-1.88 MB

Archivo Completo Hi-Fi (audio + cover + lyrics + metadata):
  - Total: ~1.65-1.88 MB

Archivo Completo Balanceado (192kbps @ 44.1kHz):
  - Audio: ~432 KB (3 min)
  - + Cover + Lyrics + Metadata: ~200-450 KB
  - Total: ~632-900 KB

Archivo Completo ECO (64kbps @ 22kHz):
  - Audio: ~144 KB (3 min)
  - + Cover + Lyrics + Metadata: ~200-450 KB
  - Total: ~344-600 KB
```

---

## Estructura del Proyecto

```
motor-de-audio/
├── src/
│   ├── main.rs                      # Entry point
│   ├── lib.rs                       # Library root
│   ├── format/
│   │   ├── mod.rs
│   │   ├── mmpt2.rs                 # MMPT2 format spec
│   │   ├── header.rs                # Header reader/writer
│   │   ├── modules/
│   │   │   ├── mod.rs
│   │   │   ├── cover.rs             # Cover module (image)
│   │   │   ├── lyrics.rs            # Lyrics module (LRC/SRT)
│   │   │   ├── metadata.rs          # Basic metadata (artist, title, etc)
│   │   │   └── extended.rs          # Extended metadata (custom tags)
│   │   └── frame.rs                 # Audio frame structure
│   ├── codec/
│   │   ├── mod.rs
│   │   ├── encoder.rs               # MMPT2 encoder (all modes)
│   │   ├── decoder.rs               # MMPT2 decoder (all modes)
│   │   ├── predictor.rs             # Predictive coding
│   │   ├── quantizer.rs             # Quantization (lossy modes)
│   │   ├── entropy.rs               # Entropy coding (Huffman-like)
│   │   └── modes/
│   │       ├── mod.rs
│   │       ├── hifi.rs              # Hi-Fi mode (lossless)
│   │       ├── balanced.rs          # Balanceado mode
│   │       └── eco.rs               # Ahorro Batería mode
│   ├── audio/
│   │   ├── mod.rs
│   │   ├── buffer.rs                # Ring buffers, lockfree
│   │   ├── resampler.rs             # Resampling engine
│   │   ├── dsp.rs                   # DSP filters, FFT
│   │   └── android.rs               # Android AudioTrack integration
│   ├── streaming/
│   │   ├── mod.rs
│   │   ├── decoder_stream.rs        # Streaming decoder
│   │   ├── module_extractor.rs      # Extract metadata on-the-fly
│   │   ├── buffering.rs             # Adaptive buffering
│   │   └── sync.rs                  # Clock synchronization
│   ├── search/
│   │   ├── mod.rs
│   │   └── local_search.rs          # Fast local search in embedded lyrics
│   ├── performance/
│   │   ├── mod.rs
│   │   ├── simd.rs                  # SIMD optimizations
│   │   ├── threading.rs             # Thread pool, work stealing
│   │   └── gpu.rs                   # GPU acceleration stubs
│   └── utils/
│       ├── mod.rs
│       ├── ring_buffer.rs           # Lockfree ring buffer
│       ├── crc.rs                   # CRC32 calculations
│       ├── endian.rs                # Byte order handling
│       └── errors.rs                # Error types
├── tests/
│   ├── format_tests.rs              # MMPT2 format tests
│   ├── codec_tests.rs               # Encoder/decoder tests
│   ├── module_tests.rs              # Module extraction tests
│   └── integration_tests.rs         # End-to-end tests
├── benches/
│   ├── encoding.rs                  # Encoding benchmarks
│   └── decoding.rs                  # Decoding benchmarks
└── Cargo.toml
```

## Arquitectura MMPT2 - Kit Modular

### Flujo de Creación de Archivo (Encoding)

```
Input Audio (WAV/PCM)
  ↓
[Codec Mode Selection: Hi-Fi / Balanceado / ECO]
  ↓
[Audio Compression]
  ├─ Hi-Fi: Lossless predictive coding
  ├─ Balanceado: Lossy perceptual coding
  └─ ECO: Ultra-low bitrate with quality preservation
  ↓
[Audio Frames Serialization]
  ↓
[MMPT2 Header Creation]
  ├─ Set module flags based on input
  ├─ Calculate offsets for all modules
  └─ Write header with CRC
  ↓
[Audio Data Written]
  ↓
IF Cover Image Provided:
  ├─ Compress/optimize image (JPEG/PNG/WEBP)
  ├─ Write Cover Module
  └─ Set Module Flag Bit 0
  ↓
IF Lyrics Provided:
  ├─ Parse LRC/SRT format
  ├─ Encode to UTF-8
  ├─ Write Lyrics Module
  └─ Set Module Flag Bit 1
  ↓
IF Metadata Provided:
  ├─ Validate artist, title, genre, etc
  ├─ Write Metadata Module
  └─ Set Module Flag Bit 2
  ↓
IF Extended Metadata/Thumbnails:
  ├─ Write Extended Module
  └─ Set Module Flag Bit 3
  ↓
[Final MMPT2 File]
```

### Flujo de Lectura (Decoding) + Búsqueda Local Ultra-Rápida

```
MMPT2 File
  ↓
[Read Header (64 bytes)]
  ├─ Validate magic & version
  ├─ Read module flags
  └─ Get offsets to all modules
  ↓
[Audio Stream Mode]
  ├─ Decode frames on-demand
  └─ No need to load metadata initially (FAST!)
  ↓
[Local Search Query: "search lyrics for 'love'"]
  ├─ Read Lyrics Module offset from header
  ├─ Seek to Lyrics Module directly (no sequential scan)
  ├─ Parse LRC lines in-memory
  ├─ Find matching lines in milliseconds
  └─ Return results with timestamps
  ↓
[Performance: 2000 songs searched = instant, not seconds]
```

### Componentes Core

1. **Modular File System**
   - Header define offsets a cada módulo
   - Cada módulo es independiente e opcional
   - Lectura selectiva: solo cargar lo necesario

2. **Streaming Decoder** (Multithreaded)
   - Consume datos de red/almacenamiento
   - Decodifica frames en paralelo (rayon)
   - Escribe a ring buffer compartido (lockfree)
   - No necesita cargar metadata para reproducción

3. **Audio Buffer** (Lockfree)
   - Ring buffer sin mutex para baja latencia
   - Tamaño adaptativo según bitrate y red
   - Prioridad: evitar buffering excesivo vs underrun

4. **Local Search Engine**
   - Acceso directo a módulo de Lyrics via offset
   - Búsqueda en-memoria en ms
   - Zero-copy pattern para grandes bibliotecas

5. **Playback Engine**
   - Sincronización de clock con AudioTrack
   - Resampling si es necesario
   - DSP preprocessing (normalization, EQ)
   - Soporte para todos los modos de compresión

6. **GPU Acceleration** (Fase 7)
   - Decodificación paralela de frames
   - Transformadas FFT para análisis
   - Vulkan/Metal bindings

## Optimizaciones

### Memoria
- Stack allocation para buffers pequeños
- Arena allocator para frames
- Zero-copy donde sea posible

### CPU
- SIMD para predictive coding y filtrado
- Vectorized entropy decoding
- Thread affinity para cache coherence

### Latencia
- Lockfree data structures
- Minimal memory allocations en playback path
- Pre-warming decoders antes de reproducción

## Comparativa: MP3 vs MMPT2

| Aspecto | MP3 | MMPT2 |
|--------|-----|-------|
| Letras | Externas (ID3 requiere búsqueda separada) | Embebidas (acceso O(1) via offset) |
| Búsqueda de Letras | 2000 canciones = segundos | 2000 canciones = milisegundos |
| Portada | Limitada/Externa | Embebida, múltiples tamaños |
| Metadatos | Mínimos (ID3v2 limitado) | Extendibles, custom tags |
| Compresión | Fija | Adaptable (Hi-Fi/Balanceado/ECO) |
| Modularidad | No | Sí (kit-based) |
| Tamaño archivo completo | ~4-5 MB | ~1.65-1.88 MB (Hi-Fi con metadata) |

## Estrategia de Compresión por Modo

### Hi-Fi (Lossless)
- Predictive coding (como FLAC)
- Golomb-Rice entropy encoding
- 0 pérdida de calidad
- Bitrate: 320+ kbps @ 48kHz
- Uso: Referencia, altavoces profesionales, archivado

### Balanceado (Lossy)
- Perceptual psychoacoustics (como AAC)
- Psychoacoustic modeling per-frame
- Pérdida imperceptible al oído humano
- Bitrate: 128-192 kbps @ 44.1kHz
- Uso: Streaming normal, reproducción casual

### Ahorro Batería (Ultra-Low Bitrate)
- Adaptive bitrate allocation
- Aggressive quantization with quality preservation
- Bitrate: 48-64 kbps @ 22kHz (mono)
- Uso: Conexión lenta, batería baja, datos móviles
- Garantía: Audio aceptable, no "robótico"

## Inspiración de Diseño (sin copiar)

- **FLAC**: frame structure, lossless predictive coding
- **AAC/MP4**: perceptual psychoacoustics, modular container
- **Opus**: adaptive bitrate, frame optimization
- **Matroska/MKV**: modular container design, element offsets
- **LRC Format**: synchronized lyrics standard

## Development Phases

### FASE 1: MMPT2 Completo ✨ **INICIANDO**
- ✅ Format spec + estructura binaria (HECHO)
- Implementar header reader/writer
- Implementar module reader/writer (cover, lyrics, metadata, extended)
- Lossless codec (Hi-Fi mode)
- Basic encoder/decoder
- File I/O + serialization
- Tests de formato

### FASE 2: Lossy Codecs
- Balanceado mode (perceptual coding)
- ECO mode (ultra-low bitrate)
- Compression optimizations

### FASE 3: Local Search Engine
- Fast lyrics search
- Metadata indexing
- Multi-file search

### FASE 4: Streaming Architecture
- Streaming decoder
- Module extraction on-the-fly
- Buffering strategies
- Clock synchronization

### FASE 5: MMPT5 (Vídeo)
- Video stream integration
- Video + audio sync
- Video codec selection

### FASE 6: Streaming Platform
- HTTP/DASH streaming
- Adaptive bitrate switching
- CDN optimization

### FASE 7: Android Integration
- JNI bindings
- AudioTrack integration
- MediaCodec usage

### FASE 8: Performance Optimization
- SIMD optimizations
- Profiling + benchmarking
- CPU/Memory tuning

### FASE 9: GPU Acceleration
- Parallel frame decoding
- FFT transformations
- Vulkan/Metal bindings

## Build Targets

```bash
# MMPT2 Audio - All Modes
cargo build --release

# With optimizations
cargo build --release --features simd

# Android target
cargo build --release --target aarch64-linux-android

# With GPU acceleration (future)
cargo build --release --features gpu-acceleration
```

## Performance Baselines (Target)

### Encoding
- Hi-Fi mode: 8x realtime (320kbps @ 48kHz)
- Balanceado: 15x realtime (192kbps @ 44.1kHz)
- ECO: 20x realtime (64kbps @ 22kHz)

### Decoding
- Hi-Fi playback: 50x realtime
- Streaming (all modes): <100ms latency
- Module extraction (lyrics): <5ms for 500 lines

### Memory
- Hi-Fi decoder: <20MB
- Streaming buffer: <10MB (adaptive)
- Lyrics index (2000 songs): <5MB

### Local Search (2000-3000 songs)
- Lyrics search: <100ms (vs seconds with external files)
- Metadata search: <50ms
- Full-text search: <500ms

### File Sizes (3-minute track)
- Hi-Fi + all metadata: ~1.65-1.88 MB
- Balanceado + all metadata: ~632-900 KB
- ECO + all metadata: ~344-600 KB

## Métricas de Éxito

✅ Kit modular (reducir tiempo búsqueda de O(n×m) a O(1))
✅ Lossless en Hi-Fi mode (cero compromiso en calidad)
✅ Streaming ultra-bajo latency (<100ms)
✅ Tamaños competitivos vs MP3/AAC
✅ CPU bajo en playback (<10% single-core)

## Notas Importantes

- **Modularidad**: Usuario puede crear archivo con solo audio, o agregar módulos gradualmente
- **Búsqueda local ultra-rápida**: El offset en header elimina búsqueda secuencial
- **Sin garbage collector**: Rust + lockfree structures = predictable latency
- **Preparado para streaming**: Arquitectura lista para HTTP/DASH en Fase 6
