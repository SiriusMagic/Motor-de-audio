//! Formato **GSBI** (Gosbi): audio sin pérdida propio, con cabecera fija y bloques de [`FRAME`] muestras.
//!
//! Cada bloque elige, por canal, entre guardar las muestras tal cual o predecirlas con un filtro lineal
//! (hasta orden 32) y codificar el error con Rice por particiones; en estéreo también elige la mejor
//! combinación de canales (izquierda/derecha, mitad/lado). Es sin pérdida: lo que entra, sale igual.
//!
//! Cabecera (20 bytes, little endian): `GSBI` · versión · canales · bits · reservado · tasa (u32) · muestras por canal (u64).

pub mod bits;
mod subframe;

use bits::{BitReader, BitWriter};

pub const MAGIC: &[u8; 4] = b"GSBI";
pub const VERSION: u8 = 1;
/// Muestras por canal en cada bloque.
pub const FRAME: usize = 4096;
const HEADER_LEN: usize = 20;
const MAX_CHANNELS: u8 = 8;
/// Órdenes de predicción que se prueban (las que mejor relación dan).
const ORDERS: &[usize] = &[1, 2, 4, 6, 8, 12, 16, 20, 24, 32];
/// Orden rápido para elegir la combinación de canales estéreo.
const STEREO_PROBE_ORDER: &[usize] = &[8];

/// Errores de codificar o decodificar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GsbError {
    BadHeader,
    Truncated,
    Corrupt(&'static str),
    Unsupported(&'static str),
}

impl std::fmt::Display for GsbError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GsbError::BadHeader => write!(f, "no es un archivo GSBI"),
            GsbError::Truncated => write!(f, "el archivo está cortado"),
            GsbError::Corrupt(m) => write!(f, "archivo dañado: {m}"),
            GsbError::Unsupported(m) => write!(f, "no soportado: {m}"),
        }
    }
}

/// Audio entrelazado (L, R, L, R…) con sus datos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pcm {
    pub sample_rate: u32,
    pub channels: u8,
    /// 16 o 24 bits por muestra.
    pub bits: u8,
    pub samples: Vec<i32>,
}

/// `true` si los bytes empiezan por la cabecera GSBI.
pub fn is_gosbi(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER_LEN && &bytes[..4] == MAGIC
}

/// Posiciones de inicio de cada bloque: (muestra de inicio, bit de inicio).
pub type BlockIndex = Vec<(u64, u64)>;

/// Codifica sin pérdida.
pub fn encode(pcm: &Pcm) -> Result<Vec<u8>, GsbError> {
    encode_indexed(pcm).map(|(bytes, _)| bytes)
}

/// Codifica sin pérdida y devuelve, además, la posición de inicio de cada bloque de
/// [`FRAME`] muestras: `(muestra de inicio, desplazamiento en bits desde el primer byte de datos)`.
///
/// Cada bloque se decodifica sin historial de los anteriores, así que se puede empezar en
/// cualquiera de ellos (para saltar en el tiempo).
pub fn encode_indexed(pcm: &Pcm) -> Result<(Vec<u8>, BlockIndex), GsbError> {
    if pcm.channels == 0 || pcm.channels > MAX_CHANNELS {
        return Err(GsbError::Unsupported("número de canales"));
    }
    if pcm.bits != 16 && pcm.bits != 24 {
        return Err(GsbError::Unsupported("bits por muestra (solo 16 o 24)"));
    }
    if pcm.sample_rate == 0 {
        return Err(GsbError::Unsupported("tasa de muestreo cero"));
    }
    let ch = pcm.channels as usize;
    if !pcm.samples.len().is_multiple_of(ch) {
        return Err(GsbError::Unsupported("muestras sobrantes"));
    }
    let limit = 1i64 << (pcm.bits - 1);
    if pcm.samples.iter().any(|&s| (s as i64) < -limit || (s as i64) >= limit) {
        return Err(GsbError::Unsupported("muestra fuera de rango"));
    }
    let frames = pcm.samples.len() / ch;

    let mut out = Vec::with_capacity(HEADER_LEN + pcm.samples.len());
    out.extend_from_slice(MAGIC);
    out.push(VERSION);
    out.push(pcm.channels);
    out.push(pcm.bits);
    out.push(0);
    out.extend_from_slice(&pcm.sample_rate.to_le_bytes());
    out.extend_from_slice(&(frames as u64).to_le_bytes());

    // Cada bloque no depende de los demás: se codifican a la vez, uno por núcleo, y se unen en orden. El resultado
    // es idéntico, bit a bit, al de codificarlos uno tras otro.
    let starts: Vec<usize> = (0..frames).step_by(FRAME).collect();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get()).clamp(1, MAX_THREADS);
    encode_blocks(pcm, out, &starts, frames, ch, threads)
}

