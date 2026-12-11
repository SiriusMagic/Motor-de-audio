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
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > max {
        return None;
    }
    let mut fila: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut anterior_diag = fila[0];
        fila[0] = i + 1;
        let mut minimo = fila[0];
        for (j, cb) in b.iter().enumerate() {
            let coste = if ca == cb { 0 } else { 1 };
            let nuevo = (fila[j + 1] + 1).min(fila[j] + 1).min(anterior_diag + coste);
            anterior_diag = fila[j + 1];
            fila[j + 1] = nuevo;
            minimo = minimo.min(nuevo);
        }
        if minimo > max {
            return None;
        }
    }
    let d = fila[b.len()];
    (d <= max).then_some(d)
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
