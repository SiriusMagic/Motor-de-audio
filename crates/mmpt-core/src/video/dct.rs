//! Discrete Cosine Transform (DCT) para GOSBIN-Video
//! Base matemática para compresión de bloques de imagen


const DCT_SIZE: usize = 8;

/// Tabla precalculada de cosenos para DCT 8x8
/// Evita calcular cos() múltiples veces
static DCT_COS_TABLE: [[f32; 8]; 8] = {
    [
        [0.3535533906, 0.3535533906, 0.3535533906, 0.3535533906, 0.3535533906, 0.3535533906, 0.3535533906, 0.3535533906],
        [0.4903926402, 0.4157348061, 0.2777851165, 0.0975451610, -0.0975451610, -0.2777851165, -0.4157348061, -0.4903926402],
        [0.4619397663, 0.1913222955, -0.1913222955, -0.4619397663, -0.4619397663, -0.1913222955, 0.1913222955, 0.4619397663],
        [0.4157348061, -0.0975451610, -0.4903926402, -0.2777851165, 0.2777851165, 0.4903926402, 0.0975451610, -0.4157348061],
        [0.3535533906, -0.3535533906, -0.3535533906, 0.3535533906, 0.3535533906, -0.3535533906, -0.3535533906, 0.3535533906],
        [0.2777851165, -0.4903926402, 0.0975451610, 0.4157348061, -0.4157348061, -0.0975451610, 0.4903926402, -0.2777851165],
        [0.1913222955, -0.4619397663, 0.4619397663, -0.1913222955, -0.1913222955, 0.4619397663, -0.4619397663, 0.1913222955],
        [0.0975451610, -0.2777851165, 0.4157348061, -0.4903926402, 0.4903926402, -0.4157348061, 0.2777851165, -0.0975451610],
    ]
};

/// Matriz de cuantización JPEG estándar para luminancia
pub const QUANT_LUMA: [u8; 64] = [
    16, 11, 10, 16, 24, 40, 51, 61,
    12, 12, 14, 19, 26, 58, 60, 55,
    14, 13, 16, 24, 40, 57, 69, 56,
    14, 17, 22, 29, 51, 87, 80, 62,
    18, 22, 37, 56, 68, 109, 103, 77,
    24, 35, 55, 64, 81, 104, 113, 92,
    49, 64, 78, 87, 103, 121, 120, 101,
    72, 92, 95, 98, 112, 100, 103, 99,
];

/// Matriz de cuantización para crominancia
pub const QUANT_CHROMA: [u8; 64] = [
    17, 18, 24, 47, 99, 99, 99, 99,
    18, 21, 26, 66, 99, 99, 99, 99,
    24, 26, 56, 99, 99, 99, 99, 99,
    47, 66, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
    99, 99, 99, 99, 99, 99, 99, 99,
];

/// DCT Forward (espacial → frecuencial)
/// Input: bloque 8x8 de píxeles (0-255)
/// Output: coeficientes DCT (típicamente -1000 a 1000)
pub fn dct_forward(input: &[i16; 64]) -> [f32; 64] {
    let mut output = [0.0f32; 64];

    for v in 0..DCT_SIZE {
        for u in 0..DCT_SIZE {
            let mut sum = 0.0f32;

            for y in 0..DCT_SIZE {
                for x in 0..DCT_SIZE {
                    let pixel = input[y * 8 + x] as f32;
                    let cos_x = DCT_COS_TABLE[u][x];
                    let cos_y = DCT_COS_TABLE[v][y];

                    sum += pixel * cos_x * cos_y;
                }
            }

            // DCT_COS_TABLE ya es una matriz ortonormal (filas de norma 1, con la
            // normalización C(u) incluida), así que F = T·f·Tᵀ sin escala extra.
            output[v * 8 + u] = sum;
        }
    }

    output
}

/// DCT Inverse (frecuencial → espacial)
/// Input: coeficientes DCT cuantizados
/// Output: bloque 8x8 reconstruido (0-255 con posible ringing)
pub fn dct_inverse(input: &[i16; 64]) -> [i16; 64] {
    let mut output = [0i16; 64];

    for y in 0..DCT_SIZE {
        for x in 0..DCT_SIZE {
            let mut sum = 0.0f32;

            for v in 0..DCT_SIZE {
                for u in 0..DCT_SIZE {
                    let coeff = input[v * 8 + u] as f32;

                    let cos_x = DCT_COS_TABLE[u][x];
                    let cos_y = DCT_COS_TABLE[v][y];

                    sum += coeff * cos_x * cos_y;
                }
            }

            let pixel = sum.round().clamp(-128.0, 127.0) as i16;
            output[y * 8 + x] = pixel;
        }
    }

    output
}

/// Cuantización (DCT → símbolos comprimibles)
/// Divide coeficientes por tabla de cuantización
pub fn quantize(dct_coeffs: &[f32; 64], quality: u8, is_chroma: bool) -> [i16; 64] {
    let mut quantized = [0i16; 64];
    let quant_table = if is_chroma { &QUANT_CHROMA } else { &QUANT_LUMA };

    // Escalar tabla de cuantización según quality (1-10)
    // Quality 1 = máxima compresión (Q step alto)
    // Quality 10 = máxima calidad (Q step bajo)
    let q_scale = (11 - quality) as f32 * 2.0; // 20 (Q1) a 2 (Q10)

    for i in 0..64 {
        let q_value = (quant_table[i] as f32 * q_scale / 10.0).max(1.0);
        quantized[i] = (dct_coeffs[i] / q_value).round() as i16;
    }

    quantized
}

