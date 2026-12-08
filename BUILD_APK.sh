#!/bin/bash

echo "╔════════════════════════════════════════════╗"
echo "║   Motor de Audio - Android APK Builder    ║"
echo "╚════════════════════════════════════════════╝"
echo ""

# Check if we're in the right directory
if [ ! -f "Cargo.toml" ]; then
    echo "❌ Error: Please run this script from Motor-de-audio root directory"
    exit 1
fi

# Navigate to android app
cd android-app || exit 1

echo "📦 Building Android APK..."
echo ""

# Check if gradlew exists
if [ ! -f "gradlew" ]; then
    echo "⚠️  gradlew not found, using global gradle"
    gradle_cmd="gradle"
else
    chmod +x gradlew
    gradle_cmd="./gradlew"
fi

# Clean and build
echo "🧹 Cleaning..."
$gradle_cmd clean

echo ""
echo "🔨 Building debug APK (optimized)..."
$gradle_cmd assembleDebug

if [ $? -eq 0 ]; then
    echo ""
    echo "✅ Build successful!"
    echo ""
    echo "📱 APK Location:"
    echo "   Debug: app/build/outputs/apk/debug/app-debug.apk"
    echo ""
    echo "📊 APK Info:"
    if [ -f "app/build/outputs/apk/debug/app-debug.apk" ]; then
        size=$(ls -lh app/build/outputs/apk/debug/app-debug.apk | awk '{print $5}')
        echo "   Size: $size"
    fi
    echo ""
    echo "🚀 Install on device:"
    echo "   adb install -r app/build/outputs/apk/debug/app-debug.apk"
    echo ""
    echo "💡 Or build release APK:"
    echo "   $gradle_cmd assembleRelease"
else
    echo ""
    echo "❌ Build failed!"
    exit 1
fi
