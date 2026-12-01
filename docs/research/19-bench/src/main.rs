// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Native Rust counterpart for Study 19 dev-scripting benchmarks.
//! Represents a pre-compiled `tools/xtask` subcommand running on the host.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

fn walk_toml(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str == "target" || name_str == ".git" || name_str == "16-bench" || name_str == "19-bench" {
            continue;
        }
        if path.is_dir() {
            walk_toml(&path, out);
        } else if path.extension().and_then(|e| e.to_str()) == Some("toml") {
            out.push(path);
        }
    }
}

fn percentiles(mut vals: Vec<f64>) -> (f64, f64, f64, f64) {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    let sum: f64 = vals.iter().sum();
    let mean = sum / n as f64;
    let p50 = vals[n / 2];
    let p95 = vals[(n * 95) / 100];
    let p99 = vals[(n * 99) / 100];
    (mean, p50, p95, p99)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mode = args.get(1).map(String::as_str).unwrap_or("noop");
    match mode {
        "noop" => {}
        "subproc" => {
            let n: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(50);
            for _ in 0..n {
                let status = Command::new("/usr/bin/true")
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status()
                    .expect("spawn /usr/bin/true");
                assert!(status.success());
            }
        }
        "tsv" => {
            let path = args.get(2).expect("tsv path");
            let data = fs::read_to_string(path).expect("read tsv");
            let mut vals = Vec::with_capacity(50_000);
            for line in data.lines() {
                let mut cols = line.split('\t');
                let _ts = cols.next();
                let _cat = cols.next();
                if let Some(ns_str) = cols.next() {
                    if let Ok(v) = ns_str.parse::<f64>() {
                        vals.push(v);
                    }
                }
            }
            let (mean, p50, p95, p99) = percentiles(vals);
            println!("{mean:.1} {p50:.1} {p95:.1} {p99:.1}");
        }
        "jsonl" => {
            let path = args.get(2).expect("jsonl path");
            let data = fs::read_to_string(path).expect("read jsonl");
            let mut vals = Vec::with_capacity(20_000);
            for line in data.lines() {
                let v: serde_json::Value = serde_json::from_str(line).expect("json");
                if let Some(ns) = v.get("ns").and_then(|x| x.as_f64()) {
                    vals.push(ns);
                }
            }
            let (mean, p50, p95, p99) = percentiles(vals);
            println!("{mean:.1} {p50:.1} {p95:.1} {p99:.1}");
        }
        "toml" => {
            let root = PathBuf::from(args.get(2).expect("repo root"));
            let mut files = Vec::new();
            walk_toml(&root, &mut files);
            files.sort();
            let mut tables = 0usize;
            for f in &files {
                let text = fs::read_to_string(f).expect("read toml");
                let doc: toml::Value = toml::from_str(&text).expect("parse toml");
                if let Some(t) = doc.as_table() {
                    tables += t.len();
                }
            }
            println!("{} {}", files.len(), tables);
        }
        other => panic!("unknown mode: {other}"),
    }
}
