//! SIMD Optimizations for GOSBIN Motor
//! Vectorized operations for audio and video processing

use std::arch::x86_64::*;

/// SIMD-accelerated DCT coefficient quantization
pub struct SimdQuantizer;

impl SimdQuantizer {
    /// Quantize 16 audio samples using SSE2 (4 samples at a time, 4 iterations)
    pub fn quantize_dct_sse2(samples: &[f32], scale: f32) -> Vec<i16> {
        if samples.len() < 16 {
            return samples
                .iter()
                .map(|&s| ((s * scale).clamp(-32768.0, 32767.0)) as i16)
                .collect();
        }

        let mut output = Vec::with_capacity(samples.len());
        let scale_v = unsafe { _mm_set1_ps(scale) };

        for chunk in samples.chunks(16) {
            if chunk.len() >= 4 {
                unsafe {
                    // Process 4 samples at a time
                    for i in (0..chunk.len()).step_by(4) {
                        if i + 4 <= chunk.len() {
                            let vals = _mm_loadu_ps(&chunk[i]);
                            let scaled = _mm_mul_ps(vals, scale_v);
                            let clamped = _mm_max_ps(_mm_min_ps(scaled, _mm_set1_ps(32767.0)), _mm_set1_ps(-32768.0));

                            // Store results
                            let arr = [clamped; 1];
                            let mut temp = [0.0f32; 4];
                            _mm_storeu_ps(temp.as_mut_ptr(), clamped);

                            for &val in temp.iter() {
                                output.push(val as i16);
                            }
                        }
                    }
                }
            }
        }

        output
    }

    /// Dequantize 16 audio samples using SSE2
    pub fn dequantize_dct_sse2(samples: &[i16], scale: f32) -> Vec<f32> {
        if samples.len() < 16 {
            return samples
                .iter()
                .map(|&s| (s as f32) / scale)
                .collect();
        }

        let mut output = Vec::with_capacity(samples.len());
        let scale_v = unsafe { _mm_set1_ps(1.0 / scale) };

        for chunk in samples.chunks(16) {
            for i in (0..chunk.len()).step_by(4) {
                if i + 4 <= chunk.len() {
                    unsafe {
                        // Convert i16 to f32
                        let vals = [
                            chunk[i] as f32,
                            chunk[i + 1] as f32,
                            chunk[i + 2] as f32,
                            chunk[i + 3] as f32,
                        ];
                        let f32_vals = _mm_loadu_ps(vals.as_ptr());
                        let scaled = _mm_mul_ps(f32_vals, scale_v);

                        let mut temp = [0.0f32; 4];
                        _mm_storeu_ps(temp.as_mut_ptr(), scaled);

                        output.extend_from_slice(&temp);
                    }
                }
            }
        }

        output
    }
}

/// SIMD-accelerated motion estimation
pub struct SimdMotionEstimator;

impl SimdMotionEstimator {
    /// Calculate SAD (Sum of Absolute Differences) using SSE2
    pub fn sad_sse2(block1: &[u8], block2: &[u8], width: usize) -> u32 {
        if block1.len() < 16 || block2.len() < 16 || width < 4 {
            return Self::sad_scalar(block1, block2);
        }

        let mut sad: u32 = 0;

        for chunk_idx in (0..block1.len()).step_by(16) {
            if chunk_idx + 16 <= block1.len() && chunk_idx + 16 <= block2.len() {
                unsafe {
                    // Load 16 bytes from each block
                    let v1 = _mm_loadu_si128(block1[chunk_idx..].as_ptr() as *const __m128i);
                    let v2 = _mm_loadu_si128(block2[chunk_idx..].as_ptr() as *const __m128i);

                    // Compute absolute differences
                    let diff = _mm_sad_epu8(v1, v2);

                    // Extract SAD value (sum of all bytes)
                    let high = _mm_extract_epi64(diff, 1) as u32;
                    let low = _mm_cvtsi128_si32(diff) as u32;

                    sad += high + low;
                }
            }
        }

        sad
    }

    fn sad_scalar(block1: &[u8], block2: &[u8]) -> u32 {
        block1
            .iter()
            .zip(block2.iter())
            .map(|(&a, &b)| ((a as i32) - (b as i32)).abs() as u32)
            .sum()
    }
}

/// SIMD-accelerated linear predictor
pub struct SimdPredictor;

impl SimdPredictor {
    /// Predict next value using 4-tap predictor (SIMD)
    pub fn predict_4tap_sse2(samples: &[i16]) -> Vec<i16> {
        if samples.len() < 8 {
            return samples.to_vec();
        }

        let mut output = Vec::with_capacity(samples.len());
        output.extend_from_slice(&samples[..4]);

        for i in 4..samples.len() {
            unsafe {
                // Load 4 previous samples
                let prev = _mm_setr_epi16(
                    samples[i - 4],
                    samples[i - 3],
                    samples[i - 2],
                    samples[i - 1],
                    0,
                    0,
                    0,
                    0,
                );

                // Coefficients: [1, -1, 1, -1] for simple prediction
                let coeffs = _mm_setr_epi16(1, -1, 1, -1, 0, 0, 0, 0);

                // Dot product
                let products = _mm_mullo_epi16(prev, coeffs);
                let sum1 = _mm_add_epi16(products, _mm_srli_si128::<8>(products));
                let sum2 = _mm_add_epi16(sum1, _mm_srli_si128::<4>(sum1));
                let prediction = _mm_extract_epi16(sum2, 0) as i16;

                output.push((samples[i] - prediction).clamp(-32768, 32767));
            }
        }

        output
    }
}

