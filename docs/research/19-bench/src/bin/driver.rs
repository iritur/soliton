// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Study 19 reproducible benchmark driver.
//!
//! Usage: `cargo run --release --bin driver -- [rounds]`
//! Measures Python 3.14, Lua 5.5, Perl 5.44 and compiled Rust on five OS dev-scripting
//! workloads, verifying identical outputs across every runtime before timing.

use std::env;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Instant;

#[derive(Clone, Copy)]
enum Runtime {
    RustBin,
    Python,
    Lua,
    Perl,
    CargoWarm,
}

fn build_command(rt: Runtime, manifest_dir: &Path, args: &[&str]) -> Command {
    match rt {
        Runtime::RustBin => {
            let mut c = Command::new("./target/release/bench-scripting");
            c.current_dir(manifest_dir);
            c.args(args);
            c
        }
        Runtime::Python => {
            let mut c = Command::new("/usr/bin/python3");
            c.args(args);
            c
        }
        Runtime::Lua => {
            let mut c = Command::new("/usr/bin/lua");
            c.args(args);
            c
        }
        Runtime::Perl => {
            let mut c = Command::new("/usr/bin/perl");
            c.args(args);
            c
        }
        Runtime::CargoWarm => {
            let mut c = Command::new("/usr/bin/cargo");
            c.current_dir(manifest_dir);
            c.args(args);
            c
        }
    }
}

fn generate_datasets(dir: &Path) -> (PathBuf, PathBuf) {
    let tsv = dir.join("trace_50k.tsv");
    let jsonl = dir.join("trace_20k.jsonl");
    let cats = ["sched.switch", "ring.submit", "mm.fault", "net.rx", "ui.frame"];

    let mut state: u64 = 0x5EED_19_2026;
    {
        let mut w = BufWriter::new(File::create(&tsv).expect("create tsv"));
        for i in 0..50_000u64 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let ns = 80 + ((state >> 16) % 50_000);
            let cat = cats[(i as usize) % cats.len()];
            writeln!(w, "{}\t{}\t{}\tcpu={}", 1_000_000 + i * 250, cat, ns, i & 7).unwrap();
        }
    }

    state = 0x5EED_19_2026;
    {
        let mut w = BufWriter::new(File::create(&jsonl).expect("create jsonl"));
        for i in 0..20_000u64 {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let ns = 80 + ((state >> 16) % 50_000);
            let cat = cats[(i as usize) % cats.len()];
            let ok = if (i & 31) != 0 { "true" } else { "false" };
            writeln!(
                w,
                "{{\"ts\":{},\"cat\":\"{}\",\"ns\":{},\"cpu\":{},\"ok\":{}}}",
                1_000_000 + i * 250,
                cat,
                ns,
                i & 7,
                ok
            )
            .unwrap();
        }
    }

    (tsv, jsonl)
}

