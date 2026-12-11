//! Mide las etapas del arranque en frío del índice: lectura, CRC y estructuras.
//! Uso: cargo run --release -p mmpt-core --example arranque_mide -- <biblioteca.idx>
use std::time::Instant;

fn mediana(mut v: Vec<f64>) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn main() {
    let ruta = std::env::args().nth(1).expect("ruta del índice");
    let corridas = 15;
    let (mut t_lee, mut t_crc, mut t_todo) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..corridas {
        let t = Instant::now();
        let bytes = std::fs::read(&ruta).unwrap();
        t_lee.push(t.elapsed().as_secs_f64() * 1e3);

        let t = Instant::now();
        let c = mmpt_core::v2::crc32(&bytes);
        t_crc.push(t.elapsed().as_secs_f64() * 1e3);
        std::hint::black_box(c);

        let t = Instant::now();
        let idx = mmpt_core::indice::Index::open_owned(bytes).unwrap();
        t_todo.push(t.elapsed().as_secs_f64() * 1e3);
        std::hint::black_box(idx.len());
    }
    println!("lectura_ms={:.2} crc_ms={:.2} open_total_ms={:.2}", mediana(t_lee), mediana(t_crc), mediana(t_todo));
}