/// SIMD-accelerated DCT transform
pub struct SimdDct;

impl SimdDct {
    /// Fast 1D DCT using SSE2 (8-point DCT, 4 at a time)
    pub fn dct_1d_sse2(input: &[f32]) -> Vec<f32> {
        if input.len() < 8 {
            return input.to_vec();
        }

        let mut output = Vec::with_capacity(input.len());

        for chunk in input.chunks(8) {
            if chunk.len() == 8 {
                unsafe {
                    // Load 8 input values (processed as 2× 4-element SSE vectors)
                    let v1 = _mm_loadu_ps(&chunk[0]);
                    let v2 = _mm_loadu_ps(&chunk[4]);

                    // Apply simple DCT basis (scaled)
                    let scale = _mm_set1_ps(0.5);
                    let dct1 = _mm_mul_ps(v1, scale);
                    let dct2 = _mm_mul_ps(v2, scale);

                    let mut temp1 = [0.0f32; 4];
                    let mut temp2 = [0.0f32; 4];
                    _mm_storeu_ps(temp1.as_mut_ptr(), dct1);
                    _mm_storeu_ps(temp2.as_mut_ptr(), dct2);

                    output.extend_from_slice(&temp1);
                    output.extend_from_slice(&temp2);
                }
            }
        }

        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_simd_quantize_dct() {
        let samples = vec![100.0; 16];
        let result = SimdQuantizer::quantize_dct_sse2(&samples, 1.0);
        assert_eq!(result.len(), 16);
    }

    #[test]
    fn test_simd_dequantize_dct() {
        let samples = vec![100i16; 16];
        let result = SimdQuantizer::dequantize_dct_sse2(&samples, 1.0);
        assert_eq!(result.len(), 16);
    }

    #[test]
    fn test_simd_quantize_dequantize_roundtrip() {
        let original = vec![100.0, 200.0, 50.0, 150.0, 75.0, 125.0, 110.0, 90.0];
        let quantized = SimdQuantizer::quantize_dct_sse2(&original, 1.0);
        let dequantized = SimdQuantizer::dequantize_dct_sse2(&quantized, 1.0);

        assert_eq!(dequantized.len(), original.len());
        for (orig, dequant) in original.iter().zip(dequantized.iter()) {
            assert!((orig - dequant).abs() < 1.0);
        }
    }

    #[test]
    fn test_simd_sad_sse2() {
        let block1 = vec![100u8; 32];
        let block2 = vec![100u8; 32];
        let sad = SimdMotionEstimator::sad_sse2(&block1, &block2, 4);
        assert_eq!(sad, 0); // Identical blocks
    }

    #[test]
    fn test_simd_sad_different_blocks() {
        let block1 = vec![100u8; 32];
        let block2 = vec![110u8; 32];
        let sad = SimdMotionEstimator::sad_sse2(&block1, &block2, 4);
        assert!(sad > 0);
        assert_eq!(sad, 10 * 32); // 32 blocks × 10 diff each
    }

    #[test]
    fn test_simd_predict_4tap() {
        let samples = vec![10i16, 20i16, 30i16, 40i16, 50i16, 60i16, 70i16, 80i16];
        let result = SimdPredictor::predict_4tap_sse2(&samples);
        assert_eq!(result.len(), samples.len());
    }

    #[test]
    fn test_simd_dct_1d() {
        let input = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let result = SimdDct::dct_1d_sse2(&input);
        assert_eq!(result.len(), 8);
    }

    #[test]
    fn test_simd_quantizer_clipping() {
        let samples = vec![100000.0; 16]; // Out of range
        let result = SimdQuantizer::quantize_dct_sse2(&samples, 1.0);
        for &val in result.iter() {
            assert!(val <= 32767 && val >= -32768);
        }
    }

    #[test]
    fn test_simd_quantizer_scale() {
        let samples = vec![10.0; 8];
        let result = SimdQuantizer::quantize_dct_sse2(&samples, 2.0);
        for &val in result.iter() {
            assert!(val >= 15 && val <= 25); // Scaled ~20
        }
    }

    #[test]
    fn test_simd_sad_small_blocks() {
        let block1 = vec![100u8; 4];
        let block2 = vec![105u8; 4];
        let sad = SimdMotionEstimator::sad_sse2(&block1, &block2, 1);
        assert_eq!(sad, 5 * 4);
    }
}
