//! Un canal de un bloque: predicción lineal (LPC) cuantizada y residuos de Rice por particiones.
//! Si la predicción no ayuda, el canal se guarda tal cual («verbatim»).

use super::bits::{BitReader, BitWriter};
use super::GsbError;

/// Coeficientes cuantizados con esta precisión (bits con signo).
const PRECISION: u32 = 14;
/// Orden máximo de predicción.
pub const MAX_ORDER: usize = 32;
/// Particiones de residuos: 2^0 .. 2^MAX_PART_ORDER.
const MAX_PART_ORDER: u32 = 6;
/// Parámetro de Rice que indica «residuos sin codificar» (32 bits cada uno).
const RAW_K: u32 = 31;
/// Un residuo mayor que esto no cabe en el formato: se usa «verbatim».
const RESIDUAL_LIMIT: i64 = 1 << 30;
/// Límite de seguridad al leer un código unario.
const UNARY_LIMIT: u64 = 1 << 20;

const KIND_VERBATIM: u64 = 0;
// Tipos 1..=MAX_ORDER son predicción LPC de ese orden.

/// Coste estimado en bits de codificar `x` con el mejor candidato.
pub struct Plan {
    pub bits: u64,
    kind: u64,
    coefs: Vec<i64>,
    shift: u32,
}

/// Elige la mejor forma de codificar `x` (cada muestra cabe en `bps` bits con signo).
pub fn plan(x: &[i64], bps: u32, orders: &[usize]) -> Plan {
    let verbatim = Plan { bits: 6 + x.len() as u64 * bps as u64, kind: KIND_VERBATIM, coefs: Vec::new(), shift: 0 };
    let mut best = verbatim;
    let candidates = lpc_candidates(x, orders);
    for (order, coefs_f) in candidates {
        if order >= x.len() {
            continue;
        }
        let (q, shift) = quantize(&coefs_f);
        let Some(residuals) = residuals(x, &q, shift) else { continue };
        let (part_bits, _, _) = partition_cost(&residuals);
        let bits = 6 + 5 + 5 + order as u64 * (bps as u64 + PRECISION as u64) + part_bits;
        if bits < best.bits {
            best = Plan { bits, kind: order as u64, coefs: q, shift };
        }
    }
    best
}

/// Escribe el canal con el plan elegido.
pub fn write(w: &mut BitWriter, x: &[i64], bps: u32, plan: &Plan) {
    w.put(plan.kind, 6);
    if plan.kind == KIND_VERBATIM {
        for &v in x {
            w.put_signed(v, bps);
        }
        return;
    }
    let order = plan.kind as usize;
    for &v in &x[..order] {
        w.put_signed(v, bps);
    }
    w.put(PRECISION as u64 - 1, 5);
    w.put(plan.shift as u64, 5);
    for &c in &plan.coefs {
        w.put_signed(c, PRECISION);
    }
    let residuals = residuals(x, &plan.coefs, plan.shift).expect("el plan ya fue validado");
    write_partitions(w, &residuals);
}

/// Lee un canal de `len` muestras.
pub fn read(r: &mut BitReader, len: usize, bps: u32) -> Result<Vec<i64>, GsbError> {
    let kind = r.get(6)?;
    if kind == KIND_VERBATIM {
        let mut x = Vec::with_capacity(len);
        for _ in 0..len {
            x.push(r.get_signed(bps)?);
        }
        return Ok(x);
    }
    let order = kind as usize;
    if order > MAX_ORDER || order >= len.max(1) {
        return Err(GsbError::Corrupt("orden de predicción inválido"));
    }
    let mut x = Vec::with_capacity(len);
    for _ in 0..order {
        x.push(r.get_signed(bps)?);
    }
    let precision = r.get(5)? as u32 + 1;
    let shift = r.get(5)? as u32;
    if precision != PRECISION || shift > 31 {
        return Err(GsbError::Corrupt("precisión de predicción inválida"));
    }
    let mut coefs = Vec::with_capacity(order);
    for _ in 0..order {
        coefs.push(r.get_signed(PRECISION)?);
    }
    let residuals = read_partitions(r, len - order)?;
    for (i, &res) in residuals.iter().enumerate() {
        let n = order + i;
        let pred = predict(&x, n, &coefs, shift);
        x.push(res.wrapping_add(pred));
    }
    Ok(x)
}

/// Predicción de `x[n]` con los coeficientes cuantizados.
fn predict(x: &[i64], n: usize, coefs: &[i64], shift: u32) -> i64 {
    // Aritmética envolvente: con datos corruptos no debe haber pánico (solo valores absurdos,
    // que las comprobaciones posteriores rechazan). Con datos válidos el resultado es exacto.
    let mut acc: i64 = 0;
    for (j, &c) in coefs.iter().enumerate() {
        acc = acc.wrapping_add(c.wrapping_mul(x[n - 1 - j]));
    }
    acc.checked_shr(shift).unwrap_or(0)
}

/// Residuos de `x` (desde la muestra `order`); `None` si alguno no cabe en el formato.
fn residuals(x: &[i64], coefs: &[i64], shift: u32) -> Option<Vec<i64>> {
    let order = coefs.len();
    let mut out = Vec::with_capacity(x.len().saturating_sub(order));
    for n in order..x.len() {
        let r = x[n] - predict(x, n, coefs, shift);
        if r.abs() >= RESIDUAL_LIMIT {
            return None;
        }
        out.push(r);
    }
    Some(out)
}