/// Codifica los bloques que empiezan en `starts` con `threads` hilos y los une tras `out` (la cabecera).
fn encode_blocks(pcm: &Pcm, mut out: Vec<u8>, starts: &[usize], frames: usize, ch: usize, threads: usize)
    -> Result<(Vec<u8>, BlockIndex), GsbError> {
    let threads = threads.clamp(1, starts.len().max(1));
    let per_thread = starts.len().div_ceil(threads).max(1);
    let encoded: Vec<(Vec<u8>, u64)> = std::thread::scope(|scope| {
        let workers: Vec<_> = starts
            .chunks(per_thread)
            .map(|group| scope.spawn(move || group.iter().map(|&start| encode_block(pcm, start, frames, ch)).collect::<Vec<_>>()))
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });

    let mut w = BitWriter::new();
    let mut index = Vec::with_capacity(starts.len());
    for (&start, (bytes, bits)) in starts.iter().zip(&encoded) {
        index.push((start as u64, w.bit_len()));
        w.append(bytes, *bits);
    }
    out.extend_from_slice(&w.finish());
    Ok((out, index))
}

/// Hilos como mucho al codificar (los teléfonos tienen hasta 8 núcleos; más no ayuda y gasta memoria).
const MAX_THREADS: usize = 8;

/// Codifica el bloque que empieza en el fotograma `start`; devuelve sus bytes y cuántos bits son válidos.
fn encode_block(pcm: &Pcm, start: usize, frames: usize, ch: usize) -> (Vec<u8>, u64) {
    let bits = pcm.bits as u32;
    let len = FRAME.min(frames - start);
    let block: Vec<Vec<i64>> = (0..ch)
        .map(|c| (0..len).map(|i| pcm.samples[(start + i) * ch + c] as i64).collect())
        .collect();
    let mut w = BitWriter::new();
    if ch == 2 {
        encode_stereo_block(&mut w, &block[0], &block[1], bits);
    } else {
        for chan in &block {
            let plan = subframe::plan(chan, bits, ORDERS);
            subframe::write(&mut w, chan, bits, &plan);
        }
    }
    let used = w.bit_len();
    (w.finish(), used)
}

/// Estéreo: elige entre L/R, L/S, S/R y M/S (la que menos bits cuesta) y codifica los dos canales.
fn encode_stereo_block(w: &mut BitWriter, left: &[i64], right: &[i64], bits: u32) {
    let side: Vec<i64> = left.iter().zip(right).map(|(l, r)| l - r).collect();
    let mid: Vec<i64> = left.iter().zip(right).map(|(l, r)| (l + r) >> 1).collect();
    let candidates: [(u64, &[i64], u32, &[i64], u32); 4] = [
        (0, left, bits, right, bits),
        (1, left, bits, &side, bits + 1),
        (2, &side, bits + 1, right, bits),
        (3, &mid, bits, &side, bits + 1),
    ];
    // Cada canal (izquierda, derecha, lado, mitad) se prueba una sola vez, aunque salga en varias combinaciones.
    let probe = |x: &[i64], bps: u32| subframe::plan(x, bps, STEREO_PROBE_ORDER).bits;
    let (pl, pr, ps, pm) = (probe(left, bits), probe(right, bits), probe(&side, bits + 1), probe(&mid, bits));
    let costs = [pl + pr, pl + ps, ps + pr, pm + ps];
    let mut best = (u64::MAX, 0usize);
    for (i, &cost) in costs.iter().enumerate() {
        if cost < best.0 {
            best = (cost, i);
        }
    }
    let (mode, a, abps, b, bbps) = candidates[best.1];
    w.put(mode, 2);
    let pa = subframe::plan(a, abps, ORDERS);
    subframe::write(w, a, abps, &pa);
    let pb = subframe::plan(b, bbps, ORDERS);
    subframe::write(w, b, bbps, &pb);
}

