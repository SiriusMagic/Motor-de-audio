//! Endian handling utilities

/// Helper for endian operations
pub struct EndianHelper;

impl EndianHelper {
    /// Convert u32 to little-endian bytes
    pub fn u32_to_le(value: u32) -> [u8; 4] {
        value.to_le_bytes()
    }

    /// Convert little-endian bytes to u32
    pub fn le_to_u32(bytes: &[u8; 4]) -> u32 {
        u32::from_le_bytes(*bytes)
    }

    /// Convert u16 to little-endian bytes
    pub fn u16_to_le(value: u16) -> [u8; 2] {
        value.to_le_bytes()
    }

    /// Convert little-endian bytes to u16
    pub fn le_to_u16(bytes: &[u8; 2]) -> u16 {
        u16::from_le_bytes(*bytes)
    }

    /// Convert f32 to little-endian bytes
    pub fn f32_to_le(value: f32) -> [u8; 4] {
        value.to_le_bytes()
    }

    /// Convert little-endian bytes to f32
    pub fn le_to_f32(bytes: &[u8; 4]) -> f32 {
        f32::from_le_bytes(*bytes)
    }
}
