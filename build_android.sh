#!/bin/bash
# Build script for Android targets

echo "=== Building Motor de Audio for Android ==="

# Supported Android architectures
TARGETS=(
    "aarch64-linux-android"      # ARM64
    "armv7-linux-androideabi"    # ARMv7
    "x86_64-linux-android"       # x86_64
)

# NDK level (Android API level)
NDK_LEVEL=21

for TARGET in "${TARGETS[@]}"; do
    echo ""
    echo "Building for $TARGET..."

    # Build release binary
    cargo build --release \
        --target "$TARGET" \
        --features android \
        2>&1 | grep -E "Compiling|Finished|error"

    if [ $? -eq 0 ]; then
        # Find the compiled .so file
        SO_FILE="target/$TARGET/release/libmotor_audio.so"
        if [ -f "$SO_FILE" ]; then
            echo "✓ Built: $SO_FILE"

            # Copy to Android libs directory structure
            ABI=""
            case "$TARGET" in
                aarch64-linux-android) ABI="arm64-v8a" ;;
                armv7-linux-androideabi) ABI="armeabi-v7a" ;;
                x86_64-linux-android) ABI="x86_64" ;;
            esac

            mkdir -p "android/libs/$ABI"
            cp "$SO_FILE" "android/libs/$ABI/"
            echo "  Copied to: android/libs/$ABI/libmotor_audio.so"
        else
            echo "✗ Library not found: $SO_FILE"
        fi
    else
        echo "✗ Build failed for $TARGET"
    fi
done

echo ""
echo "=== Build Complete ==="
echo "Android libraries ready in: android/libs/"
echo ""
echo "Directory structure:"
echo "  android/libs/"
echo "  ├── arm64-v8a/libmotor_audio.so"
echo "  ├── armeabi-v7a/libmotor_audio.so"
echo "  └── x86_64/libmotor_audio.so"
