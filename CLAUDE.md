# Motor de Audio - Codec MPT4.5

## Visión
Motor de audio profesional en Rust para plataformas Android con codec propietario MPT4.5. Enfoque en streaming, latencia baja y máxima calidad sin garbage collector.

## Especificación MPT4.5

### Tres Categorías de Archivo

1. **Cine** (`MPT4.5-HD`)
   - Máxima calidad de audio
   - Metadata completa: letras, portada, género, artista, duración
   - Bitrate: 320kbps+ (variable)
   - Use case: descarga offline, archivos de referencia

2. **Balanceado** (`MPT4.5-STD`)
   - Calidad media
   - Metadata mínima: título, artista
   - Bitrate: 128-192kbps
   - Use case: streaming normal, conexión regular

3. **Ahorro** (`MPT4.5-ECO`)
   - Solo audio (sin metadata)
   - Mínima calidad
   - Bitrate: 32-64kbps
   - Use case: batería baja, conexión lenta

## Estructura del Proyecto

```
motor-audio/
├── src/
│   ├── main.rs              # Entry point
│   ├── lib.rs               # Library root
│   ├── codec/
│   │   ├── mod.rs
│   │   ├── encoder.rs       # MPT4.5 encoder
│   │   ├── decoder.rs       # MPT4.5 decoder
│   │   ├── predictor.rs     # Predictive coding
│   │   ├── quantizer.rs     # Quantization
│   │   └── entropy.rs       # Entropy coding (Huffman-like)
│   ├── format/
│   │   ├── mod.rs
│   │   ├── header.rs        # File header structure
│   │   ├── metadata.rs      # ID3-like metadata
│   │   └── frame.rs         # Frame structure
│   ├── audio/
│   │   ├── mod.rs
│   │   ├── buffer.rs        # Ring buffers, lockfree
│   │   ├── resampler.rs     # Resampling engine
│   │   ├── dsp.rs           # DSP filters, FFT
│   │   └── android.rs       # Android AudioTrack integration
│   ├── streaming/
│   │   ├── mod.rs
│   │   ├── decoder_stream.rs # Streaming decoder
│   │   ├── buffering.rs      # Adaptive buffering
│   │   └── sync.rs           # Clock synchronization
│   ├── performance/
│   │   ├── mod.rs
│   │   ├── simd.rs           # SIMD optimizations
│   │   ├── threading.rs      # Thread pool, work stealing
│   │   └── gpu.rs            # GPU acceleration stubs
│   └── utils/
│       ├── mod.rs
│       ├── ring_buffer.rs    # Lockfree ring buffer
│       └── endian.rs         # Byte order handling
├── tests/
├── benches/
└── Cargo.toml
```

## Arquitectura de Streaming

### Componentes Core

1. **Decoder Stage** (Multithreaded)
   - Consume datos de red/almacenamiento
   - Decodifica frames MPT4.5 en paralelo (rayon)
   - Escribe a ring buffer compartido (lockfree)

2. **Audio Buffer** (Lockfree)
   - Ring buffer sin mutex para baja latencia
   - Tamaño adaptativo según bitrate y red
   - Prioridad: evitar buffering excesivo (latencia) vs underrun

3. **Playback Engine**
   - Sincronización de clock con AudioTrack
   - Resampling si es necesario
   - DSP preprocessing (normalization, EQ)

4. **GPU Acceleration** (Future)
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

## Bitrate Strategies

| Categoría | Codec | Bitrate | Sample Rate | Channels |
|-----------|-------|---------|-------------|----------|
| Cine      | MPT4.5-HD | 320kbps | 48kHz | Stereo |
| Balanceado| MPT4.5-STD| 192kbps | 44.1kHz | Stereo |
| Ahorro    | MPT4.5-ECO| 48kbps | 22.05kHz | Mono |

## Inspiración (sin copiar)

- FLAC: frame structure, lossless predictive coding
- AAC: perceptual coding psychoacoustics
- Opus: adaptive bitrate, frame optimization
- WebM/VP9: entropy coding patterns

## Development Phases

1. **Phase 1**: Format spec + header/metadata layer
2. **Phase 2**: Lossless encoder/decoder (Cine category)
3. **Phase 3**: Lossy encoder/decoder (Balanceado)
4. **Phase 4**: Ultra-low bitrate (Ahorro)
5. **Phase 5**: Android integration + JNI bindings
6. **Phase 6**: Performance optimization + profiling
7. **Phase 7**: GPU acceleration

## Build Targets

```bash
cargo build --release --features android
cargo build --release --features simd,gpu-acceleration
```

## Performance Baselines (Target)

- Encode: 10x realtime (320kbps @ 48kHz)
- Decode: 50x realtime (streaming playback)
- Memory: <50MB for buffering + decoders
- Latency: <100ms end-to-end (streaming)
- CPU: <10% single-threaded playback
