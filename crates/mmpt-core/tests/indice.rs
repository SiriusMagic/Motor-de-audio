//! Pruebas del índice de biblioteca: búsqueda, erratas, facetas, órdenes, escaneo y daño.

use mmpt_core::indice::{escanea_cabecera, Builder, Index, IndexError, Song};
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

#[test]
fn busqueda_por_palabra_exacta_sin_tildes() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    assert_eq!(idx.len(), 5);
    // «canción» y «cancion» son la misma palabra para el índice.
    let ids = idx.search("cancion", &[]);
    let titulos: Vec<String> = ids.iter().map(|&i| idx.song(i).unwrap().title).collect();
    assert_eq!(titulos, vec!["Cancion de cuna".to_string(), "Canción del mar".to_string()]);
}

#[test]
fn ultima_palabra_admite_prefijo() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    let ids = idx.search("can", &[]);
    assert_eq!(ids.len(), 2, "«can» debe encontrar las dos canciones con «Can…»");
    let ids = idx.search("hips don", &[]);
    assert_eq!(ids.len(), 1);
}

#[test]
fn errata_de_una_o_dos_letras() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    let ids = idx.search("shakria", &[]);
    assert_eq!(ids.len(), 1, "«shakria» debe encontrar a Shakira");
    assert_eq!(idx.song(ids[0]).unwrap().artist, "Shakira");
    // Palabras de 3 letras o menos no admiten erratas: «qen» no encuentra a Queen.
    assert!(idx.search("qen", &[]).is_empty());
    assert!(idx.search_exacta("shakria", &[]).is_empty(), "la búsqueda exacta no corrige erratas");
    // De 4 a 5 letras, una errata: «qeen» sí encuentra a Queen.
    assert_eq!(idx.search("qeen", &[]).len(), 1);
}

#[test]
fn filtros_de_faceta_se_combinan_con_and() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    let rock = idx.search("", &["genero:7"]);
    assert_eq!(rock.len(), 2);
    let espanol_90 = idx.search("", &["idioma:spa", "decada:1990"]);
    let titulos: Vec<String> = espanol_90.iter().map(|&i| idx.song(i).unwrap().title).collect();
    assert_eq!(titulos.len(), 3, "las tres canciones en español son de los 90: {titulos:?}");
    assert!(idx.search("", &["clave:que:no:existe"]).is_empty());
    let shakira = idx.search("", &["artista:shakira"]);
    assert_eq!(shakira.len(), 1);
}

#[test]
fn ordenes_por_titulo_artista_y_fecha() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    let titulos = |ids: &[u32]| -> Vec<String> { ids.iter().map(|&i| idx.song(i).unwrap().title).collect() };
    let por_titulo = titulos(idx.by_title());
    let mut esperado = por_titulo.clone();
    esperado.sort_by_key(|t| t.to_lowercase());
    assert_eq!(por_titulo.first().map(String::as_str), Some("Bohemian Rhapsody"));
    assert_eq!(por_titulo.len(), 5);
    let por_fecha = titulos(idx.by_date());
    assert_eq!(por_fecha.first().map(String::as_str), Some("Bohemian Rhapsody"));
    assert_eq!(por_fecha.last().map(String::as_str), Some("Hips Don't Lie"));
    let por_artista = titulos(idx.by_artist());
    assert_eq!(por_artista.first().map(String::as_str), Some("Cancion de cuna"));
}

#[test]
fn busqueda_vacia_devuelve_todo_en_orden_de_titulo() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    assert_eq!(idx.search("", &[]), idx.by_title().to_vec());
    assert_eq!(idx.search_exacta("", &[]), idx.by_title().to_vec());
}

#[test]
fn sin_coincidencias_devuelve_vacio() {
    let bytes = biblioteca();
    let idx = Index::open(&bytes).unwrap();
    assert!(idx.search("zzzzqqqq", &[]).is_empty());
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
fn indice_danado_siempre_es_error_y_nunca_panic() {
    let bytes = biblioteca();
    for n in 0..bytes.len() {
        assert!(Index::open(&bytes[..n]).is_err(), "truncado a {n}");
    }
    for i in 0..bytes.len() {
        let mut copia = bytes.clone();
        copia[i] ^= 0x40;
        // El CRC cubre todo: cualquier alteración debe dar error.
        assert!(Index::open(&copia).is_err(), "alterado en {i}");
    }
}

#[test]
fn indice_vacio_es_valido() {
    let bytes = Builder::new().build().unwrap();
    let idx = Index::open(&bytes).unwrap();
    assert!(idx.is_empty());
    assert!(idx.search("algo", &[]).is_empty());
    assert!(matches!(Index::open(b"nope"), Err(IndexError::BadMagic)));
}
