//! Pruebas de los módulos de bloque (`meta`): ida y vuelta, longitudes, daño y cifras conocidas.

use mmpt_core::gosbi::{self, Pcm};
use mmpt_core::meta::{hash, head::Head, loud, lyrc, orig, pict, seek::SeekTable, tags::Tags, trak::Trak};

/// Recorre todas las truncaciones y alteraciones de un bloque y comprueba que nunca hay `panic`.
fn no_panic_con_dano(bytes: &[u8], decodifica: impl Fn(&[u8]) -> bool) {
    for n in 0..bytes.len() {
        let _ = decodifica(&bytes[..n]);
    }
    for i in 0..bytes.len() {
        let mut copia = bytes.to_vec();
        copia[i] ^= 0xFF;
        let _ = decodifica(&copia);
    }
}

#[test]
fn md5_vectores_de_rfc_1321() {
    let hex = |d: [u8; 16]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    assert_eq!(hex(hash::md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(hex(hash::md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(
        hex(hash::md5(b"The quick brown fox jumps over the lazy dog")),
        "9e107d9d372bb6826bd81d3542a419d6"
    );
}

#[test]
fn trak_ida_y_vuelta_y_longitud() {
    let t = Trak { kind: 1, codec: 1, channels: 2, sample_rate: 96_000, bits: 24, lang: *b"spa" };
    let b = t.encode();
    assert_eq!(b.len(), 11);
    assert_eq!(Trak::decode(&b).unwrap(), t);
    assert!(Trak::decode(&b[..10]).is_err());
    assert!(Trak::decode(&[b.as_slice(), &[0]].concat()).is_err());
    no_panic_con_dano(&b, |d| Trak::decode(d).is_ok());
}

#[test]
fn head_tamano_fijo_e_ida_y_vuelta() {
    let h = Head {
        title: "Canción de prueba".into(),
        artist: "Nadie".into(),
        album: "Álbum".into(),
        duration_frames: 44_100 * 180,
        sample_rate: 44_100,
        channels: 2,
        bits: 16,
        year: 2026,
        genre_id: 7,
        lang: *b"spa",
        modules: 0b1011,
    };
    let b = h.encode().unwrap();
    assert_eq!(b.len(), 1024);
    assert!(b.len() <= 4096);
    assert_eq!(Head::decode(&b).unwrap(), h);
    no_panic_con_dano(&b, |d| Head::decode(d).is_ok());
}

#[test]
fn head_rechaza_texto_demasiado_largo() {
    let h = Head { title: "x".repeat(256), ..Default::default() };
    assert!(h.encode().is_err());
}

#[test]
fn tags_ida_y_vuelta_y_daño() {
    let t = Tags {
        entries: vec![
            ("TITLE".into(), "Canción".into()),
            ("ARTIST".into(), "Nadie".into()),
            ("LYRICS".into(), "línea uno\nlínea dos".into()),
        ],
    };
    let b = t.encode().unwrap();
    assert_eq!(Tags::decode(&b).unwrap(), t);
    no_panic_con_dano(&b, |d| Tags::decode(d).is_ok());
    assert!(Tags::decode(&[b.as_slice(), &[9]].concat()).is_err());
}

#[test]
fn tags_rechaza_clave_vacia() {
    let t = Tags { entries: vec![(String::new(), "x".into())] };
    assert!(t.encode().is_err());
}

#[test]
fn imagen_y_miniatura_ida_y_vuelta() {
    let p = pict::Picture { role: pict::ROL_PORTADA, mime: "image/png".into(), data: vec![1, 2, 3, 4, 5] };
    let b = p.encode().unwrap();
    assert_eq!(pict::Picture::decode(&b).unwrap(), p);
    no_panic_con_dano(&b, |d| pict::Picture::decode(d).is_ok());
    let miniatura: pict::Thumbnail = pict::Picture { role: 0, mime: "image/jpeg".into(), data: vec![9; 300] };
    assert_eq!(pict::Picture::decode(&miniatura.encode().unwrap()).unwrap(), miniatura);
}

#[test]
fn letras_por_linea_y_palabra() {
    let l = lyrc::Lyrics {
        lang: *b"spa",
        lines: vec![
            lyrc::Line {
                start_ms: 1000,
                text: "hola mundo".into(),
                words: vec![
                    lyrc::Word { start_ms: 1000, text: "hola".into() },
                    lyrc::Word { start_ms: 1400, text: "mundo".into() },
                ],
            },
            lyrc::Line { start_ms: 2500, text: "sin palabras".into(), words: vec![] },
        ],
    };
    let b = l.encode().unwrap();
    assert_eq!(lyrc::Lyrics::decode(&b).unwrap(), l);
    no_panic_con_dano(&b, |d| lyrc::Lyrics::decode(d).is_ok());
}

#[test]
fn orig_es_texto() {
    let b = orig::encode("AAC (M4A), con pérdida");
    assert_eq!(orig::decode(&b).unwrap(), "AAC (M4A), con pérdida");
    assert!(orig::decode(&[0xFF, 0xFE]).is_err());
}

#[test]
fn seek_ordenado_e_ida_y_vuelta() {
    let s = SeekTable { points: vec![(0, 0), (4096, 12_345), (8192, 24_680)] };
    let b = s.encode().unwrap();
    assert_eq!(SeekTable::decode(&b).unwrap(), s);
    no_panic_con_dano(&b, |d| SeekTable::decode(d).is_ok());
    let desordenado = SeekTable { points: vec![(10, 0), (5, 1)] };
    assert!(desordenado.encode().is_err());
}

#[test]
fn hash_del_pcm_es_estable_y_cambia_con_el_audio() {
    let pcm = Pcm { sample_rate: 44_100, channels: 1, bits: 16, samples: (0..1000).map(|n| n - 500).collect() };
    let b = hash::encode(&pcm);
    assert_eq!(hash::decode(&b).unwrap(), hash::pcm_md5(&pcm));
    let mut otro = pcm.clone();
    otro.samples[500] += 1;
    assert_ne!(hash::pcm_md5(&otro), hash::pcm_md5(&pcm));
}

#[test]
fn sonoridad_silencio_y_pico() {
    let silencio = Pcm { sample_rate: 48_000, channels: 2, bits: 16, samples: vec![0; 48_000 * 2] };
    let l = loud::measure(&silencio);
    assert_eq!(l.integrated_lufs, loud::SILENCIO_LUFS);
    assert!(l.sample_peak_dbfs <= -119.0);

    let media = 16_384;
    let tono: Vec<i32> = (0..48_000)
        .flat_map(|n| {
            let v = ((n as f64) * 1000.0 * std::f64::consts::TAU / 48_000.0).sin() * media as f64;
            [v as i32, v as i32]
        })
        .collect();
    let pcm = Pcm { sample_rate: 48_000, channels: 2, bits: 16, samples: tono };
    let l = loud::measure(&pcm);
    // Pico de muestra: media escala = 0,5 → -6,02 dBFS.
    assert!((l.sample_peak_dbfs - (-6.02)).abs() < 0.05, "pico {}", l.sample_peak_dbfs);
    assert!(l.integrated_lufs > -40.0 && l.integrated_lufs < 0.0, "LUFS {}", l.integrated_lufs);
    // Ganancia de pista: objetivo menos medida.
    assert!((l.track_gain_db - (loud::OBJETIVO_LUFS as f32 - l.integrated_lufs)).abs() < 1e-3);

    let b = l.encode();
    assert_eq!(loud::Loudness::decode(&b).unwrap(), l);
    no_panic_con_dano(&b, |d| loud::Loudness::decode(d).is_ok());
}

#[test]
fn sonoridad_sube_seis_decibelios_con_el_doble_de_amplitud() {
    let base: Vec<i32> = (0..96_000)
        .flat_map(|n| {
            let v = ((n as f64) * 1000.0 * std::f64::consts::TAU / 48_000.0).sin() * 2000.0;
            [v as i32, v as i32]
        })
        .collect();
    let doble: Vec<i32> = base.iter().map(|&s| s * 2).collect();
    let a = loud::measure(&Pcm { sample_rate: 48_000, channels: 2, bits: 16, samples: base });
    let b = loud::measure(&Pcm { sample_rate: 48_000, channels: 2, bits: 16, samples: doble });
    assert!(((b.integrated_lufs - a.integrated_lufs) - 6.02).abs() < 0.05);
}

#[test]
fn gosbi_indice_de_bloques() {
    let frames = 4096 * 3 + 17;
    let pcm = Pcm { sample_rate: 44_100, channels: 2, bits: 16, samples: vec![5; frames * 2] };
    let (bytes, index) = gosbi::encode_indexed(&pcm).unwrap();
    assert_eq!(index.len(), 4);
    assert_eq!(index[0], (0, 0));
    assert_eq!(index[1].0, 4096);
    assert!(index[1].1 > 0);
    assert_eq!(gosbi::decode(&bytes).unwrap(), pcm);
}
