// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Kernel profile builder (`cargo xtask build`, R-MOD-1, R-EFF-5, ADR-017).
//!
//! Validates a profile via `profile.rs`, compiles the `soliton-kernel` ELF64 for
//! `x86_64-unknown-none` with the higher-half linker script, gates `minimal` size, copies out.

use crate::{profile, size, toolchain};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const KERNEL_TARGET: &str = "x86_64-unknown-none";
const KERNEL_PKG: &str = "sol-arch";
const KERNEL_BIN: &str = "soliton-kernel";
const LINKER_SCRIPT_REL: &str = "kernel/arch/linker-x86_64.ld";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildOpts {
    pub profile: String,
    pub qemu_exit: bool,
    pub release: bool,
    pub out: Option<PathBuf>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuildPlan {
    pub profile_name: String,
    pub features: Vec<String>,
    pub cargo_args: Vec<String>,
    pub artifact_path: PathBuf,
    pub out_path: PathBuf,
    pub release: bool,
    pub qemu_exit: bool,
}

pub fn parse_args(args: &[String]) -> Result<BuildOpts, String> {
    let mut profile: Option<String> = None;
    let mut qemu_exit = false;
    let mut release = false;
    let mut out: Option<PathBuf> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" => {
                i += 1;
                let v = args.get(i).ok_or("build: --profile requires a value")?;
                profile = Some(v.clone());
            }
            "--out" => {
                i += 1;
                let v = args.get(i).ok_or("build: --out requires a path")?;
                out = Some(PathBuf::from(v));
            }
            "--qemu-exit" => qemu_exit = true,
            "--release" => release = true,
            other => {
                if let Some(v) = other.strip_prefix("--profile=") {
                    profile = Some(v.to_string());
                } else if let Some(v) = other.strip_prefix("--out=") {
                    out = Some(PathBuf::from(v));
                } else {
                    return Err(format!(
                        "build: unknown option `{other}` (expected --profile <name> [--qemu-exit] [--release] [--out <path>])"
                    ));
                }
            }
        }
        i += 1;
    }
    let profile = profile.ok_or_else(|| {
        "usage: cargo xtask build --profile <minimal|desktop|debug> [--qemu-exit] [--release] [--out <path>]".to_string()
    })?;
    // Boundary: argv-derived values are checked here, before plan building or the cargo
    // command line sees them (profile names are file names; paths refuse control chars).
    if !profile::is_valid_profile_name(&profile) {
        return Err(format!(
            "build: invalid profile name `{profile}` (expected [a-z0-9_-]+)"
        ));
    }
    if let Some(out) = &out
        && (out.as_os_str().is_empty()
            || out
                .as_os_str()
                .as_encoded_bytes()
                .iter()
                .any(|&b| b < 0x20 || b == 0x7f))
    {
        return Err("build: --out path is empty or contains control characters".into());
    }
    Ok(BuildOpts {
        profile,
        qemu_exit,
        release,
        out,
    })
}

