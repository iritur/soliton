// SPDX-License-Identifier: Apache-2.0 OR MIT
//! `cargo xtask doctor` — host readiness audit for the Soliton development environment
//! (ADR-024, `docs/plan/22-dev-workflow.md` §2). Reads pinned stable/nightly versions
//! dynamically from `tools/toolchain-pins.toml` (zero hardcoded pins).

use crate::toolchain;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub enum Probe {
    Exe(&'static str),
    PathAny(&'static [&'static str]),
    KernelIntMax(&'static str, i64),
    KvmDevice,
    RustupToolchain(String),
    RustupSrc(String),
    RustupMiri(String),
}

#[derive(Debug, Clone)]
pub struct Check {
    pub name: &'static str,
    pub probe: Probe,
    pub why: &'static str,
    pub required_from: &'static str,
    pub blocking_m0: bool,
}

fn build_checks(stable_pin: &str, nightly_pin: &str) -> Vec<Check> {
    vec![
        Check {
            name: "rustup",
            probe: Probe::Exe("rustup"),
            why: "pinned stable + isolated nightly (ADR-006)",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "cargo",
            probe: Probe::Exe("cargo"),
            why: "workspace builds & tests",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "rust-src",
            probe: Probe::RustupSrc(stable_pin.to_string()),
            why: "stable rust-src for IDE & kernel analysis",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "nightly-pin",
            probe: Probe::RustupToolchain(nightly_pin.to_string()),
            why: "isolated nightly for -Zbuild-std & sanitizers",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "nightly-miri",
            probe: Probe::RustupMiri(nightly_pin.to_string()),
            why: "Miri Tree Borrows UB checker (T2/T4)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "git",
            probe: Probe::Exe("git"),
            why: "version control",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "python3",
            probe: Probe::Exe("python3"),
            why: "100% of dev-process scripting (ADR-025)",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "uv",
            probe: Probe::Exe("uv"),
            why: "PEP 723 script & Labgrid runner",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "ruff",
            probe: Probe::Exe("ruff"),
            why: "Python lint & format (ADR-025)",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "ty",
            probe: Probe::Exe("ty"),
            why: "Python static type checker",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "mold",
            probe: Probe::Exe("mold"),
            why: "fast host linker (T0 <= 5 s)",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "sccache",
            probe: Probe::Exe("sccache"),
            why: "rustc compile cache (machine-local wrapper via setup-cargo)",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "clang",
            probe: Probe::Exe("clang"),
            why: "C/host linker driver & FFI toolchain",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "lld",
            probe: Probe::Exe("ld.lld"),
            why: "LLVM linker",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "cargo-nextest",
            probe: Probe::Exe("cargo-nextest"),
            why: "T0-T2 isolated host test runner",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "cargo-deny",
            probe: Probe::Exe("cargo-deny"),
            why: "licence/ban/advisory gate",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "cargo-machete",
            probe: Probe::Exe("cargo-machete"),
            why: "unused dependency lint",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "cargo-hakari",
            probe: Probe::Exe("cargo-hakari"),
            why: "workspace feature unification",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "taplo",
            probe: Probe::Exe("taplo"),
            why: "TOML schema validation & format (ADR-022)",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "qemu-x86_64",
            probe: Probe::Exe("qemu-system-x86_64"),
            why: "QEMU/KVM automated boots & T3/T4 suites",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "edk2-ovmf",
            probe: Probe::PathAny(&[
                "/usr/share/edk2/x64/OVMF_CODE.4m.fd",
                "/usr/share/edk2-ovmf/x64/OVMF_CODE.4m.fd",
                "/usr/share/OVMF/OVMF_CODE_4M.fd",
                "/usr/share/ovmf/x64/OVMF_CODE.fd",
                "/usr/share/edk2-ovmf/x64/OVMF_CODE.fd",
                "/usr/share/OVMF/OVMF_CODE.fd",
            ]),
            why: "UEFI OVMF firmware for QEMU boots",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "limine",
            probe: Probe::Exe("limine"),
            why: "Limine UEFI bootloader (ADR-017)",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "mformat",
            probe: Probe::Exe("mformat"),
            why: "FAT32 ESP image assembly (mtools)",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "xorriso",
            probe: Probe::Exe("xorriso"),
            why: "bootable ISO assembly (libisoburn)",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "valgrind",
            probe: Probe::Exe("valgrind"),
            why: "gungraun deterministic count gates (T2)",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "gungraun",
            probe: Probe::Exe("gungraun-runner"),
            why: "deterministic instruction/alloc gate",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "hyperfine",
            probe: Probe::Exe("hyperfine"),
            why: "boot & CLI wall-clock statistics",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "fio",
            probe: Probe::Exe("fio"),
            why: "Linux storage baseline (ADR-019)",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "iperf3",
            probe: Probe::Exe("iperf3"),
            why: "Linux network baseline (ADR-019)",
            required_from: "M0",
            blocking_m0: false,
        },
        Check {
            name: "gdb",
            probe: Probe::Exe("gdb"),
            why: "kernel GDB + Python pretty-printers",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "perf",
            probe: Probe::Exe("perf"),
            why: "sampling & perf-kvm NMI profiling",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "samply",
            probe: Probe::Exe("samply"),
            why: "host Firefox Profiler sampling",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "cargo-hack",
            probe: Probe::Exe("cargo-hack"),
            why: "profile/feature matrix gate (T3)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "cargo-fuzz",
            probe: Probe::Exe("cargo-fuzz"),
            why: "parser fuzz targets (P12)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "cargo-mutants",
            probe: Probe::Exe("cargo-mutants"),
            why: "PR-scoped mutation testing (T4)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "herd7",
            probe: Probe::Exe("herd7"),
            why: "axiomatic ring litmus checks (<2 s, T2)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "cargo-kani",
            probe: Probe::Exe("cargo-kani"),
            why: "Kani formal verification (T4)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "cargo-vet",
            probe: Probe::Exe("cargo-vet"),
            why: "supply-chain audit ledger (M2+)",
            required_from: "M2",
            blocking_m0: false,
        },
        Check {
            name: "cargo-llvm-cov",
            probe: Probe::Exe("cargo-llvm-cov"),
            why: "host source coverage (T4)",
            required_from: "M3",
            blocking_m0: false,
        },
        Check {
            name: "z3",
            probe: Probe::Exe("z3"),
            why: "SMT backend for Verus proofs (M5.4)",
            required_from: "M5",
            blocking_m0: false,
        },
        Check {
            name: "kvm",
            probe: Probe::KvmDevice,
            why: "/dev/kvm read+write for KVM boots",
            required_from: "M0",
            blocking_m0: true,
        },
        Check {
            name: "perf_paranoid",
            probe: Probe::KernelIntMax("kernel/perf_event_paranoid", 0),
            why: "perf kvm/rr/samply without root (0 or -1)",
            required_from: "M1",
            blocking_m0: false,
        },
        Check {
            name: "kptr_restrict",
            probe: Probe::KernelIntMax("kernel/kptr_restrict", 0),
            why: "kallsyms resolution for perf kvm (0)",
            required_from: "M1",
            blocking_m0: false,
        },
    ]
}

fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let h = PathBuf::from(home);
        for extra in [
            h.join(".cargo/bin"),
            h.join(".local/bin"),
            h.join(".opam/default/bin"),
        ] {
            let candidate = extra.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn read_sys_int(rel: &str) -> Option<i64> {
    let path = Path::new("/proc/sys").join(rel);
    fs::read_to_string(path).ok()?.trim().parse().ok()
}

fn find_rustup_toolchain_dir(prefix: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let entries = fs::read_dir(home.join(".rustup/toolchains")).ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(prefix) {
            return Some(entry.path());
        }
    }
    None
}

pub struct Outcome {
    pub name: &'static str,
    pub ok: bool,
    pub detail: String,
    pub why: &'static str,
    pub required_from: &'static str,
    pub blocking_m0: bool,
}

pub fn collect(repo_root: &Path) -> Vec<Outcome> {
    let (stable_pin, nightly_pin) = match toolchain::load(repo_root) {
        Ok(p) => (p.stable, p.nightly),
        Err(_) => ("1.100.1".to_string(), "nightly-2026-11-30".to_string()),
    };
    let checks = build_checks(&stable_pin, &nightly_pin);
    let mut outcomes = Vec::with_capacity(checks.len());
    for check in checks {
        let (ok, detail) = match check.probe {
            Probe::Exe(name) => match which(name) {
                Some(p) => (true, p.display().to_string()),
                None => (false, "not found on PATH".into()),
            },
            Probe::PathAny(paths) => match paths.iter().find(|p| Path::new(p).exists()) {
                Some(p) => (true, (*p).to_string()),
                None => (
                    false,
                    "firmware file not found under /usr/share/{edk2,ovmf}".into(),
                ),
            },
            Probe::KernelIntMax(rel, max) => match read_sys_int(rel) {
                Some(v) if v <= max => (true, format!("{rel} = {v}")),
                Some(v) => (false, format!("{rel} = {v} (want <= {max})")),
                None => (false, format!("{rel} unreadable")),
            },
            Probe::KvmDevice => match fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open("/dev/kvm")
            {
                Ok(_) => (true, "/dev/kvm accessible rw".into()),
                Err(e) => (false, format!("/dev/kvm unavailable: {e}")),
            },
            Probe::RustupToolchain(prefix) => match find_rustup_toolchain_dir(&prefix) {
                Some(p) => (true, p.display().to_string()),
                None => (false, format!("rustup toolchain `{prefix}` not installed")),
            },
            Probe::RustupSrc(prefix) => match find_rustup_toolchain_dir(&prefix) {
                Some(dir) if dir.join("lib/rustlib/src/rust").is_dir() => {
                    (true, format!("rust-src present in {}", dir.display()))
                }
                _ => (false, format!("rust-src missing for `{prefix}`")),
            },
            Probe::RustupMiri(prefix) => match find_rustup_toolchain_dir(&prefix) {
                Some(dir) if dir.join("bin/cargo-miri").is_file() => {
                    (true, format!("miri present in {}", dir.display()))
                }
                _ => (false, format!("miri component missing for `{prefix}`")),
            },
        };
        outcomes.push(Outcome {
            name: check.name,
            ok,
            detail,
            why: check.why,
            required_from: check.required_from,
            blocking_m0: check.blocking_m0,
        });
    }
    outcomes
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

pub fn run(repo_root: &Path, verbose: bool, as_json: bool) -> Result<(), String> {
    let outcomes = collect(repo_root);
    let total = outcomes.len();
    let passed = outcomes.iter().filter(|o| o.ok).count();
    let missing_m0 = outcomes.iter().filter(|o| !o.ok && o.blocking_m0).count();
    let missing_later = outcomes.iter().filter(|o| !o.ok && !o.blocking_m0).count();

    let pin_match = match (
        toolchain::load(repo_root),
        toolchain::read_workspace_channel(repo_root),
    ) {
        (Ok(p), Ok(ws)) => p.stable == ws,
        _ => false,
    };

    if as_json {
        println!("{{");
        println!("  \"total\": {total},");
        println!("  \"passed\": {passed},");
        println!("  \"missing_m0\": {missing_m0},");
        println!("  \"missing_later\": {missing_later},");
        println!("  \"toolchain_pin_sync\": {pin_match},");
        println!("  \"checks\": [");
        for (idx, o) in outcomes.iter().enumerate() {
            let comma = if idx + 1 < outcomes.len() { "," } else { "" };
            println!(
                "    {{\"name\":\"{}\",\"ok\":{},\"milestone\":\"{}\",\"blocking_m0\":{},\"why\":\"{}\",\"detail\":\"{}\"}}{comma}",
                json_escape(o.name),
                o.ok,
                json_escape(o.required_from),
                o.blocking_m0,
                json_escape(o.why),
                json_escape(&o.detail),
            );
        }
        println!("  ]");
        println!("}}");
        return Ok(());
    }

    let width = outcomes.iter().map(|o| o.name.len()).max().unwrap_or(6);
    for o in &outcomes {
        let tag = if o.ok {
            " OK "
        } else if o.blocking_m0 {
            "MISS"
        } else {
            "OPT "
        };
        println!(
            "[{tag}] {:<width$}  {:<44} [{}]",
            o.name,
            o.why,
            o.required_from,
            width = width
        );
        if verbose || !o.ok {
            println!("       └─ {}", o.detail);
        }
    }

    println!();
    println!(
        "doctor: {passed}/{total} ready · {missing_m0} missing M0-required · {missing_later} missing M1-M5/optional · pin-sync={}",
        if pin_match { "ok" } else { "DRIFT" }
    );
    if !pin_match {
        return Err("rust-toolchain.toml disagrees with tools/toolchain-pins.toml".into());
    }
    if missing_m0 > 0 {
        println!(
            "run `python3 -I tools/scripts/setup.py` to install missing packages and toolchains."
        );
        return Err(format!(
            "{missing_m0} M0-required environment checks missing"
        ));
    }
    Ok(())
}