/// Cabecera de un flujo GSBI, validada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stream {
    pub sample_rate: u32,
    pub channels: u8,
    pub bits: u8,
    /// Fotogramas totales (muestras por canal).
    pub frames: u64,
}

/// Lee y valida la cabecera GSBI (los primeros [`HEADER_LEN`] bytes del flujo).
pub fn stream_header(bytes: &[u8]) -> Result<Stream, GsbError> {
    if !is_gosbi(bytes) {
        return Err(GsbError::BadHeader);
    }
    if bytes[4] != VERSION {
        return Err(GsbError::Unsupported("versión de GSBI"));
    }
    let channels = bytes[5];
    let bits = bytes[6];
    if channels == 0 || channels > MAX_CHANNELS {
        return Err(GsbError::Corrupt("canales"));
    }
    if bits != 16 && bits != 24 {
        return Err(GsbError::Corrupt("bits por muestra"));
    }
    let sample_rate = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let frames = u64::from_le_bytes(bytes[12..20].try_into().map_err(|_| GsbError::Truncated)?);
    Ok(Stream { sample_rate, channels, bits, frames })
}

/// Lee un bloque de `len` fotogramas (todos los canales) desde `r`.
fn read_block(r: &mut BitReader, ch: usize, len: usize, bps: u32) -> Result<Vec<Vec<i64>>, GsbError> {
    if ch == 2 {
        decode_stereo_block(r, len, bps)
    } else {
        (0..ch).map(|_| subframe::read(r, len, bps)).collect()
    }
}

/// Decodifica un archivo GSBI completo.
pub fn decode(bytes: &[u8]) -> Result<Pcm, GsbError> {
    let st = stream_header(bytes)?;
    let (sample_rate, channels, bits, frames) = (st.sample_rate, st.channels, st.bits, st.frames);
    let ch = channels as usize;
    let total = (frames as usize).checked_mul(ch).ok_or(GsbError::Corrupt("tamaño"))?;
    if total > (1 << 31) {
        return Err(GsbError::Unsupported("archivo demasiado grande"));
    }

    let bps = bits as u32;
    let mut r = BitReader::new(&bytes[HEADER_LEN..]);
    // No se reserva `total` de antemano: la cabecera puede declarar 2^31 muestras
    // con datos que no existen (ver fuzz_gosbi). La memoria crece solo con los
    // bloques que de verdad se decodifican; si el flujo se acaba, es error.
    let mut samples: Vec<i32> = Vec::new();
    let mut done = 0usize;
    while done < frames as usize {
        let len = FRAME.min(frames as usize - done);
        let block = read_block(&mut r, ch, len, bps)?;
        samples.reserve(len * ch);
        for i in 0..len {
            for chan in block.iter() {
                samples.push(chan[i] as i32);
            }
        }
        done += len;
    }
    debug_assert_eq!(samples.len(), total);
    Ok(Pcm { sample_rate, channels, bits, samples })
}

