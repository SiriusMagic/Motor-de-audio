//! Cuadro de vídeo YUV 4:2:0 de 8 bits, con borde alrededor para la compensación de movimiento.
//!
//! El área codificada se redondea a múltiplos de 16 (macrobloques). Alrededor se deja un borde de
//! [`BORDE`] píxeles (la mitad en croma) que copia el píxel más cercano del área codificada, así un vector
//! de movimiento puede apuntar un poco fuera de la imagen sin leer memoria ajena.

/// Borde de luma en píxeles (croma: la mitad).
pub const BORDE: usize = 48;

/// Un plano con borde.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plano {
    /// Ancho y alto del área codificada (sin borde).
    pub ancho: usize,
    pub alto: usize,
    pub borde: usize,
    pub paso: usize,
    pub datos: Vec<u8>,
}

impl Plano {
    pub fn new(ancho: usize, alto: usize, borde: usize, valor: u8) -> Self {
        let paso = ancho + 2 * borde;
        Plano { ancho, alto, borde, paso, datos: vec![valor; paso * (alto + 2 * borde)] }
    }

    /// Índice del píxel (x, y) del área codificada; admite coordenadas dentro del borde.
    #[inline]
    pub fn indice(&self, x: isize, y: isize) -> usize {
        ((y + self.borde as isize) as usize) * self.paso + (x + self.borde as isize) as usize
    }

    #[inline]
    pub fn px(&self, x: usize, y: usize) -> u8 {
        self.datos[(y + self.borde) * self.paso + x + self.borde]
    }

    #[inline]
    pub fn pon(&mut self, x: usize, y: usize, v: u8) {
        let i = (y + self.borde) * self.paso + x + self.borde;
        self.datos[i] = v;
    }

    /// Rellena el borde con el píxel más cercano del área codificada.
    pub fn extiende_borde(&mut self) {
        let (b, w, h, paso) = (self.borde, self.ancho, self.alto, self.paso);
        for y in b..b + h {
            let fila = y * paso;
            let izq = self.datos[fila + b];
            let der = self.datos[fila + b + w - 1];
            self.datos[fila..fila + b].fill(izq);
            self.datos[fila + b + w..fila + paso].fill(der);
        }
        let arriba = b * paso;
        for y in 0..b {
            self.datos.copy_within(arriba..arriba + paso, y * paso);
        }
        let abajo = (b + h - 1) * paso;
        for y in b + h..h + 2 * b {
            self.datos.copy_within(abajo..abajo + paso, y * paso);
        }
    }
}

/// Cuadro YUV 4:2:0: tamaño visible y planos codificados.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cuadro {
    /// Tamaño visible (par).
    pub ancho: usize,
    pub alto: usize,
    pub y: Plano,
    pub u: Plano,
    pub v: Plano,
}

/// Redondea hacia arriba a múltiplo de 16.
pub fn a16(n: usize) -> usize {
    n.div_ceil(16) * 16
}

impl Cuadro {
    /// Cuadro gris del tamaño visible dado (`ancho` y `alto` pares y mayores que cero).
    pub fn new(ancho: usize, alto: usize) -> Self {
        let (w, h) = (a16(ancho), a16(alto));
        Cuadro {
            ancho,
            alto,
            y: Plano::new(w, h, BORDE, 128),
            u: Plano::new(w / 2, h / 2, BORDE / 2, 128),
            v: Plano::new(w / 2, h / 2, BORDE / 2, 128),
        }
    }

    /// Copia un cuadro I420 compacto (Y de `ancho·alto`, luego U y V de un cuarto cada uno) al área
    /// codificada, repitiendo la última fila y columna hasta completar los macrobloques.
    pub fn desde_i420(ancho: usize, alto: usize, i420: &[u8]) -> Option<Self> {
        if ancho == 0 || alto == 0 || ancho % 2 != 0 || alto % 2 != 0 {
            return None;
        }
        let (cw, ch) = (ancho / 2, alto / 2);
        if i420.len() < ancho * alto + 2 * cw * ch {
            return None;
        }
        let mut c = Cuadro::new(ancho, alto);
        let (py, resto) = i420.split_at(ancho * alto);
        let (pu, pv) = resto.split_at(cw * ch);
        copia_plano(&mut c.y, py, ancho, alto);
        copia_plano(&mut c.u, pu, cw, ch);
        copia_plano(&mut c.v, &pv[..cw * ch], cw, ch);
        Some(c)
    }

