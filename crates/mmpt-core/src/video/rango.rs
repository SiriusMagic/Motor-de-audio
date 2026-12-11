//! Codificador aritmético binario adaptativo (por rangos), propio.
//!
//! Cada decisión binaria lleva una probabilidad de 11 bits que se adapta tras cada bit (desplazamiento 5).
//! El rango es de 32 bits y el arrastre se propaga con la técnica clásica de «cache + bytes 0xFF pendientes»
//! (codificación por rangos de G. N. N. Martin, 1979). Escrito desde cero.
//!
//! El decodificador nunca falla ni entra en pánico: si los datos se acaban, lee ceros. Quien lo usa debe acotar
//! todo lo que decodifica (longitudes, magnitudes), porque unos datos dañados dan valores arbitrarios.

/// Bits de cada probabilidad.
const BITS_PROB: u32 = 11;
/// Probabilidad inicial: 1/2.
pub const PROB_INICIAL: u16 = 1 << (BITS_PROB - 1);
/// Velocidad de adaptación.
const DESPLAZA: u32 = 5;
const ARRIBA: u32 = 1 << 24;

/// Contexto: probabilidad de que el siguiente bit sea 0.
#[derive(Clone, Copy, Debug)]
pub struct Ctx(u16);

impl Default for Ctx {
    fn default() -> Self {
        Ctx(PROB_INICIAL)
    }
}

/// Codificador.
pub struct Codificador {
    bajo: u64,
    rango: u32,
    cache: u8,
    pendientes: u64,
    salida: Vec<u8>,
}

impl Default for Codificador {
    fn default() -> Self {
        Self::new()
    }
}

impl Codificador {
    pub fn new() -> Self {
        Codificador { bajo: 0, rango: u32::MAX, cache: 0, pendientes: 1, salida: Vec::new() }
    }

    fn desplaza_bajo(&mut self) {
        if self.bajo < 0xFF00_0000 || self.bajo > 0xFFFF_FFFF {
            let arrastre = (self.bajo >> 32) as u8;
            let mut b = self.cache;
            loop {
                self.salida.push(b.wrapping_add(arrastre));
                b = 0xFF;
                self.pendientes -= 1;
                if self.pendientes == 0 {
                    break;
                }
            }
            self.cache = ((self.bajo >> 24) & 0xFF) as u8;
        }
        self.pendientes += 1;
        self.bajo = (self.bajo & 0x00FF_FFFF) << 8;
    }

    fn normaliza(&mut self) {
        while self.rango < ARRIBA {
            self.rango <<= 8;
            self.desplaza_bajo();
        }
    }

    /// Codifica un bit con su contexto.
    #[inline]
    pub fn bit(&mut self, ctx: &mut Ctx, bit: bool) {
        let limite = (self.rango >> BITS_PROB) * ctx.0 as u32;
        if !bit {
            self.rango = limite;
            ctx.0 += ((1 << BITS_PROB) - ctx.0) >> DESPLAZA;
        } else {
            self.bajo += limite as u64;
            self.rango -= limite;
            ctx.0 -= ctx.0 >> DESPLAZA;
        }
        self.normaliza();
    }

    /// Codifica `n` bits sin contexto (probabilidad fija 1/2), del más alto al más bajo.
    pub fn directos(&mut self, valor: u32, n: u32) {
        for i in (0..n).rev() {
            self.rango >>= 1;
            if (valor >> i) & 1 == 1 {
                self.bajo += self.rango as u64;
            }
            self.normaliza();
        }
    }

    /// Termina y devuelve los bytes.
    pub fn termina(mut self) -> Vec<u8> {
        for _ in 0..5 {
            self.desplaza_bajo();
        }
        self.salida
    }
}

/// Decodificador.
pub struct Decodificador<'a> {
    datos: &'a [u8],
    pos: usize,
    rango: u32,
    codigo: u32,
}

impl<'a> Decodificador<'a> {
    pub fn new(datos: &'a [u8]) -> Self {
        let mut d = Decodificador { datos, pos: 0, rango: u32::MAX, codigo: 0 };
        for _ in 0..5 {
            d.codigo = (d.codigo << 8) | d.byte() as u32;
        }
        d
    }

    #[inline]
    fn byte(&mut self) -> u8 {
        let b = self.datos.get(self.pos).copied().unwrap_or(0);
        self.pos = self.pos.saturating_add(1);
        b
    }

    /// `true` si ya se pidió más de lo que había (datos truncados o dañados).
    pub fn agotado(&self) -> bool {
        self.pos > self.datos.len() + 4
    }

    fn normaliza(&mut self) {
        while self.rango < ARRIBA {
            self.rango <<= 8;
            self.codigo = (self.codigo << 8) | self.byte() as u32;
        }
    }

