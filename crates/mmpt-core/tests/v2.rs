//! Pruebas de MMPT v2: ida y vuelta, tabla al inicio, añadir bloques, daño y robustez.

use mmpt_core::container::{self, Track, KIND_AUDIO, CODEC_GSBI};
use mmpt_core::v2::{self, AnyContainer, Block, Mmpt2, V2Error, BLOCK_CRITICAL, FLAG_TABLE_FIRST};

fn head() -> Vec<u8> {
    b"titulo=Prueba;artista=Nadie".to_vec()
}

fn trak() -> Vec<u8> {
    vec![1, 2, 44, 0xAC, 0x44, 0, 16]
}

fn audf() -> Vec<u8> {
    (0..4000u32).flat_map(|n| (n as u16).to_le_bytes()).collect()
}

fn blocks<'a>(h: &'a [u8], t: &'a [u8], a: &'a [u8]) -> Vec<Block<'a>> {
    vec![
        Block { ty: *b"HEAD", flags: BLOCK_CRITICAL, version: 1, payload: h },
        Block { ty: *b"TRAK", flags: BLOCK_CRITICAL, version: 1, payload: t },
        Block { ty: *b"AUDF", flags: BLOCK_CRITICAL, version: 1, payload: a },
    ]
}

fn sample() -> Vec<u8> {
    let (h, t, a) = (head(), trak(), audf());
    v2::write(v2::PROFILE_MUSIC, 0, &blocks(&h, &t, &a)).unwrap()
}

#[test]
fn crc32_vector_estandar() {
    assert_eq!(v2::crc32(b"123456789"), 0xCBF4_3926);
    assert_eq!(v2::crc32(b""), 0);
}

#[test]
fn ida_y_vuelta_con_tabla_al_final() {
    let (h, t, a) = (head(), trak(), audf());
    let bytes = v2::write(v2::PROFILE_MUSIC, 0, &blocks(&h, &t, &a)).unwrap();
    let c = Mmpt2::open(&bytes).unwrap();
    assert_eq!(c.profile(), v2::PROFILE_MUSIC);
    assert_eq!(c.blocks().len(), 3);
    assert_eq!(c.block(*b"HEAD").unwrap().payload, &h[..]);
    assert_eq!(c.block(*b"TRAK").unwrap().payload, &t[..]);
    assert_eq!(c.block(*b"AUDF").unwrap().payload, &a[..]);
    assert!(c.is_playable());
}

#[test]
fn tabla_al_inicio_para_streaming() {
    let (h, t, a) = (head(), trak(), audf());
    let bytes = v2::write(v2::PROFILE_MUSIC, FLAG_TABLE_FIRST, &blocks(&h, &t, &a)).unwrap();
    let c = Mmpt2::open(&bytes).unwrap();
    assert_eq!(c.flags() & FLAG_TABLE_FIRST, FLAG_TABLE_FIRST);
    assert_eq!(c.block(*b"AUDF").unwrap().payload, &a[..]);
}

#[test]
fn head_fuera_de_4kb_se_rechaza_al_escribir() {
    let grande = vec![7u8; 5000];
    let bloques = [Block { ty: *b"HEAD", flags: 0, version: 1, payload: &grande }];
    assert_eq!(v2::write(v2::PROFILE_MUSIC, 0, &bloques), Err(V2Error::HeadOutsideWindow));
}

#[test]
fn tipo_de_bloque_invalido_se_rechaza() {
    let p = [1u8];
    let bloques = [Block { ty: *b"ab c", flags: 0, version: 1, payload: &p }];
    assert_eq!(v2::write(v2::PROFILE_MUSIC, 0, &bloques), Err(V2Error::BadType));
}

#[test]
fn perfil_invalido_se_rechaza() {
    assert_eq!(v2::write(9, 0, &[]), Err(V2Error::BadProfile(9)));
}

#[test]
fn bloque_no_critico_desconocido_se_salta() {
    let (h, t, a) = (head(), trak(), audf());
    let extra = b"letra".to_vec();
    let mut bl = blocks(&h, &t, &a);
    bl.push(Block { ty: *b"LYRC", flags: 0, version: 1, payload: &extra });
    bl.push(Block { ty: *b"ZZZZ", flags: 0, version: 1, payload: &extra });
    let bytes = v2::write(v2::PROFILE_MUSIC, 0, &bl).unwrap();
    let c = Mmpt2::open(&bytes).unwrap();
    assert!(c.is_playable(), "un bloque no crítico desconocido no debe impedir reproducir");
}