/// Decodifica un solo bloque (hasta [`FRAME`] fotogramas) que empieza en el bit `first_bit` (0..8)
/// de `bytes`. `bytes` debe empezar en el byte que contiene el inicio del bloque, según el índice
/// de [`encode_indexed`] (o la tabla SEEK). Devuelve las muestras entrelazadas.
pub fn decode_block(bytes: &[u8], first_bit: u32, st: &Stream, len: usize) -> Result<Vec<i32>, GsbError> {
    if first_bit >= 8 || len == 0 || len > FRAME {
        return Err(GsbError::Unsupported("bloque fuera de rango"));
    }
    let ch = st.channels as usize;
    let mut r = BitReader::new(bytes);
    r.get(first_bit)?;
    let block = read_block(&mut r, ch, len, st.bits as u32)?;
    let mut out = Vec::with_capacity(len * ch);
    for i in 0..len {
        for chan in block.iter() {
            out.push(chan[i] as i32);
        }
    }
    Ok(out)
}

fn decode_stereo_block(r: &mut BitReader, len: usize, bits: u32) -> Result<Vec<Vec<i64>>, GsbError> {
    let mode = r.get(2)?;
    let (abps, bbps) = match mode {
        0 => (bits, bits),
        1 | 3 => (bits, bits + 1),
        _ => (bits + 1, bits),
    };
    let a = subframe::read(r, len, abps)?;
    let b = subframe::read(r, len, bbps)?;
    let (left, right) = match mode {
        0 => (a, b),
        1 => {
            let right = a.iter().zip(&b).map(|(l, s)| l - s).collect();
            (a, right)
        }
        2 => {
            let left: Vec<i64> = a.iter().zip(&b).map(|(s, r)| s + r).collect();
            (left, b)
        }
        _ => {
            let left = a.iter().zip(&b).map(|(m, s)| {
                let mid = (m << 1) | (s & 1);
                (mid + s) >> 1
            });
            let right = a.iter().zip(&b).map(|(m, s)| {
                let mid = (m << 1) | (s & 1);
                (mid - s) >> 1
            });
            (left.collect(), right.collect())
        }
    };
    Ok(vec![left, right])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(frames: usize, channels: usize, bits: u8) -> Pcm {
        let peak = ((1i64 << (bits - 1)) - 1) as f64;
        let mut samples = Vec::with_capacity(frames * channels);
        for i in 0..frames {
            let t = i as f64 / 44_100.0;
            for c in 0..channels {
                let v = (t * (330.0 + 110.0 * c as f64) * std::f64::consts::TAU).sin() * 0.7 * peak;
                samples.push(v.round() as i32);
            }
        }
        Pcm { sample_rate: 44_100, channels: channels as u8, bits, samples }
    }

    /// Ruido determinista (generador congruencial) en el rango del formato.
    fn noise(frames: usize, channels: usize, bits: u8, seed: u64) -> Pcm {
        let half = 1i64 << (bits - 1);
        let mut s = seed;
        let samples = (0..frames * channels)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((s >> 33) as i64 % (2 * half) - half) as i32
            })
            .collect();
        Pcm { sample_rate: 48_000, channels: channels as u8, bits, samples }
    }

    fn round_trip(pcm: &Pcm) -> Vec<u8> {
        let bytes = encode(pcm).unwrap();
        let back = decode(&bytes).unwrap();
        assert_eq!(&back, pcm, "el ida y vuelta no es exacto");
        bytes
    }

    #[test]
    fn mono_16_sine_is_exact_and_compresses() {
        let pcm = sine(44_100, 1, 16);
        let bytes = round_trip(&pcm);
        assert!(bytes.len() * 3 < pcm.samples.len() * 2, "{} bytes", bytes.len());
    }

    #[test]
    fn stereo_16_sine_is_exact_and_compresses() {
        let pcm = sine(20_000, 2, 16);
        let bytes = round_trip(&pcm);
        assert!(bytes.len() * 3 < pcm.samples.len() * 2, "{} bytes", bytes.len());
    }

    #[test]
    fn stereo_24_noise_is_exact() {
        round_trip(&noise(9_001, 2, 24, 7));
    }

    #[test]
    fn mono_16_noise_is_exact_even_if_it_does_not_shrink() {
        round_trip(&noise(5_000, 1, 16, 99));
    }

    #[test]
    fn edge_lengths_are_exact() {
        for frames in [0usize, 1, 2, 3, 31, 33, 4095, 4096, 4097, 8193] {
            round_trip(&sine(frames, 2, 16));
            round_trip(&sine(frames, 1, 24));
        }
    }

    #[test]
    fn silence_and_full_scale_are_exact() {
        round_trip(&Pcm { sample_rate: 44_100, channels: 2, bits: 16, samples: vec![0; 10_000] });
        let square: Vec<i32> = (0..10_000).map(|i| if (i / 50) % 2 == 0 { 32_767 } else { -32_768 }).collect();
        round_trip(&Pcm { sample_rate: 44_100, channels: 1, bits: 16, samples: square });
        let edge = vec![-8_388_608, 8_388_607, -8_388_608, 8_388_607];
        round_trip(&Pcm { sample_rate: 44_100, channels: 1, bits: 24, samples: edge });
    }

    #[test]
    fn three_channels_are_exact() {
        round_trip(&noise(3_000, 3, 16, 5));
    }

    #[test]
    fn invalid_input_is_refused_on_encode() {
        let bad_bits = Pcm { sample_rate: 44_100, channels: 1, bits: 8, samples: vec![0] };
        assert!(encode(&bad_bits).is_err());
        let range = Pcm { sample_rate: 44_100, channels: 1, bits: 16, samples: vec![40_000] };
        assert!(encode(&range).is_err());
        let odd = Pcm { sample_rate: 44_100, channels: 2, bits: 16, samples: vec![1, 2, 3] };
        assert!(encode(&odd).is_err());
    }

    #[test]
    fn wrong_or_truncated_files_are_errors_not_panics() {
        assert_eq!(decode(b"nada de esto es audio"), Err(GsbError::BadHeader));
        let bytes = encode(&sine(10_000, 2, 16)).unwrap();
        for cut in [HEADER_LEN, HEADER_LEN + 3, bytes.len() / 2, bytes.len() - 1] {
            let _ = decode(&bytes[..cut]);
        }
        assert!(decode(&bytes[..bytes.len() / 2]).is_err());
    }

    #[test]
    fn corrupted_bytes_never_panic() {
        let bytes = encode(&noise(3_000, 2, 16, 3)).unwrap();
        let mut s = 12345u64;
        for _ in 0..300 {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
            let mut copy = bytes.clone();
            let at = HEADER_LEN + (s >> 20) as usize % (copy.len() - HEADER_LEN);
            copy[at] ^= 1 << ((s >> 8) % 8);
            let _ = decode(&copy);
        }
    }

    #[test]
    fn el_resultado_no_depende_de_los_hilos() {
        // Varios bloques, con uno final corto, en estéreo, mono y tres canales.
        for pcm in [noise(5 * FRAME + 123, 2, 16, 3), sine(3 * FRAME + 7, 1, 24), noise(2 * FRAME + 1, 3, 16, 9)] {
            let frames = pcm.samples.len() / pcm.channels as usize;
            let starts: Vec<usize> = (0..frames).step_by(FRAME).collect();
            let header = encode(&pcm).unwrap()[..HEADER_LEN].to_vec();
            let one = encode_blocks(&pcm, header.clone(), &starts, frames, pcm.channels as usize, 1).unwrap();
            for threads in [2, 3, 8, 64] {
                let many = encode_blocks(&pcm, header.clone(), &starts, frames, pcm.channels as usize, threads).unwrap();
                assert_eq!(one, many, "{threads} hilos");
            }
            assert_eq!(one, encode_indexed(&pcm).unwrap());
            assert_eq!(decode(&one.0).unwrap(), pcm);
        }
    }
}

