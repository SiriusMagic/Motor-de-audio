//! Pruebas del índice de biblioteca: búsqueda, erratas, facetas, órdenes, arranque perezoso,
//! escaneo y daño.

use std::path::PathBuf;

use mmpt_core::indice::{escanea_cabecera, Builder, Index, IndexError, Song, DIR_LEN};
use mmpt_core::meta::head::Head;
use mmpt_core::v2::{self, Block, BLOCK_CRITICAL, PROFILE_MUSIC};

fn cancion(titulo: &str, artista: &str, year: u16, genre: u16, lang: &[u8; 3], path: &str) -> Song {
    Song {
        path: path.into(),
        mtime: 1_700_000_000,
        hash: [7; 16],
        title: titulo.into(),
        artist: artista.into(),
        album: "Álbum".into(),
        year,
        genre,
        lang: *lang,
        duration_frames: 44_100 * 200,
    }
}

fn biblioteca() -> Vec<u8> {
    let mut b = Builder::new();
    b.add(cancion("Hips Don't Lie", "Shakira", 2006, 7, b"eng", "/m/a.mmpt2"));
    b.add(cancion("Canción del mar", "Los Ángeles", 1995, 3, b"spa", "/m/b.mmpt2"));
    b.add(cancion("Cancion de cuna", "Ana Torres", 1991, 3, b"spa", "/m/c.mmpt2"));
    b.add(cancion("Bohemian Rhapsody", "Queen", 1975, 12, b"eng", "/m/d.mmpt2"));
    b.add(cancion("Rock en español", "Soda Stereo", 1992, 7, b"spa", "/m/e.mmpt2"));
    b.build().unwrap()
}

fn titulos(idx: &Index, ids: &[u32]) -> Vec<String> {
    ids.iter().map(|&i| idx.song(i).unwrap().unwrap().title).collect()
}

/// Índices de sección en el directorio: POST = 1, SONG = 3 (ver `indice/mod.rs`).
const POST: usize = 1;
const SONG: usize = 3;

/// Escribe `bytes` en un archivo temporal único y devuelve su ruta.
fn en_disco(nombre: &str, bytes: &[u8]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gidx-{}-{}", std::process::id(), nombre));
    std::fs::write(&dir, bytes).unwrap();
    dir
}

#[test]
fn busqueda_por_palabra_exacta_sin_tildes() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    assert_eq!(idx.len(), 5);
    // «canción» y «cancion» son la misma palabra para el índice.
    let ids = idx.search("cancion", &[]).unwrap();
    assert_eq!(titulos(&idx, &ids), vec!["Cancion de cuna".to_string(), "Canción del mar".to_string()]);
    assert!(idx.search("zzzzqqqq", &[]).unwrap().is_empty());
}

#[test]
fn busqueda_con_prefijo_y_varias_palabras() {
    let idx = Index::open(&biblioteca()).unwrap();
    assert_eq!(titulos(&idx, &idx.search("can", &[]).unwrap()).len(), 2);
    assert_eq!(titulos(&idx, &idx.search("hips don", &[]).unwrap()), vec!["Hips Don't Lie".to_string()]);
}

#[test]
fn erratas_solo_en_la_busqueda_con_erratas() {
    let idx = Index::open(&biblioteca()).unwrap();
    let ids = idx.search("shakria", &[]).unwrap();
    assert_eq!(ids.len(), 1);
    assert_eq!(idx.song(ids[0]).unwrap().unwrap().artist, "Shakira");
    assert!(idx.search("qen", &[]).unwrap().is_empty());
    assert!(idx.search_exacta("shakria", &[]).unwrap().is_empty(), "la búsqueda exacta no corrige erratas");
    assert_eq!(idx.search("qeen", &[]).unwrap().len(), 1);
}

#[test]
fn filtros_por_faceta_se_combinan_con_and() {
    let idx = Index::open(&biblioteca()).unwrap();
    assert_eq!(idx.search("", &["genero:7"]).unwrap().len(), 2);
    let espanol_90 = idx.search("", &["idioma:spa", "decada:1990"]).unwrap();
    assert_eq!(espanol_90.len(), 3);
    assert!(idx.search("", &["clave:que:no:existe"]).unwrap().is_empty());
    assert_eq!(idx.search("", &["artista:shakira"]).unwrap().len(), 1);
}

#[test]
fn ordenes_por_titulo_artista_y_fecha() {
    let idx = Index::open(&biblioteca()).unwrap();
    let por_titulo = titulos(&idx, idx.by_title().unwrap());
    let mut esperado = por_titulo.clone();
    esperado.sort_by_key(|t| t.to_lowercase());
    assert_eq!(por_titulo, esperado);
    let por_fecha = titulos(&idx, idx.by_date().unwrap());
    assert_eq!(por_fecha.first().map(String::as_str), Some("Bohemian Rhapsody"));
    let por_artista = titulos(&idx, idx.by_artist().unwrap());
    assert_eq!(por_artista.first().map(String::as_str), Some("Cancion de cuna"));
}

