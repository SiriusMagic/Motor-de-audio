//! Medición del índice: construye `biblioteca.idx` desde un TSV y mide arranque en frío y consultas.
//! Herramienta de medición, no forma parte de la app.
//!
//! Uso: cargo run --release -p mmpt-core --example indice_bench -- <datos.tsv> <consultas.txt> <salida.idx>

use std::{fs, time::Instant};

use mmpt_core::indice::{Builder, Index, Song};

fn mediana(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("uso: indice_bench <datos.tsv> <consultas.txt> <salida.idx>");
        std::process::exit(2);
    }
    let texto = fs::read_to_string(&args[1]).expect("leer datos");
    let mut b = Builder::new();
    let t0 = Instant::now();
    for linea in texto.lines() {
        let c: Vec<&str> = linea.split('\t').collect();
        if c.len() != 7 {
            continue;
        }
        let lang_bytes = c[5].as_bytes();
        b.add(Song {
            path: c[6].to_owned(),
            mtime: 0,
            hash: [0; 16],
            title: c[0].to_owned(),
            artist: c[1].to_owned(),
            album: c[2].to_owned(),
            year: c[3].parse().unwrap_or(0),
            genre: c[4].parse().unwrap_or(0),
            lang: [lang_bytes[0], lang_bytes[1], lang_bytes[2]],
            duration_frames: 44_100 * 200,
        });
    }
    let bytes = b.build().expect("construir");
    let construir = t0.elapsed().as_secs_f64();
    fs::write(&args[3], &bytes).expect("escribir");
    println!("canciones={} tamano_bytes={} construir_s={:.3}", texto.lines().count(), bytes.len(), construir);

    // Arranque en frío: leer el archivo y abrirlo, cinco veces.
    let mut frio = Vec::new();
    for _ in 0..5 {
        let t = Instant::now();
        let datos = fs::read(&args[3]).unwrap();
        let idx = Index::open_owned(datos).unwrap();
        frio.push(t.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(idx.len());
    }
    println!("arranque_frio_ms_mediana={:.2}", mediana(frio));

    let datos = fs::read(&args[3]).unwrap();
    let idx = Index::open_owned(datos).unwrap();
    let consultas = fs::read_to_string(&args[2]).expect("leer consultas");
    for q in consultas.lines().filter(|l| !l.trim().is_empty()) {
        let mut exacta = Vec::new();
        let mut erratas = Vec::new();
        let mut n_exacta = 0;
        let mut n_erratas = 0;
        for _ in 0..40 {
            let t = Instant::now();
            let r = idx.search_exacta(q, &[]);
            exacta.push(t.elapsed().as_secs_f64() * 1e6);
            n_exacta = r.len();
            let t = Instant::now();
            let r = idx.search(q, &[]);
            erratas.push(t.elapsed().as_secs_f64() * 1e6);
            n_erratas = r.len();
        }
        println!(
            "consulta={q:?} exacta_resultados={n_exacta} exacta_mediana_us={:.1} con_erratas_resultados={n_erratas} con_erratas_mediana_us={:.1}",
            mediana(exacta),
            mediana(erratas)
        );
    }
}
