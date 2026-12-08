package com.siriusmagic.motordemo

/** Bridge to the Rust MPT4.5 engine (libmotor_audio.so). */
object MptEngine {
    init {
        System.loadLibrary("motor_audio")
    }

    const val CINEMA = 0
    const val BALANCED = 1
    const val ECO = 2

    external fun header(sampleRate: Int, channels: Int, quality: Int): ByteArray

    /** Returns [quality, channels, sampleRate], or null if not an MPT4.5 file. */
    external fun parseHeader(bytes: ByteArray): IntArray?

    external fun encodeBlock(pcm: ShortArray, channels: Int, quality: Int): ByteArray

    external fun decodeBlock(payload: ByteArray, channels: Int): ShortArray

    const val HEADER_LEN = 16
}
