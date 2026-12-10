//! JNI entry points for GOSBIN Motor (MMPT2/MMPT5)
//! Uses new JNI audio/video bindings instead of legacy MMPT4
#![allow(non_snake_case)]

use jni::objects::{JByteArray, JObject};
use jni::sys::jbyteArray;
use jni::JNIEnv;

// Legacy MMPT4 support removed - use JniAudioEncoder/Decoder from jni_audio.rs
// Legacy MMPT4 support removed - use JniVideoEncoder/Decoder from jni_video.rs

fn bytes_to_java(env: &mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    env.byte_array_from_slice(bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

// NOTE: Legacy JNI bindings for MMPT4 have been removed.
// Please use the new JNI audio/video modules:
//   - crate::android::jni_audio::{JniAudioEncoder, JniAudioDecoder}
//   - crate::android::jni_video::{JniVideoEncoder, JniVideoDecoder}
//   - crate::android::audio_track::AudioTrack