fn time_median_ms(
    rt: Runtime,
    manifest_dir: &Path,
    args: &[&str],
    iters: usize,
    rounds: usize,
) -> (f64, String) {
    let out = build_command(rt, manifest_dir, args)
        .output()
        .expect("capture run");
    assert!(
        out.status.success(),
        "run failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8(out.stdout).unwrap().trim().to_string();

    let mut best = f64::INFINITY;
    for _ in 0..rounds {
        let mut samples = Vec::with_capacity(iters);
        for _ in 0..iters {
            let t0 = Instant::now();
            let status = build_command(rt, manifest_dir, args)
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .expect("timed spawn");
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(status.success());
            samples.push(elapsed_ms);
        }
        samples.sort_by(|a, b| a.total_cmp(b));
        let med = samples[samples.len() / 2];
        if med < best {
            best = med;
        }
    }
    (best, stdout)
}

fn main() {
    let rounds: usize = env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(3);
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let repo_root = manifest_dir
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .expect("repo root")
        .to_path_buf();

    let py_script = manifest_dir.join("workloads.py");
    let py_empty = manifest_dir.join("empty.py");
    let lua_script = manifest_dir.join("workloads.lua");
    let pl_script = manifest_dir.join("workloads.pl");

    let status = Command::new("/usr/bin/cargo")
        .args(["build", "--release", "--quiet", "--bin", "bench-scripting"])
        .current_dir(&manifest_dir)
        .status()
        .expect("cargo build");
    assert!(status.success());

    let tmp_dir = env::temp_dir().join(format!("soliton-study19-{}", std::process::id()));
    fs::create_dir_all(&tmp_dir).expect("mkdir tmp");
    let (tsv, jsonl) = generate_datasets(&tmp_dir);

    let py_s = py_script.to_string_lossy().into_owned();
    let py_empty_s = py_empty.to_string_lossy().into_owned();
    let lua_s = lua_script.to_string_lossy().into_owned();
    let pl_s = pl_script.to_string_lossy().into_owned();
    let tsv_s = tsv.to_string_lossy().into_owned();
    let jsonl_s = jsonl.to_string_lossy().into_owned();
    let root_s = repo_root.to_string_lossy().into_owned();

    type Runner<'a> = (&'a str, Runtime, Vec<&'a str>);
    let cases: Vec<(&str, usize, Vec<Runner<'_>>)> = vec![
        (
            "noop (startup)",
            25,
            vec![
                ("rust-bin", Runtime::RustBin, vec!["noop"]),
                ("lua-5.5", Runtime::Lua, vec![lua_s.as_str(), "noop"]),
                ("perl-5.44", Runtime::Perl, vec![pl_s.as_str(), "noop"]),
                ("py-3.14 bare", Runtime::Python, vec![py_empty_s.as_str()]),
                ("py-3.14 bare -S", Runtime::Python, vec!["-S", py_empty_s.as_str()]),
                ("py-3.14 imports", Runtime::Python, vec![py_s.as_str(), "noop"]),
                ("cargo-run-warm", Runtime::CargoWarm, vec!["run", "--release", "--quiet", "--bin", "bench-scripting", "--", "noop"]),
            ],
        ),
        (
            "subproc (50x /usr/bin/true)",
            7,
            vec![
                ("rust-bin", Runtime::RustBin, vec!["subproc", "50"]),
                ("python-3.14", Runtime::Python, vec![py_s.as_str(), "subproc", "50"]),
                ("perl-5.44", Runtime::Perl, vec![pl_s.as_str(), "subproc", "50"]),
                ("lua-5.5 (sh!)", Runtime::Lua, vec![lua_s.as_str(), "subproc", "50"]),
            ],
        ),
        (
            "tsv-stats (50k rows, stdlib)",
            7,
            vec![
                ("rust-bin", Runtime::RustBin, vec!["tsv", tsv_s.as_str()]),
                ("lua-5.5", Runtime::Lua, vec![lua_s.as_str(), "tsv", tsv_s.as_str()]),
                ("python-3.14", Runtime::Python, vec![py_s.as_str(), "tsv", tsv_s.as_str()]),
                ("perl-5.44", Runtime::Perl, vec![pl_s.as_str(), "tsv", tsv_s.as_str()]),
            ],
        ),
        (
            "jsonl-stats (20k objs, stdlib)",
            7,
            vec![
                ("rust-bin", Runtime::RustBin, vec!["jsonl", jsonl_s.as_str()]),
                ("python-3.14", Runtime::Python, vec![py_s.as_str(), "jsonl", jsonl_s.as_str()]),
                ("perl-5.44", Runtime::Perl, vec![pl_s.as_str(), "jsonl", jsonl_s.as_str()]),
            ],
        ),
        (
            "repo-toml-walk (soliton tree)",
            11,
            vec![
                ("rust-bin", Runtime::RustBin, vec!["toml", root_s.as_str()]),
                ("python-3.14", Runtime::Python, vec![py_s.as_str(), "toml", root_s.as_str()]),
            ],
        ),
    ];

    println!("Study 19 benchmark — best median of {rounds} rounds (ms)\n");
    for (label, iters, runners) in cases {
        println!("=== {label} ===");
        let mut expected: Option<String> = None;
        for (name, rt, args) in runners {
            let (ms, out) = time_median_ms(rt, &manifest_dir, &args, iters, rounds);
            match &expected {
                None => expected = Some(out.clone()),
                Some(exp) => assert_eq!(
                    &out, exp,
                    "CORRECTNESS MISMATCH in {label} ({name}): got {out:?}, expected {exp:?}"
                ),
            }
            let check = if out.is_empty() { "ok" } else { out.as_str() };
            println!("  {name:<18} {ms:8.2} ms   [check: {check}]");
        }
        println!();
    }

    let _ = fs::remove_dir_all(&tmp_dir);
}