    /// Escribe el área visible como I420 compacto.
    pub fn a_i420(&self, salida: &mut Vec<u8>) {
        salida.clear();
        for (p, w, h) in [
            (&self.y, self.ancho, self.alto),
            (&self.u, self.ancho / 2, self.alto / 2),
            (&self.v, self.ancho / 2, self.alto / 2),
        ] {
            for fila in 0..h {
                let i = p.indice(0, fila as isize);
                salida.extend_from_slice(&p.datos[i..i + w]);
            }
        }
    }

    /// Rellena los bordes de los tres planos.
    pub fn extiende_bordes(&mut self) {
        self.y.extiende_borde();
        self.u.extiende_borde();
        self.v.extiende_borde();
    }

    /// PSNR (dB) de la luma visible frente a otro cuadro del mismo tamaño.
    pub fn psnr_luma(&self, otro: &Cuadro) -> f64 {
        let mut suma = 0u64;
        for y in 0..self.alto {
            for x in 0..self.ancho {
                let d = self.y.px(x, y) as i64 - otro.y.px(x, y) as i64;
                suma += (d * d) as u64;
            }
        }
        if suma == 0 {
            return f64::INFINITY;
        }
        let mse = suma as f64 / (self.ancho * self.alto) as f64;
        10.0 * (255.0 * 255.0 / mse).log10()
    }
}

fn copia_plano(p: &mut Plano, origen: &[u8], w: usize, h: usize) {
    for y in 0..p.alto {
        let fy = y.min(h - 1);
        let fila = &origen[fy * w..fy * w + w];
        let i = p.indice(0, y as isize);
        p.datos[i..i + w].copy_from_slice(fila);
        let ultimo = fila[w - 1];
        p.datos[i + w..i + p.ancho].fill(ultimo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i420_ida_y_vuelta_y_relleno() {
        let (w, h) = (34, 18);
        let datos: Vec<u8> = (0..w * h + 2 * (w / 2) * (h / 2)).map(|i| (i * 7) as u8).collect();
        let c = Cuadro::desde_i420(w, h, &datos).unwrap();
        assert_eq!((c.y.ancho, c.y.alto, c.u.ancho), (48, 32, 24));
        let mut vuelta = Vec::new();
        c.a_i420(&mut vuelta);
        assert_eq!(vuelta, datos);
        // Relleno: repite la última columna y fila visibles.
        assert_eq!(c.y.px(40, 3), c.y.px(33, 3));
        assert_eq!(c.y.px(5, 31), c.y.px(5, 17));
        assert_eq!(c.psnr_luma(&c), f64::INFINITY);
    }

    #[test]
    fn tamaños_malos() {
        assert!(Cuadro::desde_i420(3, 2, &[0; 100]).is_none());
        assert!(Cuadro::desde_i420(0, 2, &[0; 100]).is_none());
        assert!(Cuadro::desde_i420(4, 4, &[0; 10]).is_none());
    }

    #[test]
    fn el_borde_copia_el_pixel_cercano() {
        let mut p = Plano::new(16, 16, 8, 0);
        for y in 0..16 {
            for x in 0..16 {
                p.pon(x, y, (x * 16 + y) as u8);
            }
        }
        p.extiende_borde();
        assert_eq!(p.datos[p.indice(-8, -8)], p.px(0, 0));
        assert_eq!(p.datos[p.indice(23, 5)], p.px(15, 5));
        assert_eq!(p.datos[p.indice(3, 23)], p.px(3, 15));
        assert_eq!(p.datos[p.indice(23, 23)], p.px(15, 15));
    }
}
