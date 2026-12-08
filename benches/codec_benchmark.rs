use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use motor_audio::{Config, Quality, Encoder, Decoder};

fn generate_test_audio(samples: usize, sample_rate: u32) -> Vec<f32> {
    (0..samples)
        .map(|i| {
            let t = i as f32 / sample_rate as f32;
            ((2.0 * std::f32::consts::PI * 440.0 * t).sin() * 0.5)
        })
        .collect()
}

fn bench_encode_cinema(c: &mut Criterion) {
    let mut group = c.benchmark_group("encode_cinema");

    for size in [1024, 4096, 16384].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let samples = black_box(generate_test_audio(size, 48000));
            let mut encoder = Encoder::new(Config {
                quality: Quality::Cinema,
                sample_rate: 48000,
                channels: 2,
                buffer_size: 4096,
            });

            b.iter(|| encoder.encode(black_box(&samples)));
        });
    }
    group.finish();
}

fn bench_encode_balanced(c: &mut Criterion) {
    let mut group = c.benchmark_group("encode_balanced");

    for size in [1024, 4096, 16384].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let samples = black_box(generate_test_audio(size, 44100));
            let mut encoder = Encoder::new(Config {
                quality: Quality::Balanced,
                sample_rate: 44100,
                channels: 2,
                buffer_size: 4096,
            });

            b.iter(|| encoder.encode(black_box(&samples)));
        });
    }
    group.finish();
}

fn bench_encode_eco(c: &mut Criterion) {
    let mut group = c.benchmark_group("encode_eco");

    for size in [512, 2048, 8192].iter() {
        group.bench_with_input(BenchmarkId::from_parameter(size), size, |b, &size| {
            let samples = black_box(generate_test_audio(size, 22050));
            let mut encoder = Encoder::new(Config {
                quality: Quality::EcoBattery,
                sample_rate: 22050,
                channels: 1,
                buffer_size: 2048,
            });

            b.iter(|| encoder.encode(black_box(&samples)));
        });
    }
    group.finish();
}

fn bench_decode_cinema(c: &mut Criterion) {
    let samples = generate_test_audio(4096, 48000);
    let mut encoder = Encoder::new(Config {
        quality: Quality::Cinema,
        sample_rate: 48000,
        channels: 2,
        buffer_size: 4096,
    });
    let encoded = black_box(encoder.encode(&samples));

    c.bench_function("decode_cinema_4096", |b| {
        let mut decoder = Decoder::new(Config {
            quality: Quality::Cinema,
            sample_rate: 48000,
            channels: 2,
            buffer_size: 4096,
        });
        b.iter(|| decoder.decode(black_box(&encoded)));
    });
}

fn bench_roundtrip(c: &mut Criterion) {
    let mut group = c.benchmark_group("roundtrip");

    for size in [1024, 4096].iter() {
        group.bench_with_input(BenchmarkId::new("cinema", size), size, |b, &size| {
            let samples = black_box(generate_test_audio(size, 48000));
            let mut encoder = Encoder::new(Config {
                quality: Quality::Cinema,
                sample_rate: 48000,
                channels: 2,
                buffer_size: 4096,
            });
            let mut decoder = Decoder::new(Config {
                quality: Quality::Cinema,
                sample_rate: 48000,
                channels: 2,
                buffer_size: 4096,
            });

            b.iter(|| {
                let encoded = encoder.encode(black_box(&samples));
                decoder.decode(black_box(&encoded))
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_encode_cinema,
    bench_encode_balanced,
    bench_encode_eco,
    bench_decode_cinema,
    bench_roundtrip
);
criterion_main!(benches);
