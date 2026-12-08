/**
 * Motor de Audio Codec - Android JNI Wrapper
 * MPT4.5 high-performance audio codec for Android
 */
package com.siriusmagic.motoraudio;

public class MotorAudioCodec {
    static {
        // Load native library
        System.loadLibrary("motor_audio");
    }

    // Quality levels
    public static final int QUALITY_CINEMA = 0;      // Lossless, 460 kbps
    public static final int QUALITY_BALANCED = 1;    // Lossy, 192 kbps
    public static final int QUALITY_ECO_BATTERY = 2; // Ultra-low, 48 kbps

    /**
     * Initialize codec
     */
    public static native void initCodec();

    /**
     * Encode audio samples to MPT4.5 format
     *
     * @param samples Audio samples (float array)
     * @param quality Quality level (0=Cinema, 1=Balanced, 2=EcoBattery)
     * @return Encoded audio data (byte array)
     */
    public static native byte[] encode(float[] samples, int quality);

    /**
     * Decode MPT4.5 audio
     *
     * @param data Encoded audio data
     * @return Decoded audio samples (float array)
     */
    public static native float[] decode(byte[] data);

    /**
     * Get codec version
     *
     * @return Version string
     */
    public static native String getVersion();

    /**
     * Get supported sample rates
     *
     * @return Array of supported sample rates (Hz)
     */
    public static native int[] getSupportedSampleRates();

    /**
     * Get compression ratio for quality level
     *
     * @param quality Quality level
     * @return Compression ratio * 100 (e.g., 340 = 3.4x)
     */
    public static native int getCompressionRatio(int quality);

    /**
     * Get estimated bitrate for quality level
     *
     * @param quality Quality level
     * @return Bitrate in kbps
     */
    public static native int getEstimatedBitrate(int quality);

    // Helper class for audio encoding/decoding
    public static class AudioEncoder {
        private int quality;
        private int sampleRate;
        private int channels;

        public AudioEncoder(int quality, int sampleRate, int channels) {
            this.quality = quality;
            this.sampleRate = sampleRate;
            this.channels = channels;
            initCodec();
        }

        /**
         * Encode audio
         *
         * @param samples PCM audio samples
         * @return Encoded data
         */
        public byte[] encode(float[] samples) {
            return MotorAudioCodec.encode(samples, quality);
        }

        /**
         * Get quality level name
         */
        public String getQualityName() {
            switch (quality) {
                case QUALITY_CINEMA:
                    return "Cinema (Lossless)";
                case QUALITY_BALANCED:
                    return "Balanced (Lossy)";
                case QUALITY_ECO_BATTERY:
                    return "EcoBattery (Ultra-low)";
                default:
                    return "Unknown";
            }
        }

        /**
         * Get compression ratio
         */
        public double getCompressionRatio() {
            return getCompressionRatio(quality) / 100.0;
        }

        /**
         * Get bitrate (kbps)
         */
        public int getBitrate() {
            return getEstimatedBitrate(quality);
        }
    }

    public static class AudioDecoder {
        public AudioDecoder() {
            initCodec();
        }

        /**
         * Decode audio
         *
         * @param data Encoded audio
         * @return PCM samples
         */
        public float[] decode(byte[] data) {
            return MotorAudioCodec.decode(data);
        }
    }

    // Example usage
    public static void main(String[] args) {
        System.out.println("Motor de Audio - MPT4.5 Codec");
        System.out.println("Version: " + getVersion());

        // Show supported sample rates
        int[] rates = getSupportedSampleRates();
        System.out.println("Supported sample rates: ");
        for (int rate : rates) {
            System.out.println("  " + rate + " Hz");
        }

        // Show quality levels
        System.out.println("\nQuality levels:");
        String[] qualities = {"Cinema", "Balanced", "EcoBattery"};
        for (int i = 0; i < qualities.length; i++) {
            System.out.println("  " + qualities[i] + ": "
                + getCompressionRatio(i) / 100.0 + "x compression, "
                + getEstimatedBitrate(i) + " kbps");
        }
    }
}