/// Coeficientes LPC (en coma flotante) de cada orden pedido, con ventana de Hann.
fn lpc_candidates(x: &[i64], orders: &[usize]) -> Vec<(usize, Vec<f64>)> {
    let max = orders.iter().copied().max().unwrap_or(0).min(MAX_ORDER).min(x.len().saturating_sub(1));
    if max == 0 {
        return Vec::new();
    }
    let n = x.len();
    let windowed: Vec<f64> = x
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let w = 0.5 - 0.5 * (std::f64::consts::TAU * (i as f64 + 0.5) / n as f64).cos();
            v as f64 * w
        })
        .collect();
    let mut r = vec![0.0f64; max + 1];
    for (lag, slot) in r.iter_mut().enumerate() {
        *slot = windowed[lag..].iter().zip(&windowed).map(|(a, b)| a * b).sum();
    }
    if r[0] <= 0.0 {
        return Vec::new();
    }
    r[0] *= 1.0 + 1e-9;
    let all = levinson(&r, max);
    orders
        .iter()
        .copied()
        .filter(|&o| o >= 1 && o <= all.len())
        .map(|o| (o, all[o - 1].clone()))
        .collect()
}

/// Levinson-Durbin: coeficientes de predicción de orden 1..=max.
fn levinson(r: &[f64], max: usize) -> Vec<Vec<f64>> {
    let mut out = Vec::new();
    let mut a = vec![0.0f64; max + 1];
    let mut err = r[0];
    for k in 1..=max {
        let mut acc = r[k];
        for j in 1..k {
            acc -= a[j] * r[k - j];
        }
        let refl = acc / err;
        let prev = a.clone();
        a[k] = refl;
        for j in 1..k {
            a[j] = prev[j] - refl * prev[k - j];
        }
        err *= 1.0 - refl * refl;
        if !(err > 0.0) || !refl.is_finite() {
            break;
        }
        out.push(a[1..=k].to_vec());
    }
    out
}

/// Cuantiza coeficientes a enteros de `PRECISION` bits con un desplazamiento común.
fn quantize(coefs: &[f64]) -> (Vec<i64>, u32) {
    let max_abs = coefs.iter().fold(0.0f64, |m, c| m.max(c.abs()));
    let limit = (1i64 << (PRECISION - 1)) - 1;
    let shift = if max_abs <= 0.0 {
        0
    } else {
        let exp = max_abs.log2().floor() as i64;
        (PRECISION as i64 - 2 - exp).clamp(0, 31) as u32
    };
    let scale = (1u64 << shift) as f64;
    let q = coefs
        .iter()
        .map(|c| ((c * scale).round() as i64).clamp(-limit - 1, limit))
        .collect();
    (q, shift)
}

/// Bits de codificar los residuos con la mejor partición; devuelve (bits, orden, parámetros).
fn partition_cost(res: &[i64]) -> (u64, u32, Vec<u32>) {
    let mut best = (u64::MAX, 0u32, Vec::new());
    for order in 0..=MAX_PART_ORDER {
        let parts = 1usize << order;
        if parts > res.len().max(1) {
            break;
        }
        let mut bits = 4u64;
        let mut ks = Vec::with_capacity(parts);
        let mut start = 0usize;
        for i in 0..parts {
            let size = res.len() / parts + usize::from(i < res.len() % parts);
            let (cost, k) = rice_cost(&res[start..start + size]);
            bits += 5 + cost;
            ks.push(k);
            start += size;
        }
        if bits < best.0 {
            best = (bits, order, ks);
        }
    }
    best
}

/// Coste de una partición con el mejor parámetro de Rice (o sin codificar), y ese parámetro.
fn rice_cost(part: &[i64]) -> (u64, u32) {
    if part.is_empty() {
        return (0, 0);
    }
    let zz: Vec<u64> = part.iter().map(|&r| ((r << 1) ^ (r >> 63)) as u64).collect();
    let mean = zz.iter().sum::<u64>() / zz.len() as u64;
    let guess = if mean == 0 { 0 } else { 63 - mean.leading_zeros() };
    let mut best = (u64::MAX, 0u32);
    for k in guess.saturating_sub(1)..=(guess + 1).min(30) {
        let bits: u64 = zz.iter().map(|&u| (u >> k) + 1 + k as u64).sum();
        if bits < best.0 {
            best = (bits, k);
        }
    }
    let raw = 32 * zz.len() as u64;
    if raw <= best.0 {
        (raw, RAW_K)
    } else {
        best
    }
}

fn write_partitions(w: &mut BitWriter, res: &[i64]) {
    let (_, order, ks) = partition_cost(res);
    w.put(order as u64, 4);
    let parts = 1usize << order;
    let mut start = 0usize;
    for (i, &k) in ks.iter().enumerate().take(parts) {
        let size = res.len() / parts + usize::from(i < res.len() % parts);
        w.put(k as u64, 5);
        for &r in &res[start..start + size] {
            let zz = ((r << 1) ^ (r >> 63)) as u64;
            if k == RAW_K {
                w.put(zz, 32);
            } else {
                w.put_unary(zz >> k);
                w.put(zz, k);
            }
        }
        start += size;
    }
}

fn read_partitions(r: &mut BitReader, n: usize) -> Result<Vec<i64>, GsbError> {
    let order = r.get(4)? as u32;
    if order > MAX_PART_ORDER || (1usize << order) > n.max(1) {
        return Err(GsbError::Corrupt("partición inválida"));
    }
    let parts = 1usize << order;
    let mut out = Vec::with_capacity(n);
    for i in 0..parts {
        let size = n / parts + usize::from(i < n % parts);
        let k = r.get(5)? as u32;
        for _ in 0..size {
            let zz = if k == RAW_K {
                r.get(32)?
            } else {
                let q = r.get_unary(UNARY_LIMIT)?;
                (q << k) | r.get(k)?
            };
            out.push(((zz >> 1) as i64) ^ -((zz & 1) as i64));
        }
    }
    Ok(out)
}
