"""Mide SQLite FTS5 con los mismos datos y consultas que el índice de biblioteca.

Herramienta de medición, no del motor. Uso:
  python3 fts5_mide.py <datos.tsv> <consultas.txt> <salida.db>
FTS5 no corrige erratas; por eso las consultas medidas son las mismas, sin erratas.
"""
import os
import sqlite3
import statistics
import sys
import time


def consulta_fts(texto: str) -> str:
    palabras = texto.split()
    if not palabras:
        return ""
    *previas, ultima = palabras
    partes = [f'"{p}"' for p in previas] + [f'"{ultima}"*']
    return " ".join(partes)


def main():
    datos, consultas_path, db_path = sys.argv[1], sys.argv[2], sys.argv[3]
    if os.path.exists(db_path):
        os.remove(db_path)
    t0 = time.perf_counter()
    con = sqlite3.connect(db_path)
    con.execute("CREATE VIRTUAL TABLE songs_fts USING fts5(title, artist, album, tokenize='unicode61 remove_diacritics 2')")
    filas = []
    with open(datos, encoding="utf-8") as f:
        for linea in f:
            c = linea.rstrip("\n").split("\t")
            if len(c) == 7:
                filas.append((c[0], c[1], c[2]))
    con.executemany("INSERT INTO songs_fts(title, artist, album) VALUES (?,?,?)", filas)
    con.commit()
    con.execute("INSERT INTO songs_fts(songs_fts) VALUES('optimize')")
    con.commit()
    construir = time.perf_counter() - t0
    con.close()
    print(f"canciones={len(filas)} tamano_bytes={os.path.getsize(db_path)} construir_s={construir:.3f}")

    frio = []
    for _ in range(5):
        t = time.perf_counter()
        c = sqlite3.connect(db_path)
        c.execute("SELECT count(*) FROM songs_fts WHERE songs_fts MATCH ?", ("cancion",)).fetchone()
        frio.append((time.perf_counter() - t) * 1000)
        c.close()
    print(f"arranque_frio_ms_mediana={statistics.median(frio):.2f}")

    con = sqlite3.connect(db_path)
    with open(consultas_path, encoding="utf-8") as f:
        for q in (l.strip() for l in f if l.strip()):
            fts = consulta_fts(q)
            tiempos = []
            n = 0
            for _ in range(40):
                t = time.perf_counter()
                n = con.execute("SELECT count(*) FROM songs_fts WHERE songs_fts MATCH ?", (fts,)).fetchone()[0]
                tiempos.append((time.perf_counter() - t) * 1e6)
            print(f"consulta={q!r} resultados={n} mediana_us={statistics.median(tiempos):.1f}")


if __name__ == "__main__":
    main()
