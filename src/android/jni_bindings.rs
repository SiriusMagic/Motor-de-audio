//! JNI entry points for `com.siriusmagic.motordemo.MptEngine` (a Kotlin `object`).
#![allow(non_snake_case)]

use jni::objects::{JByteArray, JObject, JShortArray};
use jni::sys::{jbyteArray, jint, jintArray, jshortArray};
use jni::JNIEnv;

use crate::mpt4;

fn quality(id: jint) -> crate::Quality {
    mpt4::quality_from_id(id as u8).unwrap_or(crate::Quality::Balanced)
}

fn bytes_to_java(env: &mut JNIEnv, bytes: &[u8]) -> jbyteArray {
    env.byte_array_from_slice(bytes)
        .map(|a| a.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

/// `fun header(sampleRate: Int, channels: Int, quality: Int): ByteArray`
#[no_mangle]
pub extern "system" fn Java_com_siriusmagic_motordemo_MptEngine_header(
    mut env: JNIEnv,
    _this: JObject,
    sample_rate: jint,
    channels: jint,
    quality_id: jint,
) -> jbyteArray {
    let h = mpt4::write_header(sample_rate as u32, channels as u8, quality(quality_id));
    bytes_to_java(&mut env, &h)
}

/// `fun parseHeader(bytes: ByteArray): IntArray?` -> `[quality, channels, sampleRate]`
#[no_mangle]
pub extern "system" fn Java_com_siriusmagic_motordemo_MptEngine_parseHeader(
    mut env: JNIEnv,
    _this: JObject,
    bytes: JByteArray,
) -> jintArray {
    let Ok(raw) = env.convert_byte_array(&bytes) else { return std::ptr::null_mut() };
    let Some(h) = mpt4::read_header(&raw) else { return std::ptr::null_mut() };
    let q = match h.quality {
        crate::Quality::Cinema => 0,
        crate::Quality::Balanced => 1,
        crate::Quality::EcoBattery => 2,
    };
    let values = [q, h.channels as jint, h.sample_rate as jint];
    let Ok(arr) = env.new_int_array(3) else { return std::ptr::null_mut() };
    if env.set_int_array_region(&arr, 0, &values).is_err() {
        return std::ptr::null_mut();
    }
    arr.into_raw()
}

/// `fun encodeBlock(pcm: ShortArray, channels: Int, quality: Int): ByteArray`
#[no_mangle]
pub extern "system" fn Java_com_siriusmagic_motordemo_MptEngine_encodeBlock(
    mut env: JNIEnv,
    _this: JObject,
    pcm: JShortArray,
    channels: jint,
    quality_id: jint,
) -> jbyteArray {
    let Ok(len) = env.get_array_length(&pcm) else { return std::ptr::null_mut() };
    let mut samples = vec![0i16; len as usize];
    if env.get_short_array_region(&pcm, 0, &mut samples).is_err() {
        return std::ptr::null_mut();
    }
    let payload = mpt4::encode_block(&samples, channels as u8, quality(quality_id));
    bytes_to_java(&mut env, &payload)
}

/// `fun decodeBlock(payload: ByteArray, channels: Int): ShortArray`
#[no_mangle]
pub extern "system" fn Java_com_siriusmagic_motordemo_MptEngine_decodeBlock(
    mut env: JNIEnv,
    _this: JObject,
    payload: JByteArray,
    channels: jint,
) -> jshortArray {
    let Ok(raw) = env.convert_byte_array(&payload) else { return std::ptr::null_mut() };
    let pcm = mpt4::decode_block(&raw, channels as u8);
    let Ok(arr) = env.new_short_array(pcm.len() as jint) else { return std::ptr::null_mut() };
    if env.set_short_array_region(&arr, 0, &pcm).is_err() {
        return std::ptr::null_mut();
    }
    arr.into_raw()
}
