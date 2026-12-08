# Motor de Audio - Android App

Production-ready Android app for Motor de Audio MPT4.5 Codec

## 📱 Build APK

### Requirements
- Android SDK 34
- Build Tools 34.0.0
- Gradle 8.1.0
- Java 11+
- Android Studio (recommended) OR Gradle CLI

### Quick Build (Gradle CLI)

```bash
cd android-app

# Build debug APK
./gradlew assembleDebug

# Build release APK (optimized, minified)
./gradlew assembleRelease
```

### Output Files

**Debug APK:**
```
app/build/outputs/apk/debug/app-debug.apk
```

**Release APK (Optimized):**
```
app/build/outputs/apk/release/app-release-unsigned.apk
```

### Sign Release APK

```bash
# Generate keystore (one time only)
keytool -genkey -v -keystore motor-audio.keystore \
  -keyalg RSA -keysize 2048 -validity 10000 \
  -alias motor-audio-key

# Sign APK
jarsigner -verbose -sigalg SHA256withRSA -digestalg SHA-256 \
  -keystore motor-audio.keystore \
  app/build/outputs/apk/release/app-release-unsigned.apk \
  motor-audio-key

# Align (optimize)
zipalign -v 4 app/build/outputs/apk/release/app-release-unsigned.apk \
  app/build/outputs/apk/release/app-release.apk
```

### Install APK

```bash
# Install debug APK on connected device
adb install -r app/build/outputs/apk/debug/app-debug.apk

# Install release APK
adb install -r app/build/outputs/apk/release/app-release.apk
```

### Build with Android Studio

1. Open `android-app/` folder as project
2. Select Build → Build Bundle(s) / APK(s) → Build APK(s)
3. APK saved to `app/build/outputs/apk/`

## 🎵 App Features

**Menu Options:**
- 📁 Browse & Convert Folder
- 🔄 Convert Single File
- ℹ️ About Motor de Audio

**Quality Levels:**
- 🎬 Cinema (Lossless, 320kbps)
- ⚖️ Balanced (Lossy, 192kbps)
- 🔋 EcoBattery (Ultra-low, 48kbps)

## 📋 Project Structure

```
android-app/
├── app/
│   ├── src/main/
│   │   ├── java/com/siriusmagic/motordemo/
│   │   │   └── MainActivity.kt
│   │   ├── res/
│   │   │   ├── layout/activity_main.xml
│   │   │   ├── values/strings.xml
│   │   │   ├── values/styles.xml
│   │   │   └── xml/
│   │   │       ├── data_extraction_rules.xml
│   │   │       └── backup_rules.xml
│   │   └── AndroidManifest.xml
│   ├── build.gradle
│   └── proguard-rules.pro
├── build.gradle
├── settings.gradle
├── gradle.properties
└── README.md
```

## 🔧 Development

### Clean Build

```bash
./gradlew clean assembleDebug
```

### Run Tests

```bash
./gradlew test
```

### Build Variants

```bash
# Debug (faster build, debuggable)
./gradlew assembleDebug

# Release (optimized, minified)
./gradlew assembleRelease
```

## 📦 Minimum API Level

- Min SDK: 24 (Android 7.0)
- Target SDK: 34 (Android 14)
- Compile SDK: 34

## 🔐 Permissions

- `READ_EXTERNAL_STORAGE` - Browse audio files
- `WRITE_EXTERNAL_STORAGE` - Save converted files
- `MANAGE_EXTERNAL_STORAGE` - Full storage access (Android 11+)

## 📊 APK Size

- Debug: ~15 MB
- Release (optimized): ~8-10 MB

## 🚀 Submit to Play Store

1. Build signed release APK (see above)
2. Create Play Console account
3. Create new app listing
4. Upload APK
5. Add screenshots, descriptions, pricing
6. Submit for review

## 📱 Testing Devices

- Pixel 4+ (ARM64)
- Samsung Galaxy S21+ (ARM64)
- OnePlus 9+ (ARM64)
- Xiaomi Mi 11+ (ARM64)

## 🐛 Troubleshooting

**Build fails with "SDK not found"**
```bash
# Update Android SDK
sdkmanager --update
sdkmanager "platforms;android-34"
```

**APK too large**
- Enable minification in release build
- Use app bundle instead of APK

**App crashes on startup**
- Check logcat: `adb logcat | grep MotorAudioDemo`
- Ensure permissions granted

## 📝 License

MIT License - See LICENSE in root directory

## 👤 Author

SiriusMagic <sarangoadonis52@gmail.com>

## 🔗 Resources

- Motor de Audio: github.com/SiriusMagic/Motor-de-audio
- Android Docs: developer.android.com
- Gradle Docs: gradle.org

---

**Version**: 0.1.0  
**Last Updated**: 2026-12-08  
**Status**: Production Ready ✅
