// SPDX-License-Identifier: Apache-2.0 OR MIT
//! `cargo xtask` — thin compiled Rust workspace tooling (ADR-020, ADR-025).
//!
//! Owns (strictly bounded ≤ ~3,000 LOC, one module per command): kernel
//! profiles (TOML profile → Cargo features, refusing inconsistent sets with
//! named conflicts), the toolchain contract (`tools/toolchain-pins.toml`,
//! ADR-006), `doctor` host-readiness audit (ADR-024), ELF `size` gating
//! (`minimal` ≤ 2 MiB), `.cargo/config.toml` linker enablement, and the
//! self-test suite for all of the above.
//!
//! Must not: absorb QEMU/QMP, GDB, disk-image, hook, HIL, or benchmark-stats
//! scripting (all dev-process scripting lives in Python under `tools/scripts/`,
//! ADR-025), contain a rule that is not also a check, or grow into a monolith.
//! Status: first real commands — M0 (`docs/plan/21-roadmap.md` 0.1,
//! `docs/plan/22-dev-workflow.md`).

mod build;
mod doctor;
mod gen_errors;
mod lint;
mod profile;
mod setup;
mod size;
mod toml_lite;
mod toolchain;

use std::path::{Path, PathBuf};

pub(crate) fn repo_root() -> PathBuf {
    // CARGO_MANIFEST_DIR = <repo>/tools/xtask
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("repo root above tools/xtask")
        .to_path_buf()
}

fn xtask_loc(repo_root: &Path) -> Result<usize, String> {
    let src = repo_root.join("tools/xtask/src");
    let mut total = 0usize;
    let entries = fs_read_dir(&src)?;
    for entry in entries {
        let path = entry;
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("read {}: {e}", path.display()))?;
            total += text.lines().count();
        }
    }
    Ok(total)
}

fn fs_read_dir(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let mut out = Vec::new();
    let entries = std::fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))?;
    for entry in entries {
        out.push(
            entry
                .map_err(|e| format!("readdir {}: {e}", dir.display()))?
                .path(),
        );
    }
    out.sort();
    Ok(out)
}

