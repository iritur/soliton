//! Cross-check: parse kdl-rs's own example file, and that file repeated 512
//! times, and report MB/s — to confirm that the benchmark's kdl numbers are
//! the crate's normal speed and not an artefact of the generated text.
//! Result on the study's host: ~1.5 MB/s on both.
// SPDX-License-Identifier: Apache-2.0 OR MIT

use std::hint::black_box;
use std::time::Instant;

fn time_parse(label: &str, src: &str, rounds: usize) {
    let mut best = f64::INFINITY;
    for _ in 0..rounds {
        let start = Instant::now();
        let doc = kdl::KdlDocument::parse(black_box(src)).expect("parse");
        black_box(&doc);
        let secs = start.elapsed().as_secs_f64();
        if secs < best {
            best = secs;
        }
    }
    println!(
        "{label}: {} B, best of {rounds}: {:.1} µs — {:.2} MB/s",
        src.len(),
        best * 1e6,
        src.len() as f64 / best / 1e6
    );
}

fn main() {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "examples/Cargo.kdl".to_owned());
    let example = std::fs::read_to_string(&path).expect("read example");
    time_parse("kdl-rs example file", &example, 2000);

    let mut big = String::with_capacity(example.len() * 512);
    for i in 0..512 {
        big.push_str(&example.replace("package", &format!("package{i}")));
    }
    time_parse("example file × 512", &big, 30);
}
