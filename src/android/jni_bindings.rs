//! JNI bindings for Android integration
#![allow(non_snake_case)]

use jni::JNIEnv;
use jni::objects::{JClass, JByteArray, JFloatArray};
use jni::sys::{jbyteArray, jfloatArray, jint, jbyte};
use std::sync::Mutex;

lazy_static::lazy_static! {
    static ref CODEC: Mutex<crate::android::AndroidAudioCodec> = Mutex::new(crate::android::AndroidAudioCodec::new());
}

/// Initialize codec
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_initCodec(
    _env: JNIEnv,
    _class: JClass,
) {
    let _ = CODEC.lock();
}

/// Encode audio samples
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_encode(
    env: JNIEnv,
    _class: JClass,
    samples: JFloatArray,
    quality: jint,
) -> jbyteArray {
    let samples_vec = match env.convert_byte_array(samples as jbyteArray) {
        Ok(vec) => vec,
        Err(_) => return std::ptr::null_mut(),
    };

    // Convert byte array to float array
    let mut float_samples = Vec::new();
    for chunk in samples_vec.chunks(4) {
        if chunk.len() == 4 {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            let float_val = f32::from_le_bytes(bytes);
            float_samples.push(float_val);
        }
    }

    let encoded = match CODEC.lock() {
        Ok(mut codec) => codec.encode(&float_samples, quality as u8),
        Err(_) => return std::ptr::null_mut(),
    };

    match env.byte_array_from_slice(&encoded) {
        Ok(array) => array,
        Err(_) => std::ptr::null_mut(),
    }
}

/// Decode audio
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_decode(
    env: JNIEnv,
    _class: JClass,
    data: JByteArray,
) -> jfloatArray {
    let data_vec = match env.convert_byte_array(data) {
        Ok(vec) => vec,
        Err(_) => return std::ptr::null_mut(),
    };

    let decoded = match CODEC.lock() {
        Ok(mut codec) => codec.decode(&data_vec),
        Err(_) => return std::ptr::null_mut(),
    };

    match env.float_array_from_slice(&decoded) {
        Ok(array) => array,
        Err(_) => std::ptr::null_mut(),
    }
}

/// Get codec version
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_getVersion(
    env: JNIEnv,
    _class: JClass,
) -> jbyteArray {
    let version = b"MPT4.5-v1.0.0";
    match env.byte_array_from_slice(version) {
        Ok(array) => array,
        Err(_) => std::ptr::null_mut(),
    }
}

/// Get supported sample rates
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_getSupportedSampleRates(
    env: JNIEnv,
    _class: JClass,
) -> jbyteArray {
    // Supported sample rates: 22050, 44100, 48000
    let rates = vec![
        22050i32.to_le_bytes(),
        44100i32.to_le_bytes(),
        48000i32.to_le_bytes(),
    ].concat();

    match env.byte_array_from_slice(&rates) {
        Ok(array) => array,
        Err(_) => std::ptr::null_mut(),
    }
}

/// Get compression ratio for quality level
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_getCompressionRatio(
    _env: JNIEnv,
    _class: JClass,
    quality: jint,
) -> jint {
    match quality {
        0 => 340,  // Cinema: 3.4x
        1 => 380,  // Balanced: 3.8x
        2 => 650,  // EcoBattery: 6.5x
        _ => 0,
    }
}

/// Get estimated bitrate (kbps) for quality level
#[no_mangle]
pub extern "C" fn Java_com_siriusmagic_motoraudio_MotorAudioCodec_getEstimatedBitrate(
    _env: JNIEnv,
    _class: JClass,
    quality: jint,
) -> jint {
    match quality {
        0 => 460,   // Cinema: 460 kbps
        1 => 192,   // Balanced: 192 kbps
        2 => 48,    // EcoBattery: 48 kbps
        _ => 0,
    }
}