#[cfg(test)]
mod huge_header_tests {
    use super::*;

    /// Regresión (fuzz_gosbi): una cabecera que declara millones de frames con
    /// un flujo corto debe dar error enseguida, sin reservar memoria por lo declarado.
    #[test]
    fn declared_frames_beyond_stream_are_an_error_not_an_allocation() {
        let pcm = Pcm { sample_rate: 44_100, channels: 2, bits: 16, samples: vec![1, 2, 3, 4] };
        let mut bytes = encode(&pcm).unwrap();
        bytes[12..20].copy_from_slice(&(1u64 << 30).to_le_bytes());
        assert!(decode(&bytes).is_err());
    }
}

#[cfg(test)]
mod bloques {
    use super::*;

    /// Señal de prueba: senoide con un poco de ruido determinista, en `bits` bits y `ch` canales.
    fn senal(frames: usize, ch: usize, bits: u8) -> Pcm {
        let half = 1i64 << (bits - 1);
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let mut samples = Vec::with_capacity(frames * ch);
        for i in 0..frames {
            for c in 0..ch {
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let ruido = ((seed >> 40) as i64 % 64) - 32;
                let onda = ((i as f64 * 0.01 * (c + 1) as f64).sin() * (half as f64 * 0.6)) as i64;
                samples.push((onda + ruido).clamp(-half, half - 1) as i32);
            }
        }
        Pcm { sample_rate: 44_100, channels: ch as u8, bits, samples }
    }