fn print_help() {
    println!(
        "cargo xtask — Soliton workspace tooling (ADR-020, ADR-024, ADR-025)

USAGE:
    cargo xtask <COMMAND>

COMMANDS:
    help                    this text
    toolchain               show the pinned stable/nightly toolchain contract (ADR-006)
    lint [--selftest]       run policy lints (unsafe, zero-#![feature], layer graph, per-CPU, ADRs)
    profile check [NAME]    validate kernel profiles, print their Cargo features (R-MOD-1)
    build --profile <NAME>  compile soliton-kernel ELF64 for x86_64-unknown-none ([--qemu-exit] [--release] [--out PATH])
    gen-errors [--check]    generate kernel/abi/src/error_gen.rs from kernel/abi/errors.toml (ADR-026)
    size [ELF]              ELF64 PT_LOAD footprint vs the `minimal` ≤ 2 MiB budget (R-EFF-5)
    setup-cargo [--dry-run] enable the fast host linker in .cargo/config.toml (mold/wild)
    doctor [--json|-v]      audit this host against the ADR-024 development environment
    selftest                run every internal check, including fixtures that must fail
"
    );
}

fn cmd_selftest(root: &Path) -> Result<(), String> {
    println!("selftest: toml_lite");
    toml_lite_run_tests();
    println!("selftest: profile (valid + conflicting fixtures)");
    profile::check_all(root, None)?;
    let bad = "[profile]\nname = \"x\"\nscheduler = \"eevdf\"\nframes = \"buddy-percpu\"\niommu = \"required\"\nsmp = { max_cpus = 4 }\nhuge_pages = []\n[features]\n";
    match profile::validate_toml(bad) {
        Err(e) if e.contains("iommu=\"required\"") => {
            println!("selftest: conflicting fixture correctly refused: {e}")
        }
        other => {
            return Err(format!(
                "selftest: conflict fixture must fail, got {other:?}"
            ));
        }
    }
    println!("selftest: policy lints (12 negative fixtures + live tree)");
    lint::run_selftest(root)?;
    println!("selftest: gen-errors (drift check + negative fixtures)");
    gen_errors::run_selftest(root)?;
    println!("selftest: size (synthetic ELF64)");
    size::run_selftest()?;
    println!("selftest: build (kernel profile build plans)");
    build::run_selftest(root)?;
    println!("selftest: doctor probes (pure fs/PATH, non-failing on fresh host)");
    let outcomes = doctor::collect(root);
    if outcomes.is_empty() {
        return Err("doctor returned zero probes".into());
    }
    let passed = outcomes.iter().filter(|o| o.ok).count();
    println!(
        "doctor probes exercised: {passed}/{} currently ready",
        outcomes.len()
    );
    println!("selftest: setup-cargo templates");
    let repo_cfg = setup::render_repo_config();
    if repo_cfg.contains("linker =") {
        return Err("setup-cargo emitted a linker into the committed repo config".into());
    }
    let snippet = setup::render_user_snippet(Some("mold"));
    if !snippet.contains("fuse-ld=mold") || !snippet.contains("[target.x86_64-unknown-linux-gnu]") {
        return Err("setup-cargo user snippet lost its linker block".into());
    }
    println!("selftest: xtask size budget");
    let pins = toolchain::load(root)?;
    let loc = xtask_loc(root)?;
    println!("xtask source: {loc} lines (budget {})", pins.xtask_max_loc);
    if loc > pins.xtask_max_loc {
        return Err(format!(
            "xtask grew past its own budget: {loc} > {}",
            pins.xtask_max_loc
        ));
    }
    println!("selftest: all green");
    Ok(())
}

fn toml_lite_run_tests() {
    // Reuse the unit test body without the test harness so `selftest` works standalone.
    let src = "[p]\nname = \"desktop\"\nsmp = { max_cpus = 256 }\nhuge_pages = [\"2M\", \"1G\"]\nflag = true\n";
    let doc = toml_lite::parse(src).expect("toml_lite parse");
    assert_eq!(doc["p"]["name"].as_str(), Some("desktop"));
    assert_eq!(doc["p"]["huge_pages"].as_list().unwrap().len(), 2);
    assert_eq!(
        doc["p"]["smp"].as_inline_table().unwrap()["max_cpus"].as_int(),
        Some(256)
    );
    assert_eq!(doc["p"]["flag"].as_bool(), Some(true));
    println!("toml_lite: sections, lists, inline tables, bools parse");
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = repo_root();
    let result = run(&root, &args);
    if let Err(err) = result {
        eprintln!("xtask: {err}");
        std::process::exit(1);
    }
}

fn run(root: &Path, args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        "toolchain" => toolchain::print_summary(root),
        "lint" => {
            if args.iter().any(|a| a == "--selftest") {
                lint::run_selftest(root)
            } else {
                lint::check_repo(root)
            }
        }
        "profile" => match args.get(1).map(String::as_str) {
            Some("check") | None => profile::check_all(root, args.get(2).map(String::as_str)),
            Some(other) => Err(format!(
                "unknown profile subcommand `{other}` (expected `check [NAME]`)"
            )),
        },
        "build" => build::run(root, &args[1..]),
        "gen-errors" => gen_errors::run(root, &args[1..]),
        "size" => {
            let pins = toolchain::load(root)?;
            match args.get(1) {
                Some(elf) => size::check_file(Path::new(elf), pins.minimal_kernel_max_bytes),
                None => Err("usage: cargo xtask size <path-to-elf> (kernel binary)".into()),
            }
        }
        "setup-cargo" => {
            let dry_run = args.iter().any(|a| a == "--dry-run");
            setup::run(root, dry_run)
        }
        "doctor" => {
            let verbose = args.iter().any(|a| a == "--verbose" || a == "-v");
            let as_json = args.iter().any(|a| a == "--json");
            doctor::run(root, verbose, as_json)
        }
        "selftest" => cmd_selftest(root),
        other => {
            print_help();
            Err(format!("unknown command `{other}`"))
        }
    }
}
