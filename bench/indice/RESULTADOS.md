# Resultados del índice (fase 3)

Biblioteca sintética de 200 000 canciones (`genera.py`, no committed; 13 MB de TSV).
Máquina: contenedor de desarrollo, `cargo run --release`. Medianas de 40 ejecuciones por consulta.

| Medida | Índice propio | FTS5 (SQLite 3.53) |
|---|---|---|
| Tamaño | 25 226 715 B | 19 820 544 B |
| Construcción | 4,59 s | 0,64 s |
| Arranque en frío (mediana) | 76,3 ms | 0,10 ms |

Búsqueda exacta (µs, mediana). Resultados idénticos en número a FTS5 en las 10 consultas.

| Consulta | Resultados | Propio | FTS5 |
|---|---|---|---|
| cancion | 0 | 0,7 | 6,0 |
| ca | 32 227 | 1 461 | 3 466 |
| can | 786 | 16 | 67 |
| ro mi | 876 | 599 | 2 689 |
| la luna | 0 | 31 | 10 |
| bohemian ma | 0 | 0,8 | 1 773 |
| sol | 28 827 | 1 335 | 3 400 |
| zu | 25 846 | 1 150 | 2 932 |
| ventan | 586 | 12 | 58 |
| mor brebe | 27 | 31 | 87 |

Nota: la columna «Propio» usa `search_exacta` (sin erratas), para comparar con FTS5 en igualdad de condiciones.
La búsqueda con erratas (`search`) da, en mediana: cancion 666 µs (4 041 resultados), la luna 415 µs (342), bohemian ma 548 µs (0), ca 1 451 µs (32 227), ro mi 598 µs (876). FTS5 no busca erratas, así que no hay columna comparable.

Conclusión: el criterio de la fase 3 no se cumple en arranque en frío. En búsqueda gana en
consultas de muchos resultados y pierde en las de pocos.