    /// Decodifica un bit con su contexto.
    #[inline]
    pub fn bit(&mut self, ctx: &mut Ctx) -> bool {
        let limite = (self.rango >> BITS_PROB) * ctx.0 as u32;
        let bit = if self.codigo < limite {
            self.rango = limite;
            ctx.0 += ((1 << BITS_PROB) - ctx.0) >> DESPLAZA;
            false
        } else {
            self.codigo -= limite;
            self.rango -= limite;
            ctx.0 -= ctx.0 >> DESPLAZA;
            true
        };
        self.normaliza();
        bit
    }

    /// Decodifica `n` bits sin contexto.
    pub fn directos(&mut self, n: u32) -> u32 {
        let mut v = 0u32;
        for _ in 0..n {
            self.rango >>= 1;
            let b = if self.codigo >= self.rango {
                self.codigo -= self.rango;
                1
            } else {
                0
            };
            v = (v << 1) | b;
            self.normaliza();
        }
        v
    }
}

/// Número sin signo con Exp-Golomb adaptativo: el prefijo (cuántos bits) usa contextos; el resto va directo.
/// `ctxs` fija el número de contextos del prefijo; el último se reutiliza. Valores hasta `2^24 - 2`.
pub struct Golomb<const N: usize> {
    pub ctxs: [Ctx; N],
}

/// Máximo de bits del prefijo (acota lo que lee un decodificador con datos dañados).
const MAX_PREFIJO: u32 = 24;

impl<const N: usize> Default for Golomb<N> {
    fn default() -> Self {
        Golomb { ctxs: [Ctx::default(); N] }
    }
}

impl<const N: usize> Golomb<N> {
    pub fn codifica(&mut self, c: &mut Codificador, valor: u32) {
        let v = valor.min((1 << MAX_PREFIJO) - 2) + 1;
        let n = 31 - v.leading_zeros();
        for i in 0..n {
            c.bit(&mut self.ctxs[(i as usize).min(N - 1)], true);
        }
        if n < MAX_PREFIJO {
            c.bit(&mut self.ctxs[(n as usize).min(N - 1)], false);
        }
        c.directos(v & ((1 << n) - 1), n);
    }

    pub fn decodifica(&mut self, d: &mut Decodificador) -> u32 {
        let mut n = 0;
        while n < MAX_PREFIJO && d.bit(&mut self.ctxs[(n as usize).min(N - 1)]) {
            n += 1;
        }
        let resto = d.directos(n);
        ((1u32 << n) | resto) - 1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Generador determinista para las pruebas.
    fn azar(semilla: &mut u32) -> u32 {
        *semilla ^= *semilla << 13;
        *semilla ^= *semilla >> 17;
        *semilla ^= *semilla << 5;
        *semilla
    }

    #[test]
    fn ida_y_vuelta_de_bits_numeros_y_directos() {
        let mut s = 12345u32;
        let mut bits = Vec::new();
        let mut numeros = Vec::new();
        for i in 0..20_000 {
            // Bits sesgados (para que haya compresión) y números de tamaños variados.
            bits.push(azar(&mut s) % 10 < if i % 3 == 0 { 1 } else { 8 });
            numeros.push(match azar(&mut s) % 4 {
                0 => 0,
                1 => azar(&mut s) % 4,
                2 => azar(&mut s) % 300,
                _ => azar(&mut s) % 5_000_000,
            });
        }
        let mut c = Codificador::new();
        let mut ctx = [Ctx::default(); 3];
        let mut g = Golomb::<6>::default();
        for (i, (&b, &n)) in bits.iter().zip(&numeros).enumerate() {
            c.bit(&mut ctx[i % 3], b);
            g.codifica(&mut c, n);
            c.directos(n & 0x1F, 5);
        }
        let datos = c.termina();
        assert!(datos.len() < 20_000 * 6, "debe comprimir algo: {}", datos.len());

        let mut d = Decodificador::new(&datos);
        let mut ctx = [Ctx::default(); 3];
        let mut g = Golomb::<6>::default();
        for (i, (&b, &n)) in bits.iter().zip(&numeros).enumerate() {
            assert_eq!(d.bit(&mut ctx[i % 3]), b, "bit {i}");
            assert_eq!(g.decodifica(&mut d), n, "número {i}");
            assert_eq!(d.directos(5), n & 0x1F);
        }
        assert!(!d.agotado());
    }

    #[test]
    fn bits_casi_seguros_ocupan_poco() {
        let mut c = Codificador::new();
        let mut ctx = Ctx::default();
        for _ in 0..100_000 {
            c.bit(&mut ctx, false);
        }
        assert!(c.termina().len() < 400);
    }

    #[test]
    fn datos_vacios_o_dañados_no_entran_en_panico() {
        for datos in [&[][..], &[0xFF; 3][..], &[0u8; 64][..], &[0xFF; 64][..]] {
            let mut d = Decodificador::new(datos);
            let mut g = Golomb::<4>::default();
            let mut ctx = Ctx::default();
            for _ in 0..1000 {
                let v = g.decodifica(&mut d);
                assert!(v < 1 << 25);
                d.bit(&mut ctx);
                d.directos(7);
            }
        }
    }
}
