//! Transformada 8x8 (DCT-II ortonormal) y cuantización del códec de vídeo GSBV.
//!
//! - La inversa es **entera y exacta**: el codificador y el decodificador obtienen los mismos píxeles en
//!   cualquier procesador. Usa la base escalada por 2048 y dos pasadas separables (filas y columnas).
//! - La directa solo la usa el codificador; es de coma flotante y separable.
//! - La cuantización es escalar uniforme: paso que se dobla cada 6 valores de `qp` (0..=51), con un peso
//!   por frecuencia. Decuantizar es entero: `coef = (nivel · paso16 · peso + 128) >> 8`.

/// Base de la DCT 8x8 escalada por 2048: `BASE[k][n] = round(2048 · c(k) · cos((2n+1)kπ/16))`.
const BASE: [[i32; 8]; 8] = [
    [724, 724, 724, 724, 724, 724, 724, 724],
    [1004, 851, 569, 200, -200, -569, -851, -1004],
    [946, 392, -392, -946, -946, -392, 392, 946],
    [851, -200, -1004, -569, 569, 1004, 200, -851],
    [724, -724, -724, 724, 724, -724, -724, 724],
    [569, -1004, 200, 851, -851, -200, 1004, -569],
    [392, -946, 946, -392, -392, 946, -946, 392],
    [200, -569, 851, -1004, 1004, -851, 569, -200],
];

/// Límite de un coeficiente decuantizado. La DCT ortonormal de un residuo en [-255, 255] no pasa de 2040.
pub const MAX_COEF: i32 = 2047;

/// `qp` máximo.
pub const MAX_QP: u8 = 51;

/// Orden en zigzag: posición `i` del barrido → índice `fila * 8 + columna`.
pub const ZIGZAG: [u8; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14,
    21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53,
    60, 61, 54, 47, 55, 62, 63,
];

/// Inversa entera: coeficientes (en orden natural, fila · 8 + columna) → residuo de 8x8.
pub fn inversa(coef: &[i32; 64], salida: &mut [i32; 64]) {
    // Primera pasada (filas de coeficientes → filas de muestras), con 3 bits de precisión extra.
    let mut tmp = [0i32; 64];
    for v in 0..8 {
        let fila = &coef[v * 8..v * 8 + 8];
        if fila.iter().all(|&c| c == 0) {
            continue;
        }
        for x in 0..8 {
            let mut s = 0i32;
            for u in 0..8 {
                s += fila[u] * BASE[u][x];
            }
            tmp[v * 8 + x] = (s + 128) >> 8;
        }
    }
    // Segunda pasada por columnas: escala total 2^14.
    for x in 0..8 {
        for y in 0..8 {
            let mut s = 0i32;
            for v in 0..8 {
                s += tmp[v * 8 + x] * BASE[v][y];
            }
            salida[y * 8 + x] = (s + (1 << 13)) >> 14;
        }
    }
}

/// Directa (solo codificador): residuo → coeficientes en orden natural.
pub fn directa(bloque: &[i32; 64], salida: &mut [f32; 64]) {
    let base = base_f32();
    let mut tmp = [0f32; 64];
    for y in 0..8 {
        for u in 0..8 {
            let mut s = 0f32;
            for x in 0..8 {
                s += bloque[y * 8 + x] as f32 * base[u][x];
            }
            tmp[y * 8 + u] = s;
        }
    }
    for u in 0..8 {
        for v in 0..8 {
            let mut s = 0f32;
            for y in 0..8 {
                s += tmp[y * 8 + u] * base[v][y];
            }
            salida[v * 8 + u] = s;
        }
    }
}

fn base_f32() -> [[f32; 8]; 8] {
    let mut b = [[0f32; 8]; 8];
    for (k, fila) in b.iter_mut().enumerate() {
        let c = if k == 0 { (1.0f64 / 8.0).sqrt() } else { (2.0f64 / 8.0).sqrt() };
        for (n, v) in fila.iter_mut().enumerate() {
            *v = (c * (((2 * n + 1) * k) as f64 * std::f64::consts::PI / 16.0).cos()) as f32;
        }
    }
    b
}

/// Paso de cuantización en dieciseisavos para un `qp` (1,0 en qp 0; se dobla cada 6).
pub fn paso16(qp: u8) -> i32 {
    const BASE6: [i32; 6] = [256, 287, 323, 362, 406, 456];
    let qp = qp.min(MAX_QP) as usize;
    (BASE6[qp % 6] << (qp / 6)) >> 4
}

