package com.siriusmagic.motordemo

import android.content.Context
import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.net.Uri
import java.io.DataInputStream
import java.io.EOFException
import java.io.FileInputStream
import java.nio.ByteBuffer
import java.nio.channels.Channels

/** Streams an .mpt4 file through the Rust decoder into an AudioTrack, one block at a time. */
class Mpt4Player(
    context: Context,
    uri: Uri,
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

    private val pfd = context.contentResolver.openFileDescriptor(uri, "r")
        ?: throw IllegalArgumentException("Cannot open file")
    private val channel = FileInputStream(pfd.fileDescriptor).channel

    init {
        try {
            val header = ByteArray(MptEngine.HEADER_LEN)
            readAt(0, header)
            val h = MptEngine.parseHeader(header) ?: throw IllegalArgumentException("Not an MPT4.5 file")
            channels = h[1]
            sampleRate = h[2]
            totalFrames = countFrames()
        } catch (e: Exception) {
            pfd.close()
            throw e
        }
    }

    private fun readAt(pos: Long, dst: ByteArray) {
        val bb = ByteBuffer.wrap(dst)
        while (bb.hasRemaining()) {
            if (channel.read(bb, pos + bb.position()) < 0) throw EOFException()
        }
    }

    /** Each block payload starts with: channel-0 length u32, then a codec stream whose bytes 4..8 hold its sample count. */
    private fun countFrames(): Long {
        var total = 0L
        val size = channel.size()
        var pos = MptEngine.HEADER_LEN.toLong()
        val buf = ByteArray(16)
        while (pos + buf.size <= size) {
            readAt(pos, buf)
            total += le32(buf, 12).toLong() and 0xffffffffL
            pos += 4 + le32(buf, 0)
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
            channel.position(MptEngine.HEADER_LEN.toLong())
            DataInputStream(Channels.newInputStream(channel).buffered()).use { input ->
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
            runCatching { pfd.close() }
        }
    }

    private fun le32(b: ByteArray, o: Int): Int =
        (b[o].toInt() and 0xff) or ((b[o + 1].toInt() and 0xff) shl 8) or
            ((b[o + 2].toInt() and 0xff) shl 16) or ((b[o + 3].toInt() and 0xff) shl 24)
}
