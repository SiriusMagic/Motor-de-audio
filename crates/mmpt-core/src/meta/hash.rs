//! Bloque `HASH` (no crítico): huella del audio decodificado.
//!
//! Disposición: algoritmo (1 byte: 1 = MD5) · digest (16 bytes). El MD5 se calcula sobre las muestras
//! en orden intercalado, cada una en little endian con `bits/8` bytes (16 bits → 2, 24 bits → 3).
//! Implementación propia de RFC 1321.

use super::{MetaError, Reader, Result};
use crate::gosbi::Pcm;

pub const ALGORITMO_MD5: u8 = 1;

const S: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14,
    20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10, 15, 21, 6,
    10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

/// Constantes K de RFC 1321: parte entera de 2^32 · |sen(i + 1)|, calculadas en tiempo de ejecución.
fn constantes() -> [u32; 64] {
    let mut k = [0u32; 64];
    for (i, v) in k.iter_mut().enumerate() {
        *v = (((i as f64) + 1.0).sin().abs() * 4_294_967_296.0) as u32;
    }
    k
}

pub fn md5(data: &[u8]) -> [u8; 16] {
    let k = constantes();
    let (mut a0, mut b0, mut c0, mut d0) = (0x6745_2301u32, 0xefcd_ab89u32, 0x98ba_dcfeu32, 0x1032_5476u32);

    let mut msg = data.to_vec();
    let bits_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits_len.to_le_bytes());

    for bloque in msg.chunks_exact(64) {
        let m: Vec<u32> = bloque
            .chunks_exact(4)
            .map(|w| u32::from_le_bytes([w[0], w[1], w[2], w[3]]))
            .collect();
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(k[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..].copy_from_slice(&d0.to_le_bytes());
    out
}

/// Huella MD5 del PCM tal como se describe arriba.
pub fn pcm_md5(pcm: &Pcm) -> [u8; 16] {
    let bytes_por_muestra = (pcm.bits as usize).div_ceil(8).clamp(1, 4);
    let mut buf = Vec::with_capacity(pcm.samples.len() * bytes_por_muestra);
    for &s in &pcm.samples {
        buf.extend_from_slice(&s.to_le_bytes()[..bytes_por_muestra]);
    }
    md5(&buf)
}

pub fn encode(pcm: &Pcm) -> Vec<u8> {
    let mut out = vec![ALGORITMO_MD5];
    out.extend_from_slice(&pcm_md5(pcm));
    out
}

pub fn decode(data: &[u8]) -> Result<[u8; 16]> {
    if data.len() != 17 {
        return Err(MetaError::Bad("longitud de HASH"));
    }
    let mut r = Reader::new(data);
    if r.u8()? != ALGORITMO_MD5 {
        return Err(MetaError::Bad("algoritmo de HASH desconocido"));
    }
    let d = r.take(16)?;
    let mut out = [0u8; 16];
    out.copy_from_slice(d);
    Ok(out)
}
