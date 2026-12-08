package com.siriusmagic.motordemo

import android.content.Context
import android.media.AudioFormat
import android.media.MediaCodec
import android.media.MediaExtractor
import android.media.MediaFormat
import android.net.Uri
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.nio.ByteOrder

/** Decodes any Android-supported audio (MP3, AAC, FLAC...) to PCM and re-encodes it as MPT4.5. */
object Mpt4Converter {

    fun convert(context: Context, source: Uri, target: File, quality: Int) {
        val tmp = File(target.parentFile, target.name + ".part")
        val extractor = MediaExtractor()
        var codec: MediaCodec? = null
        try {
            extractor.setDataSource(context, source, null)
            val trackIndex = (0 until extractor.trackCount).firstOrNull {
                extractor.getTrackFormat(it).getString(MediaFormat.KEY_MIME)?.startsWith("audio/") == true
            } ?: throw IllegalArgumentException("No audio track")
            extractor.selectTrack(trackIndex)
            val inFormat = extractor.getTrackFormat(trackIndex)

            codec = MediaCodec.createDecoderByType(inFormat.getString(MediaFormat.KEY_MIME)!!)
            codec.configure(inFormat, null, null, 0)
            codec.start()

            BufferedOutputStream(FileOutputStream(tmp)).use { out ->
                val writer = BlockWriter(out, quality)
                val info = MediaCodec.BufferInfo()
                var inputDone = false
                var outputDone = false
                var floatPcm = false

                while (!outputDone) {
                    if (!inputDone) {
                        val inIdx = codec.dequeueInputBuffer(10_000)
                        if (inIdx >= 0) {
                            val buf = codec.getInputBuffer(inIdx)!!
                            val size = extractor.readSampleData(buf, 0)
                            if (size < 0) {
                                codec.queueInputBuffer(inIdx, 0, 0, 0, MediaCodec.BUFFER_FLAG_END_OF_STREAM)
                                inputDone = true
                            } else {
                                codec.queueInputBuffer(inIdx, 0, size, extractor.sampleTime, 0)
                                extractor.advance()
                            }
                        }
                    }

                    val outIdx = codec.dequeueOutputBuffer(info, 10_000)
                    when {
                        outIdx == MediaCodec.INFO_OUTPUT_FORMAT_CHANGED -> {
                            val f = codec.outputFormat
                            floatPcm = f.containsKey(MediaFormat.KEY_PCM_ENCODING) &&
                                f.getInteger(MediaFormat.KEY_PCM_ENCODING) == AudioFormat.ENCODING_PCM_FLOAT
                            writer.start(
                                f.getInteger(MediaFormat.KEY_SAMPLE_RATE),
                                f.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
                            )
                        }
                        outIdx >= 0 -> {
                            if (info.size > 0) {
                                if (!writer.started) {
                                    writer.start(
                                        inFormat.getInteger(MediaFormat.KEY_SAMPLE_RATE),
                                        inFormat.getInteger(MediaFormat.KEY_CHANNEL_COUNT)
                                    )
                                }
                                val buf = codec.getOutputBuffer(outIdx)!!
                                buf.position(info.offset)
                                buf.limit(info.offset + info.size)
                                buf.order(ByteOrder.nativeOrder())
                                if (floatPcm) {
                                    val fb = buf.asFloatBuffer()
                                    val samples = ShortArray(fb.remaining()) {
                                        (fb.get() * 32767f).coerceIn(-32768f, 32767f).toInt().toShort()
                                    }
                                    writer.add(samples)
                                } else {
                                    val sb = buf.asShortBuffer()
                                    val samples = ShortArray(sb.remaining())
                                    sb.get(samples)
                                    writer.add(samples)
                                }
                            }
                            codec.releaseOutputBuffer(outIdx, false)
                            if (info.flags and MediaCodec.BUFFER_FLAG_END_OF_STREAM != 0) outputDone = true
                        }
                    }
                }
                writer.finish()
            }
            if (!tmp.renameTo(target)) throw IllegalStateException("Could not save ${target.name}")
        } finally {
            tmp.delete()
            codec?.let { runCatching { it.stop() }; it.release() }
            extractor.release()
        }
    }

    /** Buffers interleaved PCM into 1-second blocks and writes them as length-prefixed MPT4.5 blocks. */
    private class BlockWriter(private val out: BufferedOutputStream, private val quality: Int) {
        var started = false
            private set
        private var channels = 2
        private var block = ShortArray(0)
        private var filled = 0

        fun start(sampleRate: Int, channels: Int) {
            if (started) return
            started = true
            this.channels = channels
            block = ShortArray(sampleRate * channels)
            out.write(MptEngine.header(sampleRate, channels, quality))
        }

        fun add(samples: ShortArray) {
            var pos = 0
            while (pos < samples.size) {
                val n = minOf(samples.size - pos, block.size - filled)
                System.arraycopy(samples, pos, block, filled, n)
                filled += n
                pos += n
                if (filled == block.size) flush()
            }
        }

        fun finish() {
            if (!started) throw IllegalStateException("No audio decoded")
            if (filled > 0) flush()
            out.flush()
        }

        private fun flush() {
            val payload = MptEngine.encodeBlock(block.copyOf(filled - filled % channels), channels, quality)
            val n = payload.size
            out.write(byteArrayOf(n.toByte(), (n shr 8).toByte(), (n shr 16).toByte(), (n shr 24).toByte()))
            out.write(payload)
            filled = 0
        }
    }
}
