# Motor de Audio ProGuard rules

# Keep Android classes
-keep class androidx.** { *; }
-keep class android.** { *; }

# Keep Motor de Audio JNI
-keepclasseswithmembernames class * {
    native <methods>;
}

# Keep enums
-keepclassmembers enum * {
    public static **[] values();
    public static ** valueOf(java.lang.String);
}

# Keep Kotlin metadata
-keep class kotlin.metadata.** { *; }
-keep interface kotlin.metadata.** { *; }

# General optimization
-repackageclasses
-optimizationpasses 5
-dontusemixedcaseclassnames
