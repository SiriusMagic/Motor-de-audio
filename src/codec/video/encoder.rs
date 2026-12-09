//! GOSBIN-Video Encoder
//! Convierte raw video frames en bitstream comprimido MMPT5

use crate::codec::video::{
    dct_forward, quantize, zigzag_scan,
    get_dc_table_luma, get_ac_table_luma,
    BitWriter,
};
use crate::errors::Result;

/// Encoder de video GOSBIN
pub struct GosbinVideoEncoder {
    width: u32,
    height: u32,
    quality: u8,
}

impl GosbinVideoEncoder {
    pub fn new(width: u32, height: u32, quality: u8) -> Self {
        Self {
            width,
            height,
            quality: quality.clamp(1, 10),
        }
    }

    /// Codificar I-Frame (keyframe completo)
    /// Input: YUV420 frame (planar format)
    /// Output: compressed bitstream
    pub fn encode_iframe(&self, yuv_frame: &[u8]) -> Result<Vec<u8>> {
        let mut writer = BitWriter::new();

        // Frame header
        writer.write_bits(0x00, 8); // Frame type: I-Frame
        writer.write_bits(self.quality as u32, 4); // Quality level

        let luma_width = self.width as usize;
        let luma_height = self.height as usize;
        let luma_size = luma_width * luma_height;

        // Separar Y, U, V planos
        let y_plane = &yuv_frame[0..luma_size];
        let u_plane = &yuv_frame[luma_size..luma_size + luma_size / 4];
        let v_plane = &yuv_frame[luma_size + luma_size / 4..];

        // Codificar Y (luminancia)
        self.encode_plane(&mut writer, y_plane, luma_width, luma_height, false)?;

        // Codificar U, V (crominancia) - downsampled 2:1
        let chroma_width = luma_width / 2;
        let chroma_height = luma_height / 2;
        self.encode_plane(&mut writer, u_plane, chroma_width, chroma_height, true)?;
        self.encode_plane(&mut writer, v_plane, chroma_width, chroma_height, true)?;

        Ok(writer.finish())
    }

    /// Codificar P-Frame (predicción desde frame anterior)
    pub fn encode_pframe(&self, raw_frame: &[u8], _reference_frame: &[u8]) -> Result<Vec<u8>> {
        // Placeholder: Fase 2
        // Usar motion estimation + residual encoding
        let mut writer = BitWriter::new();
        writer.write_bits(0x01, 8); // Frame type: P-Frame
        writer.write_bits(self.quality as u32, 4);
        Ok(writer.finish())
    }

    /// Codificar un plano (Y, U, o V)
    fn encode_plane(
        &self,
        writer: &mut BitWriter,
        plane: &[u8],
        width: usize,
        height: usize,
        is_chroma: bool,
    ) -> Result<()> {
        let dc_table = get_dc_table_luma();
        let ac_table = get_ac_table_luma();

        // Procesar en bloques 8x8
        for block_y in (0..height).step_by(8) {
            for block_x in (0..width).step_by(8) {
                self.encode_block(
                    writer,
                    plane,
                    width,
                    block_x,
                    block_y,
                    is_chroma,
                    &dc_table,
                    &ac_table,
                )?;
            }
        }

        Ok(())
    }

    /// Codificar un bloque 8x8
    fn encode_block(
        &self,
        writer: &mut BitWriter,
        plane: &[u8],
        width: usize,
        x: usize,
        y: usize,
        is_chroma: bool,
        dc_table: &crate::codec::video::HuffmanTable,
        ac_table: &crate::codec::video::HuffmanTable,
    ) -> Result<()> {
        // Extraer bloque 8x8
        let mut block = [0i16; 64];
        for by in 0..8 {
            for bx in 0..8 {
                let pixel_x = (x + bx).min(width - 1);
                let pixel_y = (y + by).min(plane.len() / width - 1);
                let pixel_idx = pixel_y * width + pixel_x;
                // Restar 128 para centrar en [-128, 127]
                block[by * 8 + bx] = plane[pixel_idx] as i16 - 128;
            }
        }

        // 1. DCT Forward Transform
        let dct_coeffs = dct_forward(&block);

        // 2. Quantización
        let quantized = quantize(&dct_coeffs, self.quality, is_chroma);

        // 3. Zigzag scan
        let scanned = zigzag_scan(&quantized);

        // 4. Huffman encode
        // DC component
        if let Some((code, len)) = dc_table.encode(scanned[0] as u16) {
            writer.write_bits(code, len);
        }

        // AC components
        let mut run_length = 0;
        for i in 1..64 {
            if scanned[i] == 0 {
                run_length += 1;
                if run_length == 16 {
                    // Máximo run-length es 15, enviar ZRL
                    if let Some((code, len)) = ac_table.encode(0xF0) {
                        writer.write_bits(code, len);
                    }
                    run_length = 0;
                }
            } else {
                // Enviar run-length + magnitude
                while run_length > 0 {
                    let zrl_len = run_length.min(15);
                    let symbol = ((zrl_len << 4) | (scanned[i].abs().min(15) as u8)) as u16;
                    if let Some((code, len)) = ac_table.encode(symbol) {
                        writer.write_bits(code, len);
                    }
                    run_length -= zrl_len;
                }

                // Enviar coeficiente
                let abs_val = scanned[i].abs().min(15) as u16;
                let symbol = abs_val;
                if let Some((code, len)) = ac_table.encode(symbol) {
                    writer.write_bits(code, len);
                }

                // Signo (1 bit)
                let sign_bit = if scanned[i] < 0 { 1 } else { 0 };
                writer.write_bits(sign_bit, 1);
            }
        }

        // EOB (End of Block)
        if let Some((code, len)) = ac_table.encode(0x00) {
            writer.write_bits(code, len);
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encoder_creation() {
        let encoder = GosbinVideoEncoder::new(1920, 1080, 5);
        assert_eq!(encoder.width, 1920);
        assert_eq!(encoder.height, 1080);
        assert_eq!(encoder.quality, 5);
    }

    #[test]
    fn test_quality_clamping() {
        let enc1 = GosbinVideoEncoder::new(1920, 1080, 0);
        assert_eq!(enc1.quality, 1); // Clamped to min

        let enc10 = GosbinVideoEncoder::new(1920, 1080, 15);
        assert_eq!(enc10.quality, 10); // Clamped to max
    }

    #[test]
    fn test_iframe_encoding() {
        let encoder = GosbinVideoEncoder::new(16, 16, 5);

        // Create dummy YUV420 frame (16x16)
        let mut yuv_frame = vec![128u8; 16 * 16 + 8 * 8 + 8 * 8]; // Y + U + V

        // Encode
        let result = encoder.encode_iframe(&yuv_frame);
        assert!(result.is_ok());

        let bitstream = result.unwrap();
        assert!(!bitstream.is_empty());
        assert!(bitstream.len() > 0);
    }
}
