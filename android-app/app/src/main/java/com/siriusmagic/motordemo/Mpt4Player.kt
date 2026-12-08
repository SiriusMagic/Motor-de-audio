package com.siriusmagic.motordemo

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import java.io.DataInputStream
import java.io.EOFException
import java.io.File
import java.io.RandomAccessFile

/** Streams an .mpt4 file through the Rust decoder into an AudioTrack, one block at a time. */
class Mpt4Player(
    private val file: File,
    private val onComplete: () -> Unit,
    private val onError: (String) -> Unit,
) {
    @Volatile private var stopped = false
    @Volatile var paused = false

    val sampleRate: Int
    private val channels: Int
    val totalFrames: Long
    @Volatile var framesPlayed: Long = 0
        private set

    init {
        val header = ByteArray(MptEngine.HEADER_LEN)
        file.inputStream().use { DataInputStream(it).readFully(header) }
        val h = MptEngine.parseHeader(header) ?: throw IllegalArgumentException("Not an MPT4.5 file")
        channels = h[1]
        sampleRate = h[2]
        totalFrames = countFrames()
    }

    /** Each block payload starts with: channel-0 length u32, then a codec stream whose bytes 4..8 hold its sample count. */
    private fun countFrames(): Long {
        var total = 0L
        RandomAccessFile(file, "r").use { raf ->
            var pos = MptEngine.HEADER_LEN.toLong()
            val buf = ByteArray(12)
            while (pos + 4 + 12 <= raf.length()) {
                raf.seek(pos)
                raf.readFully(buf, 0, 4)
                val len = le32(buf, 0)
                raf.readFully(buf, 0, 12)
                total += le32(buf, 8).toLong() and 0xffffffffL
                pos += 4 + len
            }
        }
        return total
    }

    fun start() {
        Thread({ run() }, "mpt4-player").start()
    }

    fun stop() {
        stopped = true
    }

    private fun run() {
        val channelMask = if (channels == 1) AudioFormat.CHANNEL_OUT_MONO else AudioFormat.CHANNEL_OUT_STEREO
        val minBuf = AudioTrack.getMinBufferSize(sampleRate, channelMask, AudioFormat.ENCODING_PCM_16BIT)
        val track = AudioTrack.Builder()
            .setAudioAttributes(
                AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_MEDIA)
                    .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                    .build()
            )
            .setAudioFormat(
                AudioFormat.Builder()
                    .setSampleRate(sampleRate)
                    .setChannelMask(channelMask)
                    .setEncoding(AudioFormat.ENCODING_PCM_16BIT)
                    .build()
            )
            .setBufferSizeInBytes(maxOf(minBuf * 4, sampleRate * channels))
            .setTransferMode(AudioTrack.MODE_STREAM)
            .build()

        var written = 0L
        try {
            track.play()
            DataInputStream(file.inputStream().buffered()).use { input ->
                input.skipBytes(MptEngine.HEADER_LEN)
                val lenBuf = ByteArray(4)
                while (!stopped) {
                    try {
                        input.readFully(lenBuf)
                    } catch (e: EOFException) {
                        break
                    }
                    val payload = ByteArray(le32(lenBuf, 0))
                    input.readFully(payload)
                    val pcm = MptEngine.decodeBlock(payload, channels)

                    var off = 0
                    while (off < pcm.size && !stopped) {
                        if (paused) {
                            if (track.playState == AudioTrack.PLAYSTATE_PLAYING) track.pause()
                            Thread.sleep(50)
                            continue
                        }
                        if (track.playState != AudioTrack.PLAYSTATE_PLAYING) track.play()
                        val n = track.write(pcm, off, minOf(4096, pcm.size - off))
                        if (n < 0) throw IllegalStateException("AudioTrack error $n")
                        off += n
                        framesPlayed = (track.playbackHeadPosition.toLong() and 0xffffffffL)
                    }
                    written += pcm.size / channels
                }
            }
            // Let the buffered tail play out before reporting completion.
            while (!stopped) {
                framesPlayed = track.playbackHeadPosition.toLong() and 0xffffffffL
                if (framesPlayed >= written) break
                if (paused) track.pause() else if (track.playState != AudioTrack.PLAYSTATE_PLAYING) track.play()
                Thread.sleep(50)
            }
            if (!stopped) onComplete()
        } catch (e: Exception) {
            if (!stopped) onError(e.message ?: e.toString())
        } finally {
            runCatching { track.pause(); track.flush() }
            track.release()
        }
    }

    private fun le32(b: ByteArray, o: Int): Int =
        (b[o].toInt() and 0xff) or ((b[o + 1].toInt() and 0xff) shl 8) or
            ((b[o + 2].toInt() and 0xff) shl 16) or ((b[o + 3].toInt() and 0xff) shl 24)
}