#[test]
fn busqueda_vacia_devuelve_todo_en_orden_de_titulo() {
    let idx = Index::open(&biblioteca()).unwrap();
    assert_eq!(idx.search("", &[]).unwrap(), idx.by_title().unwrap().to_vec());
    assert_eq!(idx.search_exacta("", &[]).unwrap(), idx.by_title().unwrap().to_vec());
}

#[test]
fn song_fuera_de_rango_es_none_no_error() {
    let idx = Index::open(&biblioteca()).unwrap();
    assert_eq!(idx.song(99).unwrap(), None);
}

#[test]
fn arranque_desde_archivo_no_carga_ninguna_seccion() {
    let bytes = biblioteca();
    let ruta = en_disco("arranque.idx", &bytes);
    let idx = Index::abre_archivo(&ruta).unwrap();
    assert_eq!(idx.len(), 5);
    assert_eq!(idx.secciones_cargadas(), 0, "al abrir no se lee ninguna sección");
    let ids = idx.search("cancion", &[]).unwrap();
    assert_eq!(ids.len(), 2);
    assert!(idx.secciones_cargadas() > 0, "la consulta carga solo lo que necesita");
    std::fs::remove_file(ruta).ok();
}

#[test]
fn archivo_y_memoria_dan_los_mismos_resultados() {
    let bytes = biblioteca();
    let ruta = en_disco("igual.idx", &bytes);
    let en_memoria = Index::open(&bytes).unwrap();
    let en_archivo = Index::abre_archivo(&ruta).unwrap();
    for consulta in ["cancion", "shakria", "rock", "", "sol"] {
        assert_eq!(en_memoria.search(consulta, &[]).unwrap(), en_archivo.search(consulta, &[]).unwrap());
    }
    assert_eq!(en_memoria.by_date().unwrap(), en_archivo.by_date().unwrap());
    en_archivo.verifica().unwrap();
    std::fs::remove_file(ruta).ok();
}

#[test]
fn escaneo_lee_solo_la_cabecera_de_los_primeros_4kb() {
    let head = Head { title: "Canción".into(), artist: "Nadie".into(), sample_rate: 48_000, channels: 2, bits: 16, ..Default::default() };
    let head_bytes = head.encode().unwrap();
    let audio = vec![9u8; 200_000];
    let bloques = [
        Block { ty: *b"HEAD", flags: BLOCK_CRITICAL, version: 1, payload: &head_bytes },
        Block { ty: *b"AUDF", flags: BLOCK_CRITICAL, version: 1, payload: &audio },
    ];
    let archivo = v2::write(PROFILE_MUSIC, 0, &bloques).unwrap();
    let prefijo = &archivo[..4096];
    let leido = escanea_cabecera(prefijo).expect("HEAD dentro de 4 KB");
    assert_eq!(leido.title, "Canción");
    assert_eq!(leido.sample_rate, 48_000);
    assert!(escanea_cabecera(&archivo[..20]).is_none());
}

#[test]
fn truncado_siempre_es_error_al_abrir() {
    let bytes = biblioteca();
    for n in 0..bytes.len() {
        assert!(Index::open(&bytes[..n]).is_err(), "truncado a {n}");
    }
}

#[test]
fn alterar_cualquier_byte_se_detecta_al_abrir_o_al_verificar() {
    let bytes = biblioteca();
    for i in 0..bytes.len() {
        let mut copia = bytes.clone();
        copia[i] ^= 0x40;
        match Index::open(&copia) {
            // Cabecera y directorio: el CRC del directorio lo cubre.
            Err(_) => {}
            // Dentro de una sección: su CRC falla en `verifica`, y las consultas no entran en pánico.
            Ok(idx) => {
                assert!(idx.verifica().is_err(), "alterado en {i} no se detectó");
                let _ = idx.search("cancion", &[]);
                let _ = idx.song(0);
            }
        }
    }
}

#[test]
fn seccion_danada_en_disco_falla_solo_al_usarla() {
    let mut bytes = biblioteca();
    // La última byte del archivo está en la última sección (ORDD).
    let ultimo = bytes.len() - 1;
    bytes[ultimo] ^= 0x01;
    let ruta = en_disco("danado.idx", &bytes);
    let idx = Index::abre_archivo(&ruta).expect("el directorio está sano");
    assert_eq!(idx.search("cancion", &[]).unwrap().len(), 2, "las secciones sanas siguen funcionando");
    assert_eq!(idx.by_date().unwrap_err(), IndexError::BadCrc);
    assert!(idx.verifica().is_err());
    std::fs::remove_file(ruta).ok();
}

