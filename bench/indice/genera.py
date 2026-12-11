"""Genera una biblioteca sintética para medir el índice. Herramienta de medición, no del motor.

Uso: python3 genera.py <canciones> <salida.tsv> [semilla]
Columnas: título, artista, álbum, año, género, idioma, ruta (separadas por tabulador).
"""
import random
import sys

SILABAS = ["ca", "ro", "mi", "la", "no", "ver", "tan", "sol", "lu", "ma", "be", "ti", "ke", "zu",
           "ba", "pe", "do", "fi", "gar", "ven", "on", "ta", "ri", "se", "qui", "la", "mor", "bre"]
ACENTOS = {"a": "á", "e": "é", "i": "í", "o": "ó", "u": "ú", "n": "ñ"}


def palabra(rng, minimo=1, maximo=3):
    n = rng.randint(minimo, maximo)
    w = "".join(rng.choice(SILABAS) for _ in range(n))
    if rng.random() < 0.2:
        # Acento en la primera vocal que aparezca.
        for i, c in enumerate(w):
            if c in ACENTOS:
                w = w[:i] + ACENTOS[c] + w[i + 1:]
                break
    return w


def main():
    total = int(sys.argv[1])
    salida = sys.argv[2]
    rng = random.Random(int(sys.argv[3]) if len(sys.argv) > 3 else 42)
    vocabulario = [palabra(rng) for _ in range(20_000)]
    artistas = [" ".join(palabra(rng, 1, 2).capitalize() for _ in range(rng.randint(1, 2))) for _ in range(5_000)]
    albumes = [" ".join(rng.choice(vocabulario) for _ in range(rng.randint(1, 3))) for _ in range(10_000)]
    with open(salida, "w", encoding="utf-8") as f:
        for i in range(total):
            # Zipf aproximado: las palabras frecuentes son más comunes.
            pesos = min(int(rng.paretovariate(1.2)), 20_000) - 1
            titulo = " ".join(vocabulario[max(0, min(pesos, 19_999))] for _ in range(rng.randint(1, 4)))
            artista = rng.choice(artistas)
            album = rng.choice(albumes)
            ano = rng.randint(1960, 2026)
            genero = rng.randint(0, 40)
            idioma = rng.choice(["spa", "eng", "fra", "por"])
            ruta = f"/musica/{i:07d}.mmpt2"
            f.write("\t".join([titulo, artista, album, str(ano), str(genero), idioma, ruta]) + "\n")


if __name__ == "__main__":
    main()