fn toml_quote(s: &str) -> String {
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

pub fn make_plan(repo_root: &Path, opts: &BuildOpts) -> Result<BuildPlan, String> {
    let vp = profile::load(repo_root, &opts.profile)?;
    let linker = repo_root.join(LINKER_SCRIPT_REL);
    if !linker.is_file() {
        return Err(format!(
            "missing kernel linker script: {}",
            linker.display()
        ));
    }

    let mut features = Vec::with_capacity(vp.cargo_features.len() + 2);
    features.push("kernel-bin".to_string());
    features.extend(vp.cargo_features.iter().cloned());
    if opts.qemu_exit {
        features.push("qemu-exit".to_string());
    }
    features.sort();
    features.dedup();

    let rustflags = [
        "-C",
        "relocation-model=static",
        "-C",
        "code-model=kernel",
        "-C",
        &format!("link-arg=-T{}", linker.display()),
        "-C",
        "link-arg=--no-pie",
    ]
    .iter()
    .map(|f| toml_quote(f))
    .collect::<Vec<_>>()
    .join(",");

    let mut cargo_args = vec![
        "build".into(),
        "-p".into(),
        KERNEL_PKG.into(),
        "--bin".into(),
        KERNEL_BIN.into(),
        "--target".into(),
        KERNEL_TARGET.into(),
        "--no-default-features".into(),
        "--features".into(),
        features.join(","),
        "--config".into(),
        format!("target.{KERNEL_TARGET}.rustflags=[{rustflags}]"),
    ];
    if opts.release {
        cargo_args.push("--release".into());
    }

    let target_dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .map(|p| {
            if p.is_absolute() {
                p
            } else {
                repo_root.join(p)
            }
        })
        .unwrap_or_else(|| repo_root.join("target"));
    let mode_dir = if opts.release { "release" } else { "debug" };
    let artifact_path = target_dir
        .join(KERNEL_TARGET)
        .join(mode_dir)
        .join(KERNEL_BIN);
    let out_path = opts.out.clone().unwrap_or_else(|| {
        repo_root
            .join("build/kernel")
            .join(format!("soliton-{}.elf", vp.name))
    });

    Ok(BuildPlan {
        profile_name: vp.name,
        features,
        cargo_args,
        artifact_path,
        out_path,
        release: opts.release,
        qemu_exit: opts.qemu_exit,
    })
}

pub fn run(repo_root: &Path, args: &[String]) -> Result<(), String> {
    let opts = parse_args(args)?;
    let plan = make_plan(repo_root, &opts)?;
    let pins = toolchain::load(repo_root)?;
    let cargo_bin = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());

    let status = Command::new(&cargo_bin)
        .current_dir(repo_root)
        .env_remove("RUSTFLAGS")
        .env_remove("CARGO_ENCODED_RUSTFLAGS")
        .env_remove("CARGO_TARGET_X86_64_UNKNOWN_NONE_RUSTFLAGS")
        .args(&plan.cargo_args)
        .status()
        .map_err(|e| format!("spawn cargo build: {e}"))?;
    if !status.success() {
        return Err(format!(
            "kernel build failed: profile `{}` exit {}",
            plan.profile_name,
            status.code().unwrap_or(-1)
        ));
    }

    if plan.profile_name == "minimal" {
        size::check_file(&plan.artifact_path, pins.minimal_kernel_max_bytes)?;
    } else {
        size::report_file(&plan.artifact_path, None)?;
    }

    if let Some(parent) = plan.out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    fs::copy(&plan.artifact_path, &plan.out_path).map_err(|e| {
        format!(
            "copy {} -> {}: {e}",
            plan.artifact_path.display(),
            plan.out_path.display()
        )
    })?;
    println!(
        "built: {} (profile={}, mode={}, qemu-exit={})",
        plan.out_path.display(),
        plan.profile_name,
        if plan.release { "release" } else { "debug" },
        plan.qemu_exit
    );
    Ok(())
}

pub fn run_selftest(repo_root: &Path) -> Result<(), String> {
    for name in ["minimal", "desktop", "debug"] {
        let args = vec![
            "--profile".into(),
            name.into(),
            "--qemu-exit".into(),
            "--release".into(),
        ];
        let plan = make_plan(repo_root, &parse_args(&args)?)?;
        if !plan.features.contains(&"kernel-bin".to_string())
            || !plan.features.contains(&"qemu-exit".to_string())
        {
            return Err(format!(
                "build plan for `{name}` missing kernel-bin/qemu-exit"
            ));
        }
    }
    let missing = make_plan(
        repo_root,
        &BuildOpts {
            profile: "nonexistent".into(),
            qemu_exit: false,
            release: false,
            out: None,
        },
    );
    if missing.is_ok() {
        return Err("build plan accepted nonexistent profile".into());
    }
    println!("build: plan & negative-profile fixtures OK");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svec(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| (*s).to_string()).collect()
    }

    #[test]
    fn parses_build_flags_and_rejects_missing_or_unknown() {
        let opts = parse_args(&svec(&[
            "--profile",
            "minimal",
            "--qemu-exit",
            "--release",
            "--out",
            "/tmp/k.elf",
        ]))
        .unwrap();
        assert_eq!(opts.profile, "minimal");
        assert!(opts.qemu_exit && opts.release);
        assert_eq!(opts.out, Some(PathBuf::from("/tmp/k.elf")));
        assert!(parse_args(&svec(&["--release"])).is_err());
        assert!(parse_args(&svec(&["--profile", "minimal", "--bogus"])).is_err());
    }

    #[test]
    fn rejects_invalid_and_traversal_profile_names() {
        let root = crate::repo_root();
        for bad in ["", "../etc", "unknown-profile"] {
            let opts = BuildOpts {
                profile: bad.into(),
                qemu_exit: false,
                release: true,
                out: None,
            };
            let err = make_plan(&root, &opts).unwrap_err();
            assert!(!err.is_empty());
        }
    }
}
