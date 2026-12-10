use criterion::{criterion_group, criterion_main, Criterion};
use rustycli_core::{
    config::{Config, LocalFiles},
    engine::{Engine, Line, Stream},
};
use std::hint::black_box;
fn filtering(c: &mut Criterion) {
    let cfg = Config::load(&LocalFiles, &[]).unwrap();
    let profile = cfg.select(Some("cargo-build"), "", &[]).unwrap();
    let fixture = include_str!("../tests/fixtures/cargo/cargo-build-success.txt");
    let lines: Vec<_> = fixture.lines().cycle().take(10_000).collect();
    c.bench_function("cargo_build_10000_lines", |b| {
        b.iter(|| {
            let mut engine = Engine::new(profile, false).unwrap();
            let mut emit = |line| {
                black_box(line);
                Ok(())
            };
            for s in &lines {
                engine
                    .push(Line::new(Stream::Err, (*s).to_owned()), &mut emit)
                    .unwrap();
            }
            engine.finish(&mut emit).unwrap();
        })
    });
}
criterion_group!(benches, filtering);
criterion_main!(benches);
