#!/bin/bash

# Motor de Audio - Quick APK Builder
# This script generates the APK on your local machine with Android SDK

set -e

echo "╔════════════════════════════════════════════════════════╗"
echo "║   Motor de Audio - Android APK Quick Builder          ║"
echo "║                 v0.1.0                                 ║"
echo "╚════════════════════════════════════════════════════════╝"
echo ""

# Check environment
if [ ! -d "android-app" ]; then
    echo "❌ Error: Please run from Motor-de-audio root directory"
    exit 1
fi

# Check for Android SDK
if [ -z "$ANDROID_SDK_ROOT" ] && [ -z "$ANDROID_HOME" ]; then
    echo "⚠️  Warning: ANDROID_SDK_ROOT or ANDROID_HOME not set"
    echo ""
    echo "Quick setup:"
    echo "  1. Install Android Studio from:"
    echo "     https://developer.android.com/studio"
    echo ""
    echo "  2. Set environment variable:"
    echo "     export ANDROID_SDK_ROOT=~/Android/Sdk"
    echo ""
    echo "  3. Install required SDK:"
    echo "     sdkmanager 'platforms;android-34' 'build-tools;34.0.0'"
    echo ""
    echo "  4. Run this script again"
    exit 1
fi

echo "✅ Android SDK found: ${ANDROID_SDK_ROOT:-$ANDROID_HOME}"
echo ""

cd android-app

echo "🧹 Cleaning previous builds..."
gradle clean --no-daemon 2>/dev/null || true
echo ""

echo "🔨 Building debug APK..."
gradle assembleDebug --no-daemon

if [ $? -eq 0 ]; then
    echo ""
    echo "╔════════════════════════════════════════════════════════╗"
    echo "║                  ✅ BUILD SUCCESSFUL!                 ║"
    echo "╚════════════════════════════════════════════════════════╝"
    echo ""
    echo "📱 APK Ready:"
    APK_PATH="app/build/outputs/apk/debug/app-debug.apk"
    if [ -f "$APK_PATH" ]; then
        SIZE=$(ls -lh "$APK_PATH" | awk '{print $5}')
        echo "   Path: $APK_PATH"
        echo "   Size: $SIZE"
        echo ""
        echo "🚀 Install on device:"
        echo "   adb install -r $APK_PATH"
        echo ""
        echo "📱 Or install on emulator:"
        echo "   # Start emulator first"
        echo "   emulator -avd Pixel4 &"
        echo "   # Then:"
        echo "   adb install -r $APK_PATH"
        echo ""
        echo "📊 Build Release APK (optimized):"
        echo "   gradle assembleRelease --no-daemon"
    fi
else
    echo ""
    echo "❌ Build failed!"
    echo ""
    echo "Common issues:"
    echo "  • ANDROID_SDK_ROOT not set - see above"
    echo "  • Build tools not installed"
    echo "  • Java version mismatch (need Java 11+)"
    echo ""
    exit 1
fi