    /// Decodifica cada bloque a partir de su posición del índice y compara con el original.
    #[test]
    fn cada_bloque_suelto_es_igual_que_su_parte_del_archivo() {
        for (frames, ch, bits) in [(FRAME * 2 + 777, 2usize, 16u8), (FRAME + 5, 1, 24), (FRAME * 3 - 1, 3, 16)] {
            let pcm = senal(frames, ch, bits);
            let (bytes, index) = encode_indexed(&pcm).unwrap();
            let st = stream_header(&bytes).unwrap();
            assert_eq!(st.frames, frames as u64);
            let datos = &bytes[HEADER_LEN..];
            for (k, &(muestra, bit)) in index.iter().enumerate() {
                let len = FRAME.min(frames - muestra as usize);
                let desde = (bit / 8) as usize;
                let got = decode_block(&datos[desde..], (bit % 8) as u32, &st, len).unwrap();
                let want = &pcm.samples[muestra as usize * ch..(muestra as usize + len) * ch];
                assert_eq!(got, want, "bloque {k} de {ch} canales, {bits} bits");
            }
        }
    }

    #[test]
    fn argumentos_fuera_de_rango_son_error() {
        let pcm = senal(100, 2, 16);
        let (bytes, _) = encode_indexed(&pcm).unwrap();
        let st = stream_header(&bytes).unwrap();
        let datos = &bytes[HEADER_LEN..];
        assert!(decode_block(datos, 8, &st, 10).is_err());
        assert!(decode_block(datos, 0, &st, 0).is_err());
        assert!(decode_block(datos, 0, &st, FRAME + 1).is_err());
    }

    #[test]
    fn datos_truncados_son_error_y_alterados_nunca_hacen_panico() {
        let pcm = senal(FRAME + 300, 2, 16);
        let (bytes, _) = encode_indexed(&pcm).unwrap();
        let st = stream_header(&bytes).unwrap();
        let datos = &bytes[HEADER_LEN..];
        assert!(decode_block(&datos[..4], 0, &st, FRAME).is_err());
        for i in (0..datos.len()).step_by(7) {
            let mut malo = datos.to_vec();
            malo[i] ^= 0xA5;
            // Basta con que no entre en pánico; el resultado puede ser error o muestras distintas.
            let _ = decode_block(&malo, 0, &st, FRAME);
        }
    }

    #[test]
    fn cabecera_mala_es_error() {
        let pcm = senal(10, 2, 16);
        let (mut bytes, _) = encode_indexed(&pcm).unwrap();
        assert!(stream_header(&bytes[..10]).is_err());
        bytes[0] = b'X';
        assert!(stream_header(&bytes).is_err());
    }
}