/// Peso por frecuencia (en dieciseisavos) de la posición natural `i`. Intra cuida más las bajas frecuencias.
pub fn peso(i: usize, intra: bool) -> i32 {
    let (v, u) = ((i / 8) as i32, (i % 8) as i32);
    if intra {
        16 + 2 * (u + v)
    } else {
        16 + (u + v)
    }
}

/// Decuantiza un nivel en la posición natural `i`.
#[inline]
pub fn decuantiza(nivel: i32, i: usize, paso: i32, intra: bool) -> i32 {
    let escala = paso * peso(i, intra);
    let c = (nivel as i64 * escala as i64 + 128) >> 8;
    c.clamp(-(MAX_COEF as i64), MAX_COEF as i64) as i32
}

/// Cuantiza (solo codificador) con zona muerta: 1/3 en intra, 1/6 en inter.
pub fn cuantiza(coef: &[f32; 64], paso: i32, intra: bool, niveles: &mut [i32; 64]) {
    let redondeo = if intra { 1.0 / 3.0 } else { 1.0 / 6.0 };
    for i in 0..64 {
        let escala = (paso * peso(i, intra)) as f32 / 256.0;
        let a = coef[i].abs() / escala + redondeo;
        let n = (a as i32).min(4095);
        niveles[i] = if coef[i] < 0.0 { -n } else { n };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn azar(s: &mut u32) -> u32 {
        *s ^= *s << 13;
        *s ^= *s >> 17;
        *s ^= *s << 5;
        *s
    }

    #[test]
    fn zigzag_es_una_permutacion() {
        let mut visto = [false; 64];
        for &z in &ZIGZAG {
            assert!(!visto[z as usize]);
            visto[z as usize] = true;
        }
    }

    #[test]
    fn la_base_entera_es_casi_ortonormal() {
        for a in 0..8 {
            for b in 0..8 {
                let p: i64 = (0..8).map(|n| (BASE[a][n] * BASE[b][n]) as i64).sum();
                let esperado = if a == b { 2048 * 2048 } else { 0 };
                assert!((p - esperado).abs() < 2048 * 4, "{a},{b}: {p}");
            }
        }
    }

    #[test]
    fn ida_y_vuelta_sin_cuantizar_error_maximo_1() {
        let mut s = 7u32;
        for _ in 0..2000 {
            let mut bloque = [0i32; 64];
            for v in bloque.iter_mut() {
                *v = (azar(&mut s) % 511) as i32 - 255;
            }
            let mut f = [0f32; 64];
            directa(&bloque, &mut f);
            let c: [i32; 64] = std::array::from_fn(|i| (f[i].round() as i32).clamp(-MAX_COEF, MAX_COEF));
            let mut r = [0i32; 64];
            inversa(&c, &mut r);
            for i in 0..64 {
                assert!((r[i] - bloque[i]).abs() <= 1, "{} frente a {}", r[i], bloque[i]);
            }
        }
    }

    #[test]
    fn coeficientes_extremos_no_desbordan() {
        for signo in [-1, 1] {
            let c = [signo * MAX_COEF; 64];
            let mut r = [0i32; 64];
            inversa(&c, &mut r);
            let alterna: [i32; 64] = std::array::from_fn(|i| if (i + i / 8) % 2 == 0 { MAX_COEF } else { -MAX_COEF });
            inversa(&alterna, &mut r);
        }
    }

    #[test]
    fn cuantizar_y_decuantizar_acerca_al_valor() {
        for qp in [0u8, 10, 26, 40, 51] {
            let paso = paso16(qp);
            let mut coef = [0f32; 64];
            for (i, c) in coef.iter_mut().enumerate() {
                *c = (i as f32 * 37.0) % 900.0 - 450.0;
            }
            let mut n = [0i32; 64];
            cuantiza(&coef, paso, true, &mut n);
            for i in 0..64 {
                let d = decuantiza(n[i], i, paso, true);
                let escala = (paso * peso(i, true)) as f32 / 256.0;
                assert!((d as f32 - coef[i]).abs() <= escala + 1.0, "qp {qp} i {i}");
            }
        }
        assert_eq!(paso16(0), 16);
        assert_eq!(paso16(6), 32);
        assert_eq!(paso16(200), paso16(51));
    }
}
