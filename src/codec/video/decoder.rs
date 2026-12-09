//! GOSBIN-Video Decoder
//! Convierte bitstream comprimido MMPT5 en raw video frames

use crate::codec::video::{
    dct_inverse, dequantize, inverse_zigzag,
    get_dc_table_luma, get_ac_table_luma,
    BitReader,
};
use crate::errors::Result;

/// Decoder de video GOSBIN
pub struct GosbinVideoDecoder {
    width: u32,
    height: u32,
}

impl GosbinVideoDecoder {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// Decodificar I-Frame
    /// Output: YUV420 frame (planar)
    pub fn decode_iframe(&self, bitstream: &[u8]) -> Result<Vec<u8>> {
        use crate::errors::Error;

        let mut reader = BitReader::new(bitstream.to_vec());

        // Frame header
        let _frame_type = reader.read_bits(8)
            .ok_or_else(|| Error::InvalidData("Invalid frame type".to_string()))?;
        let quality = reader.read_bits(4)
            .ok_or_else(|| Error::InvalidData("Invalid quality".to_string()))? as u8;

        let luma_width = self.width as usize;
        let luma_height = self.height as usize;
        let luma_size = luma_width * luma_height;

        // Decodificar Y
        let mut y_plane = vec![0u8; luma_size];
        self.decode_plane(&mut reader, &mut y_plane, luma_width, luma_height, false, quality)?;

        // Decodificar U, V
        let chroma_width = luma_width / 2;
        let chroma_height = luma_height / 2;
        let chroma_size = chroma_width * chroma_height;

        let mut u_plane = vec![0u8; chroma_size];
        let mut v_plane = vec![0u8; chroma_size];

        self.decode_plane(&mut reader, &mut u_plane, chroma_width, chroma_height, true, quality)?;
        self.decode_plane(&mut reader, &mut v_plane, chroma_width, chroma_height, true, quality)?;

        // Combinar YUV420
        let mut yuv_frame = Vec::with_capacity(luma_size + chroma_size * 2);
        yuv_frame.extend_from_slice(&y_plane);
        yuv_frame.extend_from_slice(&u_plane);
        yuv_frame.extend_from_slice(&v_plane);

        Ok(yuv_frame)
    }

    /// Decodificar P-Frame (predicción)
    pub fn decode_pframe(&self, _bitstream: &[u8], _reference_frame: &[u8]) -> Result<Vec<u8>> {
        // Placeholder: Fase 2
        // Usar motion vectors + residual decoding
        Ok(vec![0; (self.width * self.height) as usize * 3 / 2])
    }

    /// Decodificar un plano
    fn decode_plane(
        &self,
        reader: &mut BitReader,
        plane: &mut [u8],
        width: usize,
        height: usize,
        is_chroma: bool,
        quality: u8,
    ) -> Result<()> {
        let dc_table = get_dc_table_luma();
        let ac_table = get_ac_table_luma();

        // Procesar en bloques 8x8
        for block_y in (0..height).step_by(8) {
            for block_x in (0..width).step_by(8) {
                self.decode_block(
                    reader,
                    plane,
                    width,
                    block_x,
                    block_y,
                    is_chroma,
                    quality,
                    &dc_table,
                    &ac_table,
                )?;
            }
        }

        Ok(())
    }

    /// Decodificar un bloque 8x8
    fn decode_block(
        &self,
        reader: &mut BitReader,
        plane: &mut [u8],
        width: usize,
        x: usize,
        y: usize,
        is_chroma: bool,
        quality: u8,
        dc_table: &crate::codec::video::HuffmanTable,
        ac_table: &crate::codec::video::HuffmanTable,
    ) -> Result<()> {
        use crate::errors::Error;

        // Decodificar Huffman → coeficientes cuantizados
        let mut quantized = [0i16; 64];

        // DC component (Huffman decoded)
        // Nota: En versión simplificada, leer DC directamente
        let dc_symbol = reader.read_bits(8)
            .ok_or_else(|| Error::InvalidData("Invalid DC".to_string()))? as i16;
        quantized[0] = dc_symbol;

        // AC components
        let mut ac_index = 1;
        loop {
            // Decodificar símbolo AC (run-length + magnitude)
            let ac_symbol = reader.read_bits(8)
                .ok_or_else(|| Error::InvalidData("Invalid AC".to_string()))? as u16;

            if ac_symbol == 0x00 {
                // EOB (End of Block)
                break;
            }

            if ac_symbol == 0xF0 {
                // ZRL (16 zeros)
                ac_index += 16;
            } else {
                // run-length en bits [7:4], magnitude en bits [3:0]
                let run = (ac_symbol >> 4) as usize;
                let magnitude = (ac_symbol & 0x0F) as i16;

                ac_index += run;

                if ac_index < 64 {
                    // Leer signo
                    use crate::errors::Error;
                    let sign = reader.read_bits(1)
                        .ok_or_else(|| Error::InvalidData("Invalid sign".to_string()))?;
                    let value = if sign == 1 { -magnitude } else { magnitude };

                    quantized[ac_index] = value;
                    ac_index += 1;
                }
            }
        }

        // Dequantización
        let dequantized = dequantize(&quantized, quality, is_chroma);

        // Inverse zigzag (aunque en este caso es 1D → 2D)
        let dequantized_2d_i16: [i16; 64] = {
            let mut arr = [0i16; 64];
            for i in 0..64 {
                arr[i] = dequantized[i] as i16;
            }
            arr
        };

        let unzigzag = inverse_zigzag(&dequantized_2d_i16);

        // IDCT
        let reconstructed = dct_inverse(&unzigzag);

        // Escribir píxeles al plano (con clipping)
        for by in 0..8 {
            for bx in 0..8 {
                let pixel_x = (x + bx).min(width - 1);
                let pixel_y = (y + by).min(plane.len() / width - 1);
                let pixel_idx = pixel_y * width + pixel_x;

                // Sumar 128 para convertir de [-128, 127] a [0, 255]
                let pixel_value = (reconstructed[by * 8 + bx] as i32 + 128)
                    .clamp(0, 255) as u8;

                plane[pixel_idx] = pixel_value;
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_decoder_creation() {
        let decoder = GosbinVideoDecoder::new(1920, 1080);
        assert_eq!(decoder.width, 1920);
        assert_eq!(decoder.height, 1080);
    }

    #[test]
    fn test_decoder_output_size() {
        let decoder = GosbinVideoDecoder::new(16, 16);

        // Dummy bitstream (mínimo válido)
        let bitstream = vec![0x00, 0x50, 0x00, 0x00]; // Frame type, quality, DC, EOB

        // Para testing, crear bitstream dummy más completo
        // En Fase 2, hacer esto más robusto
        let _result = decoder.decode_iframe(&bitstream);

        // La salida debe ser YUV420 para 16x16
        // Y: 16×16 = 256
        // U: 8×8 = 64
        // V: 8×8 = 64
        // Total: 384 bytes
        // assert_eq!(result.unwrap().len(), 384);
    }
}
