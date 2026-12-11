//! Un canal de un bloque: predicción lineal (LPC) cuantizada y residuos de Rice por particiones.
//! Si la predicción no ayuda, el canal se guarda tal cual («verbatim»).

use super::bits::{BitReader, BitWriter};
use super::GsbError;

/// Coeficientes cuantizados con esta precisión (bits con signo).
const PRECISION: u32 = 14;
/// Orden máximo de predicción.
pub const MAX_ORDER: usize = 32;
/// Órdenes que se miden de verdad en cada canal (los mejores según la estimación).
const EXACT_CANDIDATES: usize = 3;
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
    /// Residuos y partición ya calculados al elegir el plan: escribir no los repite.
    residuals: Vec<i64>,
    partition: u32,
    ks: Vec<u32>,
}

/// Elige la mejor forma de codificar `x` (cada muestra cabe en `bps` bits con signo).
pub fn plan(x: &[i64], bps: u32, orders: &[usize]) -> Plan {
    let verbatim = Plan {
        bits: 6 + x.len() as u64 * bps as u64,
        kind: KIND_VERBATIM,
        coefs: Vec::new(),
        shift: 0,
        residuals: Vec::new(),
        partition: 0,
        ks: Vec::new(),
    };
    let mut best = verbatim;
    let mut candidates = lpc_candidates(x, orders);
    // Medir de verdad cada orden es lo caro (calcular residuos y su coste de Rice). Se estima primero con el error
    // de predicción de Levinson y solo se miden los [`EXACT_CANDIDATES`] más prometedores. Sigue siendo sin pérdida:
    // solo puede cambiar qué orden se elige, nunca lo que se decodifica.
    if candidates.len() > EXACT_CANDIDATES {
        let n = x.len() as f64;
        let estimate = |&(order, _, err): &(usize, Vec<f64>, f64)| {
            0.5 * (n - order as f64) * (err / n).max(1e-12).log2() + order as f64 * (bps + PRECISION) as f64
        };
        candidates.sort_by(|a, b| estimate(a).total_cmp(&estimate(b)));
        candidates.truncate(EXACT_CANDIDATES);
    }
    for (order, coefs_f, _) in candidates {
        if order >= x.len() {
            continue;
        }
        let (q, shift) = quantize(&coefs_f);
        let Some(residuals) = residuals(x, &q, shift) else { continue };
        let (part_bits, partition, ks) = partition_cost(&residuals);
        let bits = 6 + 5 + 5 + order as u64 * (bps as u64 + PRECISION as u64) + part_bits;
        if bits < best.bits {
            best = Plan { bits, kind: order as u64, coefs: q, shift, residuals, partition, ks };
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
    write_partitions(w, &plan.residuals, plan.partition, &plan.ks);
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
///
/// Da lo mismo que restar [`predict`] muestra a muestra (misma aritmética envolvente), pero recorre ventanas
/// contiguas con los coeficientes al revés: sin comprobar límites en el bucle interno, el compilador lo vectoriza.
fn residuals(x: &[i64], coefs: &[i64], shift: u32) -> Option<Vec<i64>> {
    let order = coefs.len();
    if order == 0 {
        return x.iter().all(|r| r.abs() < RESIDUAL_LIMIT).then(|| x.to_vec());
    }
    let reversed: Vec<i64> = coefs.iter().rev().copied().collect();
    let mut out = Vec::with_capacity(x.len().saturating_sub(order));
    for (window, &v) in x.windows(order).zip(&x[order..]) {
        let acc = window.iter().zip(&reversed).fold(0i64, |acc, (&s, &c)| acc.wrapping_add(c.wrapping_mul(s)));
        let r = v - acc.checked_shr(shift).unwrap_or(0);
        if r.abs() >= RESIDUAL_LIMIT {
            return None;
        }
        out.push(r);
    }
    Some(out)
}

/// Ventana de Hann de `n` muestras. La del tamaño de bloque se calcula una vez y se reutiliza (mismos valores).
fn hann(n: usize) -> std::borrow::Cow<'static, [f64]> {
    fn make(n: usize) -> Vec<f64> {
        (0..n).map(|i| 0.5 - 0.5 * (std::f64::consts::TAU * (i as f64 + 0.5) / n as f64).cos()).collect()
    }
    static BLOCK: std::sync::OnceLock<Vec<f64>> = std::sync::OnceLock::new();
    if n == super::FRAME {
        std::borrow::Cow::Borrowed(BLOCK.get_or_init(|| make(n)))
    } else {
        std::borrow::Cow::Owned(make(n))
    }
}

/// Coeficientes LPC (en coma flotante) de cada orden pedido, con ventana de Hann, y el error de predicción que
/// deja cada orden (para estimar cuál conviene).
fn lpc_candidates(x: &[i64], orders: &[usize]) -> Vec<(usize, Vec<f64>, f64)> {
    let max = orders.iter().copied().max().unwrap_or(0).min(MAX_ORDER).min(x.len().saturating_sub(1));
    if max == 0 {
        return Vec::new();
    }
    let window = hann(x.len());
    let windowed: Vec<f64> = x.iter().zip(window.iter()).map(|(&v, w)| v as f64 * w).collect();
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
        .map(|o| (o, all[o - 1].0.clone(), all[o - 1].1))
        .collect()
}

/// Levinson-Durbin: coeficientes de predicción de orden 1..=max, con el error que deja cada orden.
fn levinson(r: &[f64], max: usize) -> Vec<(Vec<f64>, f64)> {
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
        out.push((a[1..=k].to_vec(), err));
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
    let mut sums = ShiftedSums::new(res);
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
            let (cost, k) = rice_cost(&mut sums, start, start + size);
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

/// Sumas acumuladas de `zigzag(r) >> k` sobre los residuos, una tabla por cada `k` que haga falta (se calcula al
/// pedirla). El coste de Rice de cualquier tramo sale de dos restas, en vez de recorrer el tramo una vez por
/// partición y por `k`: los números son exactamente los mismos.
struct ShiftedSums {
    zz: Vec<u64>,
    prefix: Vec<Option<Vec<u64>>>,
}

impl ShiftedSums {
    fn new(res: &[i64]) -> Self {
        let zz = res.iter().map(|&r| ((r << 1) ^ (r >> 63)) as u64).collect();
        Self { zz, prefix: vec![None; 31] }
    }

    /// Suma de `zz[i] >> k` para `i` en `start..end`.
    fn sum(&mut self, k: u32, start: usize, end: usize) -> u64 {
        let zz = &self.zz;
        let table = self.prefix[k as usize].get_or_insert_with(|| {
            let mut acc = 0u64;
            let mut table = Vec::with_capacity(zz.len() + 1);
            table.push(0);
            for &u in zz {
                acc += u >> k;
                table.push(acc);
            }
            table
        });
        table[end] - table[start]
    }
}

/// Coste de una partición (`start..end`) con el mejor parámetro de Rice (o sin codificar), y ese parámetro.
fn rice_cost(sums: &mut ShiftedSums, start: usize, end: usize) -> (u64, u32) {
    let len = (end - start) as u64;
    if len == 0 {
        return (0, 0);
    }
    let mean = sums.sum(0, start, end) / len;
    let guess = if mean == 0 { 0 } else { 63 - mean.leading_zeros() };
    let mut best = (u64::MAX, 0u32);
    for k in guess.saturating_sub(1)..=(guess + 1).min(30) {
        let bits = sums.sum(k, start, end) + len * (1 + k as u64);
        if bits < best.0 {
            best = (bits, k);
        }
    }
    let raw = 32 * len;
    if raw <= best.0 {
        (raw, RAW_K)
    } else {
        best
    }
}

fn write_partitions(w: &mut BitWriter, res: &[i64], order: u32, ks: &[u32]) {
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

#[cfg(test)]
mod tests {
    use super::*;

    /// La forma directa (recorrer cada partición por cada `k`), para comparar.
    fn rice_cost_directo(part: &[i64]) -> (u64, u32) {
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
        if raw <= best.0 { (raw, RAW_K) } else { best }
    }

    fn partition_cost_directo(res: &[i64]) -> (u64, u32, Vec<u32>) {
        let mut best = (u64::MAX, 0u32, Vec::new());
        for order in 0..=MAX_PART_ORDER {
            let parts = 1usize << order;
            if parts > res.len().max(1) {
                break;
            }
            let (mut bits, mut ks, mut start) = (4u64, Vec::new(), 0usize);
            for i in 0..parts {
                let size = res.len() / parts + usize::from(i < res.len() % parts);
                let (cost, k) = rice_cost_directo(&res[start..start + size]);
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

    #[test]
    fn el_coste_con_sumas_acumuladas_es_el_mismo_que_el_directo() {
        let mut s = 12345u64;
        for (len, scale) in [(0usize, 1i64), (1, 5), (63, 3), (4095, 40), (4096, 2000), (4064, 1 << 20), (700, 0)] {
            let res: Vec<i64> = (0..len)
                .map(|i| {
                    s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    // Tramos tranquilos y ruidosos, para que cada partición elija su propio parámetro.
                    let local = if (i / 300) % 2 == 0 { scale } else { scale / 7 + 1 };
                    ((s >> 33) as i64 % (2 * local + 1)) - local
                })
                .collect();
            assert_eq!(partition_cost(&res), partition_cost_directo(&res), "largo {len}");
        }
    }

    #[test]
    fn los_residuos_son_los_de_predecir_muestra_a_muestra() {
        let x: Vec<i64> = (0..2000).map(|i| ((i as f64 * 0.05).sin() * 30_000.0) as i64 + (i % 7) as i64).collect();
        for order in [1usize, 2, 8, 32] {
            let coefs: Vec<i64> = (0..order).map(|j| 4000 / (j as i64 + 1) * if j % 2 == 0 { 1 } else { -1 }).collect();
            let direct: Vec<i64> = (order..x.len()).map(|n| x[n] - predict(&x, n, &coefs, 12)).collect();
            assert_eq!(residuals(&x, &coefs, 12).unwrap(), direct, "orden {order}");
        }
    }
}