#[test]
fn bloque_critico_desconocido_deja_la_pista_sin_reproducir() {
    let (h, t, a) = (head(), trak(), audf());
    let raro = b"x".to_vec();
    let mut bl = blocks(&h, &t, &a);
    bl.push(Block { ty: *b"QQQQ", flags: BLOCK_CRITICAL, version: 1, payload: &raro });
    let bytes = v2::write(v2::PROFILE_MUSIC, 0, &bl).unwrap();
    let c = Mmpt2::open(&bytes).unwrap();
    assert!(!c.is_playable());
    assert_eq!(c.unknown_critical(), vec![*b"QQQQ"]);
}

#[test]
fn anadir_bloque_no_toca_el_audio() {
    let original = sample();
    let c0 = Mmpt2::open(&original).unwrap();
    let audio_antes = c0.block(*b"AUDF").unwrap().payload.to_vec();

    let letra = b"[00:01] hola".to_vec();
    let nuevo = Block { ty: *b"LYRC", flags: 0, version: 1, payload: &letra };
    let anadido = v2::append(&original, &nuevo).unwrap();

    let c1 = Mmpt2::open(&anadido).unwrap();
    assert_eq!(c1.block(*b"AUDF").unwrap().payload, &audio_antes[..]);
    assert_eq!(c1.block(*b"LYRC").unwrap().payload, &letra[..]);
    assert_eq!(c1.blocks().len(), 4);
    assert!(c1.is_playable());
}

#[test]
fn open_any_lee_v1_y_v2() {
    let v2_bytes = sample();
    assert!(matches!(v2::open_any(&v2_bytes).unwrap(), AnyContainer::V2(_)));

    let pcm = mmpt_core::gosbi::Pcm {
        sample_rate: 44_100,
        channels: 2,
        bits: 16,
        samples: (0..2000).map(|n| (n % 300) - 150).collect(),
    };
    let track = Track {
        kind: KIND_AUDIO,
        codec: CODEC_GSBI,
        sample_rate: 44_100,
        channels: 2,
        bits: 16,
        payload: mmpt_core::gosbi::encode(&pcm).unwrap(),
    };
    let v1_bytes = container::write(&[track]).unwrap();
    match v2::open_any(&v1_bytes).unwrap() {
        AnyContainer::V1(c) => assert_eq!(c.tracks().len(), 1),
        AnyContainer::V2(_) => panic!("un archivo v1 no puede salir como v2"),
    }
}

#[test]
fn truncado_en_cada_longitud_da_error_sin_panic() {
    let bytes = sample();
    for n in 0..bytes.len() {
        let r = Mmpt2::open(&bytes[..n]);
        assert!(r.is_err(), "truncado a {n} bytes no debería abrir");
    }
}

#[test]
fn bytes_alterados_no_provocan_panic() {
    let bytes = sample();
    for i in 0..bytes.len() {
        for mask in [0x01u8, 0x80, 0xFF] {
            let mut copia = bytes.clone();
            copia[i] ^= mask;
            // Puede abrir o fallar; lo que no debe pasar es un panic.
            let _ = Mmpt2::open(&copia);
        }
    }
}

#[test]
fn dano_en_el_audio_se_detecta_por_crc() {
    let bytes = sample();
    let c = Mmpt2::open(&bytes).unwrap();
    let start = c.block(*b"AUDF").unwrap().payload.as_ptr() as usize - bytes.as_ptr() as usize;
    let mut copia = bytes.clone();
    copia[start + 100] ^= 0x10;
    match Mmpt2::open(&copia) {
        Err(V2Error::BadBlock { ty, .. }) => assert_eq!(ty, *b"AUDF"),
        otro => panic!("se esperaba error de CRC en AUDF, llegó {otro:?}"),
    }
}

#[test]
fn version_1_no_se_abre_como_v2() {
    let mut bytes = sample();
    bytes[4] = 1;
    assert_eq!(Mmpt2::open(&bytes), Err(V2Error::UnsupportedVersion(1)));
}

#[test]
fn entrada_basura_no_provoca_panic() {
    // Generador pseudoaleatorio determinista, sin dependencias.
    let mut semilla: u64 = 0x9E37_79B9_7F4A_7C15;
    for n in 0..3000usize {
        let mut datos = vec![0u8; n % 300];
        for b in datos.iter_mut() {
            semilla ^= semilla << 13;
            semilla ^= semilla >> 7;
            semilla ^= semilla << 17;
            *b = semilla as u8;
        }
        if datos.len() >= 6 {
            datos[..4].copy_from_slice(b"MMPT");
            datos[4] = 2;
            datos[5] = if n % 2 == 0 { 2 } else { 5 };
        }
        let _ = Mmpt2::open(&datos);
        let _ = v2::open_any(&datos);
    }
}