#[test]
fn indice_vacio_es_valido() {
    let bytes = Builder::new().build().unwrap();
    assert!(bytes.len() >= DIR_LEN);
    let idx = Index::open(&bytes).unwrap();
    assert!(idx.is_empty());
    assert!(idx.search("algo", &[]).unwrap().is_empty());
    idx.verifica().unwrap();
    assert!(matches!(Index::open(b"nope"), Err(IndexError::BadMagic)));
}

/// Índice con muchos términos: POST ocupa varios bloques de `POST_BLOQUE`. «aaaprimero» es el
/// primer término (su lista está en el bloque 0) y «zz019999» el último (su lista está al final).
fn biblioteca_grande() -> Vec<u8> {
    let mut b = Builder::new();
    b.add(cancion("aaaprimero", "", 0, 0, b"spa", "/m/primero.mmpt2"));
    for i in 0..20_000u32 {
        b.add(cancion(&format!("zz{i:06}"), "", 0, 0, b"spa", "/m/x.mmpt2"));
    }
    b.build().unwrap()
}

#[test]
fn post_se_verifica_por_bloque_y_solo_lo_que_se_usa() {
    let bytes = biblioteca_grande();
    let ruta = en_disco("bloques.idx", &bytes);
    let idx = Index::abre_archivo(&ruta).unwrap();
    assert_eq!(idx.bloques_cargados(POST), 0);

    assert_eq!(idx.search_exacta("aaaprimero", &[]).unwrap().len(), 1);
    let totales = idx.bloques_totales(POST);
    assert!(totales >= 3, "el índice de prueba debe tener varios bloques de POST, tiene {totales}");
    assert_eq!(idx.bloques_cargados(POST), 1, "una palabra en el bloque 0 carga solo ese bloque");
    std::fs::remove_file(ruta).ok();
}

#[test]
fn dano_en_el_ultimo_bloque_solo_rompe_lo_que_lo_usa() {
    let mut bytes = biblioteca_grande();
    // Localiza POST con el directorio: entrada 1, desplazamiento u64 en el byte 16 + 21 + 1.
    let post_off = u64::from_le_bytes(bytes[38..46].try_into().unwrap()) as usize;
    let post_len = u64::from_le_bytes(bytes[46..54].try_into().unwrap()) as usize;
    let nb = u32::from_le_bytes(bytes[post_off..post_off + 4].try_into().unwrap()) as usize;
    let cabecera = 4 + 4 * nb;
    // Último byte de los datos de POST: pertenece al último bloque.
    let ultimo = post_off + post_len - 1;
    assert!(ultimo >= post_off + cabecera);
    bytes[ultimo] ^= 0x01;

    let ruta = en_disco("dano-bloque.idx", &bytes);
    let idx = Index::abre_archivo(&ruta).expect("el directorio y las cabeceras están sanos");
    assert_eq!(idx.search_exacta("aaaprimero", &[]).unwrap().len(), 1, "el bloque 0 está sano");
    assert_eq!(idx.search_exacta("zz019999", &[]).unwrap_err(), IndexError::BadCrc);
    assert!(idx.verifica().is_err());
    std::fs::remove_file(ruta).ok();
}

#[test]
fn song_carga_solo_el_bloque_que_necesita() {
    let bytes = biblioteca_grande();
    let ruta = en_disco("song-bloques.idx", &bytes);
    let idx = Index::abre_archivo(&ruta).unwrap();
    assert_eq!(idx.song(0).unwrap().unwrap().title, "aaaprimero");
    let totales = idx.bloques_totales(SONG);
    assert!(totales >= 3, "SONG debe tener varios bloques, tiene {totales}");
    // Dos bloques: el del número de canciones (al principio de SONG) y el del registro 0, que va
    // después de la tabla de desplazamientos (~80 KB con 20 000 canciones).
    assert_eq!(idx.bloques_cargados(SONG), 2, "la consulta carga solo los bloques que toca");
    assert!(idx.bloques_cargados(SONG) < totales);
    std::fs::remove_file(ruta).ok();
}

#[test]
fn dano_en_el_ultimo_registro_solo_rompe_esa_cancion() {
    let mut bytes = biblioteca_grande();
    // Localiza SONG con el directorio: entrada 3 (byte 16 + 3·21 + 1 = 80 para el desplazamiento).
    let base = 16 + 3 * 21;
    let song_off = u64::from_le_bytes(bytes[base + 1..base + 9].try_into().unwrap()) as usize;
    let song_len = u64::from_le_bytes(bytes[base + 9..base + 17].try_into().unwrap()) as usize;
    // Último byte de SONG: pertenece al último registro.
    bytes[song_off + song_len - 1] ^= 0x01;

    let ruta = en_disco("dano-song.idx", &bytes);
    let idx = Index::abre_archivo(&ruta).expect("el directorio y las cabeceras están sanos");
    assert!(idx.song(0).unwrap().is_some(), "el registro 0 está sano");
    assert_eq!(idx.song(20_000).unwrap_err(), IndexError::BadCrc);
    assert!(idx.verifica().is_err());
    std::fs::remove_file(ruta).ok();
}
