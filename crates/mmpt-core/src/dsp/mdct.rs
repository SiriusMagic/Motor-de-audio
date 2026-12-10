//! MDCT (Modified Discrete Cosine Transform) para el modo con pérdida.
//!
//! Implementación propia, sin dependencias externas:
//! - La MDCT se calcula como plegado TDAC + DCT-IV ortonormal.
//! - La DCT-IV usa una FFT compleja radix-2 de tamaño N/2 (O(N log N)).
//! - La ventana es KBD (Kaiser-Bessel derivada), calculada en f64.
//! - Escalado ortonormal: forward e inverse son la misma matriz (involutiva),
//!   así que la reconstrucción por solapamiento-suma es exacta con una
//!   ventana que cumpla Princen-Bradley.
//!
//! Tamaños: ventana de `MDCT_SIZE` muestras (2M) → `MDCT_SIZE / 2` coeficientes.

use std::f64::consts::PI;

/// Longitud de la ventana (2M). Produce `MDCT_SIZE / 2` coeficientes.
pub const MDCT_SIZE: usize = 1024;
/// Número de coeficientes por frame (M).
pub const MDCT_COEFFS: usize = MDCT_SIZE / 2;

/// Parámetro alfa de la ventana KBD. 4 es el valor habitual para audio general.
const KBD_ALPHA: f64 = 4.0;

/// Transformada MDCT con tablas precalculadas.
pub struct MDCTTransform {
    window: Vec<f32>,
    fft: Fft,
    /// Pre-twiddle de la DCT-IV: exp(-iπ(n + 1/4) / M), n < M/2.
    pre: Vec<(f32, f32)>,
    /// Post-twiddle de la DCT-IV: exp(-iπ k / M), k < M/2.
    post: Vec<(f32, f32)>,
    /// Escala ortonormal de la DCT-IV: sqrt(2/M).
    scale: f32,
}

impl Default for MDCTTransform {
    fn default() -> Self {
        Self::new()
    }
}

impl MDCTTransform {
    pub fn new() -> Self {
        let m = MDCT_COEFFS;
        let h = m / 2;
        let mf = m as f64;

        let pre = (0..h)
            .map(|n| {
                let a = -PI * (n as f64 + 0.25) / mf;
                (a.cos() as f32, a.sin() as f32)
            })
            .collect();
        let post = (0..h)
            .map(|k| {
                let a = -PI * k as f64 / mf;
                (a.cos() as f32, a.sin() as f32)
            })
            .collect();

        Self {
            window: kbd_window(MDCT_SIZE, KBD_ALPHA).iter().map(|&w| w as f32).collect(),
            fft: Fft::new(h),
            pre,
            post,
            scale: (2.0 / mf).sqrt() as f32,
        }
    }

    /// MDCT directa: `MDCT_SIZE` muestras → `MDCT_COEFFS` coeficientes.
    pub fn forward(&self, input: &[f32; MDCT_SIZE]) -> [f32; MDCT_COEFFS] {
        let m = MDCT_COEFFS;
        let h = m / 2;
        let w = &self.window;

        // Plegado TDAC: x = (a, b, c, d) → v = (−c_R − d, a − b_R).
        let x = |i: usize| input[i] * w[i];
        let mut v = [0.0f32; MDCT_COEFFS];
        for n in 0..h {
            v[n] = -x(3 * h - 1 - n) - x(3 * h + n);
            v[h + n] = x(n) - x(m - 1 - n);
        }

        let mut out = [0.0f32; MDCT_COEFFS];
        self.dct4(&v, &mut out);
        out
    }

    /// MDCT inversa con ventana: `MDCT_COEFFS` coeficientes → `MDCT_SIZE`
    /// muestras listas para solapamiento-suma con el frame siguiente.
    pub fn inverse(&self, coeffs: &[f32; MDCT_COEFFS]) -> [f32; MDCT_SIZE] {
        let m = MDCT_COEFFS;
        let h = m / 2;

        let mut v = [0.0f32; MDCT_COEFFS];
        self.dct4(coeffs, &mut v);

        // Desplegado: v = (v1, v2) → (v2, −v2_R, −v1_R, −v1).
        let mut y = [0.0f32; MDCT_SIZE];
        for n in 0..h {
            y[n] = v[h + n];
            y[h + n] = -v[m - 1 - n];
            y[m + n] = -v[h - 1 - n];
            y[m + h + n] = -v[n];
        }
        for (s, &wi) in y.iter_mut().zip(self.window.iter()) {
            *s *= wi;
        }
        y
    }

    /// Ventana usada (KBD, cumple Princen-Bradley).
    pub fn window(&self) -> &[f32] {
        &self.window
    }

