// SPDX-License-Identifier: Apache-2.0 OR MIT
//! `.cargo/config.toml` linker enablement (ADR-024 §2).
//!
//! `cargo xtask setup-cargo` probes the host for a fast linker (`mold` + `clang`,
//! or `wild` + `clang`) and rewrites `.cargo/config.toml` cleanly from one
//! canonical template (no duplicate TOML tables). A fresh checkout without
//! `mold`/`wild` still compiles cleanly with the default linker.

use std::fs;
use std::path::Path;

fn exe_exists(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
}

pub fn render_config(linker_choice: Option<&str>) -> String {
    let mut out = String::from(
        "# Soliton workspace Cargo configuration (ADR-006, ADR-024).\n\
         # Managed by `cargo xtask setup-cargo`; fresh checkouts build without fast linkers.\n\n\
         [alias]\n\
         xtask = \"run --package soliton-xtask --bin soliton-xtask --\"\n\n\
         [target.x86_64-unknown-linux-gnu]\n",
    );
    match linker_choice {
        Some("mold") => {
            out.push_str(
                "linker = \"clang\"\n\
                 rustflags = [\"-Csplit-debuginfo=unpacked\", \"-Clink-arg=-fuse-ld=mold\"]\n",
            );
        }
        Some("wild") => {
            out.push_str(
                "linker = \"clang\"\n\
                 rustflags = [\"-Csplit-debuginfo=unpacked\", \"-Clink-arg=--ld-path=wild\"]\n",
            );
        }
        _ => {
            out.push_str("rustflags = [\"-Csplit-debuginfo=unpacked\"]\n");
        }
    }
    out
}

pub fn run(repo_root: &Path, dry_run: bool) -> Result<(), String> {
    let has_clang = exe_exists("clang");
    let choice = if has_clang && exe_exists("mold") {
        Some("mold")
    } else if has_clang && exe_exists("wild") {
        Some("wild")
    } else {
        None
    };

    let config_dir = repo_root.join(".cargo");
    let config_path = config_dir.join("config.toml");
    let rendered = render_config(choice);
    let label = choice.unwrap_or("default");

    if dry_run {
        println!(
            "setup-cargo (dry-run): would configure `{label}` linker in {}",
            config_path.display()
        );
        return Ok(());
    }

    fs::create_dir_all(&config_dir)
        .map_err(|e| format!("create {}: {e}", config_dir.display()))?;
    fs::write(&config_path, rendered)
        .map_err(|e| format!("write {}: {e}", config_path.display()))?;
    println!(
        "setup-cargo: configured `{label}` host linker in {}",
        config_path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_single_target_table_for_each_linker() {
        for choice in [None, Some("mold"), Some("wild")] {
            let cfg = render_config(choice);
            assert_eq!(cfg.matches("[target.x86_64-unknown-linux-gnu]").count(), 1);
            assert!(cfg.contains("[alias]"));
        }
    }
}
