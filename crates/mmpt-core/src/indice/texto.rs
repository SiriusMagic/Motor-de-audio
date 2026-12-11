//! Normalización de texto para el índice: minúsculas, sin tildes, sin signos.
//! Solo se ocupa del latín con tildes habituales en español, francés y portugués.

/// Pasa a minúsculas, quita tildes y diéresis y cambia los signos por espacios.
pub fn normaliza(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let base = match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            c if c.is_alphanumeric() => c,
            _ => ' ',
        };
        out.push(base);
    }
    out
}

/// Palabras de un texto ya normalizado.
pub fn palabras(s: &str) -> Vec<String> {
    normaliza(s).split_whitespace().map(str::to_owned).collect()
}

/// Distancia de Levenshtein entre dos textos, si es `<= max`; `None` si supera `max`.
///
/// Corta en cuanto la fila entera ya supera `max`, así que el coste es acotado.
pub fn distancia_acotada(a: &str, b: &str, max: usize) -> Option<usize> {
    Acotada::nueva(a, max).distancia(b)
}

/// Distancia de Levenshtein acotada con búfers reutilizables: la palabra buscada se convierte a
/// caracteres una sola vez, y cada término del diccionario no reserva memoria nueva.
pub struct Acotada {
    a: Vec<char>,
    b: Vec<char>,
    fila: Vec<usize>,
    max: usize,
}

impl Acotada {
    pub fn nueva(a: &str, max: usize) -> Self {
        Acotada { a: a.chars().collect(), b: Vec::new(), fila: Vec::new(), max }
    }

    /// Distancia entre la palabra buscada y `b`, si es `<= max`.
    pub fn distancia(&mut self, b: &str) -> Option<usize> {
        self.b.clear();
        self.b.extend(b.chars());
        if self.a.len().abs_diff(self.b.len()) > self.max {
            return None;
        }
        self.fila.clear();
        self.fila.extend(0..=self.b.len());
        for (i, ca) in self.a.iter().enumerate() {
            let mut anterior_diag = self.fila[0];
            self.fila[0] = i + 1;
            let mut minimo = self.fila[0];
            for (j, cb) in self.b.iter().enumerate() {
                let coste = usize::from(ca != cb);
                let nuevo = (self.fila[j + 1] + 1).min(self.fila[j] + 1).min(anterior_diag + coste);
                anterior_diag = self.fila[j + 1];
                self.fila[j + 1] = nuevo;
                minimo = minimo.min(nuevo);
            }
            if minimo > self.max {
                return None;
            }
        }
        let d = self.fila[self.b.len()];
        (d <= self.max).then_some(d)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quita_tildes_y_signos() {
        assert_eq!(palabras("¡Canción, de MÚSICA!"), vec!["cancion", "de", "musica"]);
        assert_eq!(palabras("Ñandú & çà"), vec!["nandu", "ca"]);
    }

    #[test]
    fn levenshtein_acotado() {
        assert_eq!(distancia_acotada("shakira", "shakria", 2), Some(2));
        assert_eq!(distancia_acotada("rock", "rock", 0), Some(0));
        assert_eq!(distancia_acotada("rock", "roca", 0), None);
        assert_eq!(distancia_acotada("abc", "xyzzyq", 2), None);
    }
}