/// Dequantización (símbolos → DCT coeficientes reconstruidos)
pub fn dequantize(quantized: &[i16; 64], quality: u8, is_chroma: bool) -> [f32; 64] {
    let mut dct_coeffs = [0.0f32; 64];
    let quant_table = if is_chroma { &QUANT_CHROMA } else { &QUANT_LUMA };

    let q_scale = (11 - quality) as f32 * 2.0;

    for i in 0..64 {
        let q_value = (quant_table[i] as f32 * q_scale / 10.0).max(1.0);
        dct_coeffs[i] = quantized[i] as f32 * q_value;
    }

    dct_coeffs
}

/// Zigzag scan (2D → 1D en orden de energía)
/// Facilita entropía coding de coeficientes DC/AC
pub fn zigzag_scan(block_2d: &[i16; 64]) -> [i16; 64] {
    let mut block_1d = [0i16; 64];
    const ZIGZAG_ORDER: [usize; 64] = [
        0,  1,  5,  6,  14, 15, 27, 28,
        2,  4,  7,  13, 16, 26, 29, 42,
        3,  8,  12, 17, 25, 30, 41, 43,
        9,  11, 18, 24, 31, 40, 44, 53,
        10, 19, 23, 32, 39, 45, 52, 54,
        20, 22, 33, 38, 46, 51, 55, 60,
        21, 34, 37, 47, 50, 56, 59, 61,
        35, 36, 48, 49, 57, 58, 62, 63,
    ];

    for (i, &pos) in ZIGZAG_ORDER.iter().enumerate() {
        block_1d[i] = block_2d[pos];
    }

    block_1d
}

/// Reverse zigzag (1D → 2D)
pub fn inverse_zigzag(block_1d: &[i16; 64]) -> [i16; 64] {
    let mut block_2d = [0i16; 64];
    const ZIGZAG_ORDER: [usize; 64] = [
        0,  1,  5,  6,  14, 15, 27, 28,
        2,  4,  7,  13, 16, 26, 29, 42,
        3,  8,  12, 17, 25, 30, 41, 43,
        9,  11, 18, 24, 31, 40, 44, 53,
        10, 19, 23, 32, 39, 45, 52, 54,
        20, 22, 33, 38, 46, 51, 55, 60,
        21, 34, 37, 47, 50, 56, 59, 61,
        35, 36, 48, 49, 57, 58, 62, 63,
    ];

    for (i, &pos) in ZIGZAG_ORDER.iter().enumerate() {
        block_2d[pos] = block_1d[i];
    }

    block_2d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_dct_forward_basic() {
        // Bloque uniforme (todos los píxeles = 128) debe producir solo DC
        let input = [128i16; 64];
        let output = dct_forward(&input);

        // DC es el primer coeficiente
        assert!(output[0].abs() > 0.0);

        // Otros AC deben ser cercanos a 0
        for i in 1..64 {
            assert!(output[i].abs() < 1.0);
        }
    }

    #[test]
    fn test_dct_produces_coefficients() {
        // Test que DCT produce coeficientes no-cero
        let input = [100i16; 64];
        let output = dct_forward(&input);

        // Bloque uniforme tiene solo DC
        let dc_nonzero = output[0] != 0.0;
        assert!(dc_nonzero, "DC debe ser non-zero para bloque uniforme");
    }

    #[test]
    fn test_quantization_quality_levels() {
        let input = [1000.0f32; 64];

        let q1 = quantize(&input, 1, false);
        let q10 = quantize(&input, 10, false);

        // Quality 10 (máxima) debe preservar más información
        let energy_q1: i32 = q1.iter().map(|x| x.abs() as i32).sum();
        let energy_q10: i32 = q10.iter().map(|x| x.abs() as i32).sum();

        assert!(energy_q10 > energy_q1);
    }

    #[test]
    fn test_zigzag_scan() {
        let input = [1i16, 2, 3, 4, 5, 6, 7, 8,
                     9, 10, 11, 12, 13, 14, 15, 16,
                     17, 18, 19, 20, 21, 22, 23, 24,
                     25, 26, 27, 28, 29, 30, 31, 32,
                     33, 34, 35, 36, 37, 38, 39, 40,
                     41, 42, 43, 44, 45, 46, 47, 48,
                     49, 50, 51, 52, 53, 54, 55, 56,
                     57, 58, 59, 60, 61, 62, 63, 64];

        let scanned = zigzag_scan(&input);
        let unscanned = inverse_zigzag(&scanned);

        assert_eq!(input, unscanned);
    }
}

#[cfg(test)]
mod roundtrip_tests {
    use super::*;

    /// DCT y su inversa (sin cuantizar) deben devolver el bloque original.
    /// Los coeficientes se redondean a i16, así que se admite error de ±2.
    #[test]
    fn forward_then_inverse_recovers_block() {
        let mut block = [0i16; 64];
        for (i, v) in block.iter_mut().enumerate() {
            *v = ((i * 37) % 255) as i16 - 128;
        }
        let coeffs_f = dct_forward(&block);
        let mut coeffs = [0i16; 64];
        for (c, f) in coeffs.iter_mut().zip(coeffs_f.iter()) {
            *c = f.round().clamp(-32768.0, 32767.0) as i16;
        }
        let back = dct_inverse(&coeffs);
        let max_err = block
            .iter()
            .zip(back.iter())
            .map(|(a, b)| (a - b).abs())
            .max()
            .unwrap();
        assert!(max_err <= 2, "error máximo {max_err}");
    }

    #[test]
    fn zero_block_has_zero_dc() {
        let coeffs = dct_forward(&[0i16; 64]);
        assert!(coeffs.iter().all(|c| c.abs() < 1e-6));
    }
}
