# Motor de Audio - Android Integration

High-performance GOSBIN Motor (MMPT2/MMPT5) audio codec for Android applications.

## Quick Start

### 1. Build for Android

```bash
# Install Android targets
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

# Build native library
./build_android.sh
```

This generates `.so` files for all Android architectures in `android/libs/`.

### 2. Add to Android Project

**In your Android app's `build.gradle`:**

```gradle
android {
    sourceSets {
        main {
            jniLibs.srcDirs = ['path/to/motor-audio/android/libs']
        }
    }
}
```

**Copy the Java wrapper:**

```bash
cp android/MotorAudioCodec.java YOUR_PROJECT/src/main/java/com/siriusmagic/motoraudio/
```

### 3. Use in Your App

```java
import com.siriusmagic.motoraudio.MotorAudioCodec;

public class AudioActivity extends AppCompatActivity {
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        
        // Initialize codec
        MotorAudioCodec.initCodec();
        
        // Print codec info
        System.out.println("Version: " + MotorAudioCodec.getVersion());
        System.out.println("Bitrate (Balanced): " + MotorAudioCodec.getEstimatedBitrate(1) + " kbps");
        
        // Create encoder
        MotorAudioCodec.AudioEncoder encoder = new MotorAudioCodec.AudioEncoder(
            MotorAudioCodec.QUALITY_BALANCED,  // Quality level
            44100,                              // Sample rate
            2                                   // Channels
        );
        
        // Encode audio
        float[] pcmSamples = getAudioSamples();  // Your PCM data
        byte[] encoded = encoder.encode(pcmSamples);
        
        // Decode
        MotorAudioCodec.AudioDecoder decoder = new MotorAudioCodec.AudioDecoder();
        float[] decoded = decoder.decode(encoded);
        
        // Use decoded audio...
    }
}
```

## Quality Levels

| Level | Bitrate | Compression | Use Case |
|-------|---------|-------------|----------|
| Cinema | 460 kbps | 3.4x | High-quality offline storage |
| Balanced | 192 kbps | 3.8x | Streaming (default) |
| EcoBattery | 48 kbps | 6.5x | Battery-critical, low bandwidth |

## Performance

- **Encode**: >10x realtime
- **Decode**: >50x realtime  
- **Memory**: <50MB for buffering
- **Latency**: <100ms end-to-end

## Supported Sample Rates

- 22,050 Hz (EcoBattery)
- 44,100 Hz (Balanced)
- 48,000 Hz (Cinema)

## Architecture Support

- ✓ ARM64 (aarch64)
- ✓ ARMv7 (armv7a)
- ✓ x86_64

## Example Usage - AudioTrack

```java
import android.media.AudioTrack;
import android.media.AudioFormat;

public class AudioPlayer {
    private AudioTrack audioTrack;
    private MotorAudioCodec.AudioDecoder decoder;
    
    public AudioPlayer() {
        decoder = new MotorAudioCodec.AudioDecoder();
        
        int bufferSize = AudioTrack.getMinBufferSize(
            44100, 
            AudioFormat.CHANNEL_OUT_STEREO, 
            AudioFormat.ENCODING_PCM_16BIT
        );
        
        audioTrack = new AudioTrack(
            AudioManager.STREAM_MUSIC,
            44100,
            AudioFormat.CHANNEL_OUT_STEREO,
            AudioFormat.ENCODING_PCM_16BIT,
            bufferSize,
            AudioTrack.MODE_STREAM
        );
    }
    
    public void playMPT4Audio(byte[] GOSBINData) {
        // Decode GOSBIN Motor (MMPT2/MMPT5)
        float[] decoded = decoder.decode(GOSBINData);
        
        // Convert float to PCM 16-bit
        short[] pcm16 = new short[decoded.length];
        for (int i = 0; i < decoded.length; i++) {
            pcm16[i] = (short) (decoded[i] * Short.MAX_VALUE);
        }
        
        // Play through AudioTrack
        audioTrack.play();
        audioTrack.write(pcm16, 0, pcm16.length);
        audioTrack.stop();
        audioTrack.release();
    }
}
```

## Troubleshooting

### "Cannot load library"

- Ensure `.so` files are in `android/libs/<abi>/`
- Verify correct architecture for device
- Check that `System.loadLibrary("motor_audio")` is called

### "Method not found" (JNI errors)

- Confirm Java class package matches JNI exports
- Check NDK version compatibility
- Verify native symbols are exported

### Performance Issues

- Use `QUALITY_ECO_BATTERY` on low-end devices
- Consider reducing sample rate for battery optimization
- Profile with Android Profiler

## Development

### Setup NDK

```bash
# macOS (via Homebrew)
brew install android-ndk
export NDK_HOME=/opt/homebrew/opt/android-ndk

# Linux
export NDK_HOME=$ANDROID_SDK_ROOT/ndk/[VERSION]
```

### Build Specific Target

```bash
cargo build --release \
    --target aarch64-linux-android \
    --features android
```

## License

MIT - See LICENSE file

## Support

For issues and questions: https://github.com/SiriusMagic/Motor-de-audio

