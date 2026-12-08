#!/bin/bash
# Builds libmotor_audio.so for each Android ABI into android-app/app/src/main/jniLibs.
# Needs: ANDROID_NDK_HOME (or an NDK under $ANDROID_SDK_ROOT/ndk) and
#   rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android
set -euo pipefail
cd "$(dirname "$0")"

SDK="${ANDROID_SDK_ROOT:-${ANDROID_HOME:-$HOME/Android/Sdk}}"
NDK="${ANDROID_NDK_HOME:-$(ls -d "$SDK"/ndk/* 2>/dev/null | sort -V | tail -1)}"
[ -d "$NDK" ] || { echo "Android NDK not found (set ANDROID_NDK_HOME)"; exit 1; }
BIN="$NDK/toolchains/llvm/prebuilt/linux-x86_64/bin"
API=24
OUT=android-app/app/src/main/jniLibs

build() {
    local target=$1 abi=$2 clang=$3
    local var
    var="CARGO_TARGET_$(echo "$target" | tr 'a-z-' 'A-Z_')_LINKER"
    echo "== $abi"
    env "$var=$BIN/${clang}${API}-clang" "CC_${target//-/_}=$BIN/${clang}${API}-clang" \
        "AR_${target//-/_}=$BIN/llvm-ar" \
        cargo build --release --lib --features android --target "$target"
    mkdir -p "$OUT/$abi"
    cp "target/$target/release/libmotor_audio.so" "$OUT/$abi/"
}

build aarch64-linux-android     arm64-v8a   aarch64-linux-android
build armv7-linux-androideabi   armeabi-v7a armv7a-linux-androideabi
build x86_64-linux-android      x86_64      x86_64-linux-android

ls -lh "$OUT"/*/libmotor_audio.so
