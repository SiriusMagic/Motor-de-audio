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

## Mejora del arranque en frío (CRC «slicing-by-8»)

Causa medida con `crates/mmpt-core/examples/arranque_mide.rs` (medianas de 15 ejecuciones):

| Etapa | Antes | Después |
|---|---|---|
| Leer el archivo (caché del SO) | 4,6 ms | 5,1 ms |
| CRC32 del archivo completo | 63,1 ms | 19,4 ms |
| Abrir (validar y construir estructuras, sin leer) | 68,1 ms total | 24,4 ms total |

El CRC pasó de un byte por vuelta a 8 bytes por vuelta (`v2::crc32`). El resultado es el mismo: vectores
conocidos y comparación con la versión lenta en todas las longitudes hasta 1000 bytes. El formato del
índice no cambió, y el índice de 200 000 canciones sigue abriendo.

Benchmark completo tras el cambio: arranque en frío **27,4 ms** (antes 76,3 ms). FTS5 sigue en 0,10 ms.
Las medidas de búsqueda no cambian, porque el CRC solo corre al abrir.

Lo que queda: el CRC de todo el archivo (~19 ms) y la lectura completa (~5 ms). Bajar más exige cambiar
la forma de verificar (CRC por sección y lectura parcial), que es una decisión de formato y no solo de código.

## Índice v2: arranque perezoso y verificación por sección

Formato GIDX v2 (ver cabecera de `crates/mmpt-core/src/indice/mod.rs`). Al abrir se leen solo la cabecera
y el directorio (167 bytes). Cada sección se lee y se verifica con su CRC la primera vez que la usa una
consulta. `verifica()` las comprueba todas. CRC en slicing-by-16.

Medición con `indice_bench` sobre 200 000 canciones, archivo en disco, caché del SO caliente:

| Medida | Índice v2 | FTS5 (SQLite 3.53) |
|---|---|---|
| Abrir (`abre_archivo` / `sqlite3.connect`), mediana | **0,0010 ms** | 0,0218 ms |
| Primera consulta «cancion», sin erratas, abriendo de nuevo | **1,07 ms** | 0,22 ms |
| Primera consulta «cancion», con erratas | 2,58 ms | no aplica (FTS5 no corrige erratas) |

Objetivo «apertura ≤ 0,10 ms»: **cumplido** (unas 20 veces por debajo de FTS5 en apertura).

La primera consulta **no** cumple la paridad con FTS5. La cuenta: TERM (0,09 MB) y POST (1,25 MB) se leen
y se verifican con CRC; el CRC es casi todo el coste (unos 0,7 ms de 1,07). La variante con erratas
además recorre el diccionario entero y carga ORDT (0,8 MB) para ordenar resultados.

Consultas ya calientes (sin cambios respecto de la versión anterior, la carga es única):

| Consulta | Resultados | Exacta, µs | FTS5, µs |
|---|---|---|---|
| cancion | 0 | 1,2 | 6,0 |
| ca | 32 227 | 1 411 | 3 466 |
| can | 786 | 17,9 | 67 |
| ro mi | 876 | 639 | 2 689 |
| la luna | 0 | 47 | 10 |
| bohemian ma | 0 | 0,9 | 1 773 |
| sol | 28 827 | 1 271 | 3 400 |
| zu | 25 846 | 1 128 | 2 932 |
| ventan | 586 | 12,9 | 58 |
| mor brebe | 27 | 40,7 | 87 |

Pendiente, según el dueño: bajar la primera consulta exige verificar POST por bloques en vez de por sección,
o aceptar ~1 ms. Medido por el mismo método en `indice_bench` (sección «Primera consulta»).