    /// DCT-IV ortonormal de tamaño M vía FFT compleja de tamaño M/2.
    /// Es su propia inversa, así que sirve en ambos sentidos.
    fn dct4(&self, input: &[f32], out: &mut [f32]) {
        let m = MDCT_COEFFS;
        let h = m / 2;

        let mut re = vec![0.0f32; h];
        let mut im = vec![0.0f32; h];
        for n in 0..h {
            let a = input[2 * n];
            let b = input[m - 1 - 2 * n];
            let (c, s) = self.pre[n];
            // (a + i b) · (c + i s)
            re[n] = a * c - b * s;
            im[n] = a * s + b * c;
        }

        self.fft.forward(&mut re, &mut im);

        for k in 0..h {
            let (c, s) = self.post[k];
            let yr = re[k] * c - im[k] * s;
            let yi = re[k] * s + im[k] * c;
            out[2 * k] = yr * self.scale;
            out[m - 1 - 2 * k] = -yi * self.scale;
        }
    }
}

/// FFT compleja radix-2 in situ, con tablas precalculadas.
struct Fft {
    n: usize,
    bitrev: Vec<usize>,
    /// exp(-2πi k / n), k < n/2
    tw: Vec<(f32, f32)>,
}

impl Fft {
    fn new(n: usize) -> Self {
        assert!(n.is_power_of_two() && n >= 2, "FFT size must be a power of two");
        let bits = n.trailing_zeros();
        let bitrev = (0..n)
            .map(|i| i.reverse_bits() >> (usize::BITS - bits))
            .collect();
        let tw = (0..n / 2)
            .map(|k| {
                let a = -2.0 * PI * k as f64 / n as f64;
                (a.cos() as f32, a.sin() as f32)
            })
            .collect();
        Self { n, bitrev, tw }
    }

    fn forward(&self, re: &mut [f32], im: &mut [f32]) {
        let n = self.n;
        for i in 0..n {
            let j = self.bitrev[i];
            if j > i {
                re.swap(i, j);
                im.swap(i, j);
            }
        }
        let mut len = 2;
        while len <= n {
            let half = len / 2;
            let step = n / len;
            for start in (0..n).step_by(len) {
                for k in 0..half {
                    let (c, s) = self.tw[k * step];
                    let i = start + k;
                    let j = i + half;
                    let tr = re[j] * c - im[j] * s;
                    let ti = re[j] * s + im[j] * c;
                    re[j] = re[i] - tr;
                    im[j] = im[i] - ti;
                    re[i] += tr;
                    im[i] += ti;
                }
            }
            len <<= 1;
        }
    }
}

/// Ventana KBD de longitud `len` (par), en f64.
/// Cumple w[n]² + w[n + len/2]² = 1 (Princen-Bradley).
fn kbd_window(len: usize, alpha: f64) -> Vec<f64> {
    let half = len / 2;
    // Kaiser de longitud half+1 con parámetro πα.
    let kaiser: Vec<f64> = (0..=half)
        .map(|n| {
            let r = 2.0 * n as f64 / half as f64 - 1.0;
            bessel_i0(PI * alpha * (1.0 - r * r).max(0.0).sqrt())
        })
        .collect();
    let total: f64 = kaiser.iter().sum();

    let mut w = vec![0.0f64; len];
    let mut acc = 0.0;
    for n in 0..half {
        acc += kaiser[n];
        w[n] = (acc / total).sqrt();
        w[len - 1 - n] = w[n];
    }
    w
}

