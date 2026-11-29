//! Benchmarks for the URL risk check.
//!
//! By default these run against the tiny test fixture, which only shows the overhead around the model.
//! To measure the real model, point `RUSTYQR_RISK_MODEL_DIR` at the folder holding its files. Every
//! file in it is handed over, the same way the apps hand over what the model download put in place:
//!
//! ```text
//! RUSTYQR_RISK_MODEL_DIR=/path/to/model cargo bench -p rusty-qr-risk-model
//! ```

use std::hint::black_box;
use std::path::PathBuf;

use criterion::{criterion_group, criterion_main, Criterion};
use rusty_qr_core::risk::{ModelFiles, RiskChecker};
use rusty_qr_risk_model::risk_checker;

const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/tiny-bert");
const URLS: [&str; 3] = [
    "https://example.com",
    "http://paypa1-login.verify-account.xyz/secure?id=42",
    "https://kotlinlang.org/docs/multiplatform.html",
];

fn load() -> Result<(RiskChecker, String), Box<dyn std::error::Error>> {
    let dir = std::env::var_os("RUSTYQR_RISK_MODEL_DIR").map_or_else(|| PathBuf::from(FIXTURE), PathBuf::from);
    let mut files = ModelFiles::default();
    for entry in std::fs::read_dir(&dir)? {
        let path = entry?.path();
        if let (true, Some(name)) = (path.is_file(), path.file_name().and_then(|n| n.to_str())) {
            files.insert(name.to_owned(), std::fs::read(&path)?);
        }
    }
    let checker = risk_checker(files, 0.5)?;
    Ok((checker, dir.display().to_string()))
}

fn bench_assess(c: &mut Criterion) {
    let (checker, source) = match load() {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("risk benchmarks skipped: could not load the model: {error}");
            return;
        }
    };
    eprintln!("risk benchmarks use the model in {source}");
    let mut group = c.benchmark_group("assess");
    for url in URLS {
        group.bench_function(url, |b| b.iter(|| checker.assess(black_box(url))));
    }
    group.finish();
}

fn bench_load(c: &mut Criterion) {
    c.bench_function("load model", |b| b.iter(load));
}

criterion_group!(benches, bench_assess, bench_load);
criterion_main!(benches);
