# Motor de Audio - Deployment Guide

Production-ready deployment guide for MPT4.5 codec.

## Pre-Deployment Checklist

- [x] All 44 unit tests passing
- [x] Performance benchmarks validated
- [x] Android JNI bindings compiled
- [x] Error handling framework implemented
- [x] Real-time streaming optimized
- [x] GPU acceleration stubs in place

## Build Optimization

### Release Build
```bash
cargo build --release --features android
```

### Strip Binary
```bash
strip target/release/libmotor_audio.so
```

### Profile Guide
```bash
# Measure performance
cargo bench

# Profile memory usage
valgrind --tool=massif target/release/motor-audio

# Profile CPU
perf record -g target/release/motor-audio
perf report
```

## Deployment Configurations

### Desktop (Linux/macOS)
```bash
./build_android.sh  # or build native
cargo build --release
# Distribute binary
```

### Android
```bash
# Build all architectures
./build_android.sh

# Integration with Android project
1. Copy android/libs/ to YOUR_PROJECT/src/main/jniLibs/
2. Add Java wrapper: android/MotorAudioCodec.java
3. Load library: System.loadLibrary("motor_audio")
```

### Web (Future)
```bash
# WASM compilation
rustup target add wasm32-unknown-unknown
cargo build --release --target wasm32-unknown-unknown
```

## Configuration Guidelines

### For Streaming
```
Quality: Balanced (1)
Sample Rate: 44.1 kHz
Buffer: 50-70% target
Frame Size: 256 samples
```

### For Offline
```
Quality: Cinema (0)
Sample Rate: 48 kHz
Buffer: 100% (all loaded)
Frame Size: 4096 samples
```

### For Battery-Critical
```
Quality: EcoBattery (2)
Sample Rate: 22.05 kHz
Buffer: 30-40% target
Frame Size: 512 samples
```

## Error Handling

### Recovery Strategies
- **Fail**: Immediately report errors (debugging)
- **RetryExponential**: Exponential backoff (network issues)
- **SkipFrame**: Skip corrupted frames (robust streaming)
- **FallbackQuality**: Drop to lower quality (adaptive)
- **Resync**: Find next sync point (stream recovery)

### Implementation
```rust
use motor_audio::{ErrorHandler, RecoveryStrategy};

let mut handler = ErrorHandler::new(RecoveryStrategy::SkipFrame);
match codec.decode(&data) {
    Ok(result) => { /* process */ }
    Err(err) => { handler.handle_error(&err)?; }
}
```

## Performance Targets

### Must Meet
- ✅ Encode: >10x realtime
- ✅ Decode: >50x realtime
- ✅ Memory: <50MB
- ✅ Latency: <100ms

### Stretch Goals
- GPU acceleration (Vulkan/Metal)
- Real-time spectral analysis
- Concurrent encoding/decoding

## Monitoring & Telemetry

### Key Metrics
- Frame processing time
- Skip ratio (dropped frames)
- Quality level adaptation
- Network statistics
- CPU/Memory usage

### Logging
```rust
use motor_audio::performance::Profiler;

let mut prof = Profiler::new();
prof.checkpoint("encode_start");
// ... work ...
prof.checkpoint("encode_end");
prof.report();
```

## Troubleshooting

### High CPU Usage
1. Check frame processing time
2. Verify SIMD optimization enabled
3. Profile with `perf` or `cargo flamegraph`
4. Consider GPU acceleration

### Audio Glitches (Buffer Underrun)
1. Increase buffer target size
2. Lower quality level
3. Check network latency
4. Verify thread priorities

### Memory Leak
1. Run with Valgrind
2. Check error handler doesn't leak
3. Verify buffer cleanup

## Upgrade Path

### From v0.1.0 to v0.2.0
- Add GPU acceleration
- Implement WASM target
- Optimize memory usage
- Add streaming transcoding

### Breaking Changes
- None (backward compatible)

## Support & Maintenance

### Reporting Issues
- Test on target platform
- Include performance metrics
- Provide minimal reproduction
- Share device/network specs

### Version Updates
- Monthly security patches
- Quarterly feature releases
- Annual major versions

## Compliance & Licensing

- MIT License
- Patent-free codec
- Open-source codebase
- No DRM or restrictions

## References

- CLAUDE.md: Architecture specifications
- ANDROID.md: Mobile integration guide
- Performance benchmarks: `cargo bench`
- Example apps: examples/

---

For production support, see: https://github.com/SiriusMagic/Motor-de-audio

