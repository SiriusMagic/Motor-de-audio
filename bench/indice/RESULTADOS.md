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

## Opción 1: POST verificada por bloques de 16 KB

La sección POST se divide en bloques de 16 KB con un CRC por bloque. Cada bloque se lee y verifica solo
cuando una consulta lo necesita. La apertura no cambia: sigue leyendo solo 167 bytes.

Además se corrigió un fallo de la versión anterior: `busca` calculaba el rango de título (cargando ORDT
entera) aunque el resultado estuviera vacío o tuviera un solo elemento. Eso costaba ~1,3 ms en cada
búsqueda en frío.

Medición (200 000 canciones, misma metodología que arriba):

| Medida | Índice v2 con bloques | FTS5 (SQLite 3.53) |
|---|---|---|
| Abrir, mediana | **0,0010 ms** | 0,0308 ms |
| Primera consulta exacta «cancion» (abrir + buscar), mediana | **0,072 ms** | 0,265 ms |
| Primera consulta con erratas «cancion» | 1,86 ms | no aplica |

Primera consulta exacta: **cumple** (por debajo de FTS5). La primera consulta con erratas sigue siendo
más lenta: carga ORDT entera (0,8 MB) para ordenar los resultados.

Consultas calientes (exacta, µs; la variación entre ejecuciones es de ±30 %):

| Consulta | Resultados | Índice v2 | FTS5 |
|---|---|---|---|
| cancion | 0 | 1,2 | 6,0 |
| ca | 32 227 | 1 487 | 3 466 |
| can | 786 | 24 | 67 |
| ro mi | 876 | 656 | 2 689 |
| la luna | 0 | 37 | 10 |
| bohemian ma | 0 | 0,9 | 1 773 |
| sol | 28 827 | 1 843 | 3 400 |
| zu | 25 846 | 1 621 | 2 932 |
| ventan | 586 | 12,6 | 58 |
| mor brebe | 27 | 35 | 87 |

Pendiente: «la luna» y «ventan» en FTS5 son más rápidos en consultas con muy pocos resultados (ya era así
antes). Y el registro de canción (SONG, 20 MB) se verifica entero la primera vez que se pide una canción:
mismo problema, no está todavía por bloques.

## SONG también por bloques

SONG (20 MB con 200 000 canciones) pasa a bloques de 16 KB, igual que POST. Abrir una canción carga
solo los bloques de la tabla de desplazamientos que toca y el bloque del registro.

Medición (misma metodología):

| Medida | Índice | FTS5 |
|---|---|---|
| Abrir, mediana | 0,0010 ms | 0,0308 ms |
| Primera canción (abrir + leer el registro 0), mediana | **0,023 ms** | no aplica |
| Primera consulta exacta «cancion» (abrir + buscar), mediana | 0,077 ms | 0,265 ms |
| Primera consulta con erratas | 1,83 ms | no aplica |

Las consultas calientes no cambian dentro de la variación de la medida. Pendiente: la primera consulta con
erratas sigue cargando ORDT entera para ordenar los resultados.

## Ids en orden de título y erratas más rápidas

Dos cambios:
1. **Los ids se asignan en orden de título** al construir. Los resultados ordenados por id ya salen en
   orden de título, así que la sección ORDT (0,8 MB) desaparece y no hace falta cargarla para buscar.
   Es la idea de guardar una posición de título por registro, sin el coste de leer registros.
2. **La distancia de Levenshtein reutiliza sus búferes** (`texto::Acotada`). Antes cada término del
   diccionario reservaba dos vectores nuevos: ~400 000 asignaciones por búsqueda con erratas.

Medición (200 000 canciones, misma metodología):

| Medida | Antes | Ahora | FTS5 |
|---|---|---|---|
| Abrir, mediana | 0,0010 ms | 0,0011 ms | 0,0308 ms |
| Primera canción | 0,023 ms | 0,026 ms | no aplica |
| Primera consulta exacta «cancion» | 0,077 ms | 0,050 ms | 0,265 ms |
| Primera consulta con erratas «cancion» | 1,83 ms | **0,47 ms** | no aplica |
| Tamaño del archivo | 25,25 MB | 24,45 MB | 19,8 MB |

Consultas calientes (exacta, µs; antes → ahora; FTS5):

| Consulta | Resultados | Antes | Ahora | FTS5 |
|---|---|---|---|---|
| cancion | 0 | 1,2 | 0,8 | 6,0 |
| ca | 32 227 | 1 487 | 607 | 3 466 |
| can | 786 | 24 | 8,8 | 67 |
| ro mi | 876 | 656 | 622 | 2 689 |
| la luna | 0 | 37 | 37 | 10 |
| bohemian ma | 0 | 0,9 | 0,8 | 1 773 |
| sol | 28 827 | 1 843 | 539 | 3 400 |
| zu | 25 846 | 1 621 | 469 | 2 932 |
| ventan | 586 | 12,6 | 6,6 | 58 |
| mor brebe | 27 | 35 | 35 | 87 |

Con erratas, «cancion» pasa de 755 a 369 µs en caliente.

Pendiente: «la luna» y «ro mi» siguen siendo las más lentas en relación con FTS5 en consultas de pocos
resultados; no lo he atacado todavía.