/// I0 de Bessel modificada por serie de potencias (precisa en f64).
fn bessel_i0(x: f64) -> f64 {
    let y = x * x / 4.0;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1.0;
    loop {
        term *= y / (k * k);
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
        k += 1.0;
    }
    sum
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Referencia directa de la DCT-IV ortonormal (O(N²), solo para pruebas).
    fn naive_dct4(v: &[f32]) -> Vec<f32> {
        let m = v.len();
        let scale = (2.0 / m as f64).sqrt();
        (0..m)
            .map(|k| {
                let s: f64 = (0..m)
                    .map(|n| {
                        v[n] as f64
                            * (PI / m as f64 * (n as f64 + 0.5) * (k as f64 + 0.5)).cos()
                    })
                    .sum();
                (s * scale) as f32
            })
            .collect()
    }

    /// Referencia directa de la MDCT (sin ventana), definición estándar.
    fn naive_mdct(x: &[f32; MDCT_SIZE]) -> Vec<f32> {
        let m = MDCT_COEFFS as f64;
        let scale = (2.0 / m).sqrt();
        (0..MDCT_COEFFS)
            .map(|k| {
                let s: f64 = (0..MDCT_SIZE)
                    .map(|n| {
                        x[n] as f64
                            * (PI / m * (n as f64 + 0.5 + m / 2.0) * (k as f64 + 0.5)).cos()
                    })
                    .sum();
                (s * scale) as f32
            })
            .collect()
    }

    fn pseudo_random(seed: &mut u64) -> f32 {
        *seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((*seed >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }

    #[test]
    fn window_satisfies_princen_bradley() {
        let t = MDCTTransform::new();
        let w = t.window();
        for n in 0..MDCT_COEFFS {
            let s = w[n] * w[n] + w[n + MDCT_COEFFS] * w[n + MDCT_COEFFS];
            assert!((s - 1.0).abs() < 1e-5, "n={n} sum={s}");
            assert!((w[n] - w[MDCT_SIZE - 1 - n]).abs() < 1e-6, "not symmetric at {n}");
        }
    }

    #[test]
    fn fft_dct4_matches_naive_reference() {
        let t = MDCTTransform::new();
        let mut seed = 7u64;
        let v: Vec<f32> = (0..MDCT_COEFFS).map(|_| pseudo_random(&mut seed)).collect();
        let mut fast = vec![0.0f32; MDCT_COEFFS];
        t.dct4(&v, &mut fast);
        let slow = naive_dct4(&v);
        for k in 0..MDCT_COEFFS {
            assert!((fast[k] - slow[k]).abs() < 1e-3, "k={k} fast={} slow={}", fast[k], slow[k]);
        }
    }

    #[test]
    fn dct4_is_its_own_inverse() {
        let t = MDCTTransform::new();
        let mut seed = 11u64;
        let v: Vec<f32> = (0..MDCT_COEFFS).map(|_| pseudo_random(&mut seed)).collect();
        let mut once = vec![0.0f32; MDCT_COEFFS];
        let mut twice = vec![0.0f32; MDCT_COEFFS];
        t.dct4(&v, &mut once);
        t.dct4(&once, &mut twice);
        for (a, b) in v.iter().zip(&twice) {
            assert!((a - b).abs() < 1e-4);
        }
    }

    #[test]
    fn forward_matches_windowed_naive_mdct() {
        let t = MDCTTransform::new();
        let mut seed = 3u64;
        let mut x = [0.0f32; MDCT_SIZE];
        for s in x.iter_mut() {
            *s = pseudo_random(&mut seed);
        }
        let mut xw = [0.0f32; MDCT_SIZE];
        for i in 0..MDCT_SIZE {
            xw[i] = x[i] * t.window()[i];
        }
        let fast = t.forward(&x);
        let slow = naive_mdct(&xw);
        for k in 0..MDCT_COEFFS {
            assert!((fast[k] - slow[k]).abs() < 1e-3, "k={k} fast={} slow={}", fast[k], slow[k]);
        }
    }

    #[test]
    fn overlap_add_reconstructs_a_long_random_signal_exactly() {
        // Varios frames con hop M: la salida solapada debe igualar la entrada.
        let t = MDCTTransform::new();
        let frames = 12;
        let total = MDCT_COEFFS * (frames + 1);
        let mut seed = 99u64;
        let signal: Vec<f32> = (0..total).map(|_| pseudo_random(&mut seed)).collect();

        let mut out = vec![0.0f32; total];
        for f in 0..frames {
            let mut block = [0.0f32; MDCT_SIZE];
            block.copy_from_slice(&signal[f * MDCT_COEFFS..f * MDCT_COEFFS + MDCT_SIZE]);
            let coeffs = t.forward(&block);
            let back = t.inverse(&coeffs);
            for i in 0..MDCT_SIZE {
                out[f * MDCT_COEFFS + i] += back[i];
            }
        }
        // Las muestras totalmente cubiertas por dos frames (centro) deben coincidir.
        for i in MDCT_COEFFS..frames * MDCT_COEFFS {
            assert!(
                (out[i] - signal[i]).abs() < 1e-4,
                "i={i} out={} in={}",
                out[i],
                signal[i]
            );
        }
    }

    #[test]
    fn lapped_transform_preserves_energy_parseval() {
        // La MDCT solapada con ventana Princen-Bradley y escala ortonormal es una
        // isometría: Σ|X|² = Σx² cuando la señal es cero en los bordes.
        let t = MDCTTransform::new();
        let frames = 10;
        let total = MDCT_COEFFS * (frames + 1);
        let mut seed = 5u64;
        let mut signal = vec![0.0f32; total];
        for i in MDCT_COEFFS..total - MDCT_COEFFS {
            signal[i] = pseudo_random(&mut seed);
        }
        let mut e_coeffs = 0.0f64;
        for f in 0..frames {
            let mut block = [0.0f32; MDCT_SIZE];
            block.copy_from_slice(&signal[f * MDCT_COEFFS..f * MDCT_COEFFS + MDCT_SIZE]);
            e_coeffs += t.forward(&block).iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>();
        }
        let e_signal: f64 = signal.iter().map(|&v| (v as f64) * (v as f64)).sum();
        assert!(
            (e_signal - e_coeffs).abs() / e_signal < 1e-4,
            "signal={e_signal} coeffs={e_coeffs}"
        );
    }

    #[test]
    fn zero_input_gives_zero_output() {
        let t = MDCTTransform::new();
        let c = t.forward(&[0.0; MDCT_SIZE]);
        assert!(c.iter().all(|&v| v == 0.0));
        let y = t.inverse(&[0.0; MDCT_COEFFS]);
        assert!(y.iter().all(|&v| v == 0.0));
    }
}
