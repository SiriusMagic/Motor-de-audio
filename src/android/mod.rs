//! Android Integration - JNI bindings for GOSBIN Motor
//!
//! Provides FFI bindings to Android AudioTrack, MediaCodec, and system audio APIs

pub mod jni_audio;
pub mod jni_video;
pub mod audio_track;

pub use jni_audio::{JniAudioEncoder, JniAudioDecoder};
pub use jni_video::{JniVideoEncoder, JniVideoDecoder};
pub use audio_track::AudioTrack;
