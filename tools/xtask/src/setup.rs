// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Cargo configuration split (ADR-006, ADR-024 §2).
//!
//! `cargo xtask setup-cargo` keeps the two config layers honest:
//!   * **Project** `.cargo/config.toml` — committed, machine-independent, identical on
//!     every clone and CI runner: only the `[alias]` block. A committed linker choice
//!     would break every environment without that linker (CI hit exactly this with
//!     `-fuse-ld=mold` on `ubuntu-latest`).
//!   * **User** `~/.cargo/config.toml` — machine-local, written only by this command:
//!     the fast-linker selection (`mold`/`wild` via `clang`) plus split-debuginfo.
//!
//! A fresh checkout without either linker builds with the default linker, unchanged.

use std::fs;
use std::path::{Path, PathBuf};

const MARKER: &str = "# --- machine-local linker (added by cargo xtask setup-cargo) ---";

fn exe_exists(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|dir| dir.join(name).is_file())
}

/// The committed project config: alias only, never a linker.
pub fn render_repo_config() -> String {
    "# Soliton workspace Cargo configuration (ADR-006, ADR-024).\n\
     # Project-level and machine-independent: identical on every clone and CI runner.\n\
     # Machine-local build acceleration (fast linker) lives in ~/.cargo/config.toml —\n\
     # write it with `cargo xtask setup-cargo`, never here.\n\n\
     [alias]\n\
     xtask = \"run --package soliton-xtask --bin soliton-xtask --\"\n"
        .to_string()
}

/// The machine-local snippet for the detected fast linker.
pub fn render_user_snippet(linker_choice: Option<&str>) -> String {
    match linker_choice {
        Some("mold") => format!(
            "{MARKER}\n\
             [target.x86_64-unknown-linux-gnu]\n\
             linker = \"clang\"\n\
             rustflags = [\"-Csplit-debuginfo=unpacked\", \"-Clink-arg=-fuse-ld=mold\"]\n"
        ),
        Some("wild") => format!(
            "{MARKER}\n\
             [target.x86_64-unknown-linux-gnu]\n\
             linker = \"clang\"\n\
             rustflags = [\"-Csplit-debuginfo=unpacked\", \"-Clink-arg=--ld-path=wild\"]\n"
        ),
        _ => format!("{MARKER} (no fast linker detected — default ld in use)\n"),
    }
}

fn detect_linker() -> Option<&'static str> {
    if exe_exists("clang") && exe_exists("mold") {
        Some("mold")
    } else if exe_exists("clang") && exe_exists("wild") {
        Some("wild")
    } else {
        None
    }
}

fn home_config_path() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cargo/config.toml"))
}

/// Merge the snippet into the user config: replace everything from a previous
/// setup-cargo marker onward, or append when the file has none. Never touches
/// content above the marker (rustup/user settings stay intact).
fn merge_user_config(existing: &str, snippet: &str) -> String {
    match existing.find(MARKER) {
        Some(idx) => format!("{}{snippet}", &existing[..idx]),
        None => format!(
            "{existing}{}\n{snippet}",
            if existing.is_empty() || existing.ends_with('\n') {
                ""
            } else {
                "\n"
            }
        ),
    }
}

pub fn run(repo_root: &Path) -> Result<(), String> {
    run_inner(repo_root, false)
}

/// Dry run prints the plan and writes nothing (keeps argv data off the write path).
pub fn run_dry(repo_root: &Path) -> Result<(), String> {
    run_inner(repo_root, true)
}

fn run_inner(repo_root: &Path, dry_run: bool) -> Result<(), String> {
    let choice = detect_linker();
    let label = choice.unwrap_or("default");

    // 1. Project config: always rewritten to the canonical alias-only template so a
    //    previously committed linker choice cannot linger (CI regression 2026-12-02).
    let repo_dir = repo_root.join(".cargo");
    let repo_path = repo_dir.join("config.toml");
    let repo_rendered = render_repo_config();

    // 2. User config: machine-local snippet, merged marker-safe.
    let user_path = home_config_path()
        .ok_or_else(|| "cannot resolve $HOME for user cargo config".to_string())?;
    let existing_user = fs::read_to_string(&user_path).unwrap_or_default();
    let user_rendered = merge_user_config(&existing_user, &render_user_snippet(choice));

    if dry_run {
        println!(
            "setup-cargo (dry-run): linker `{label}`\n  repo {} — alias-only template\n  user {} — machine-local linker block",
            repo_path.display(),
            user_path.display()
        );
        return Ok(());
    }

    fs::create_dir_all(&repo_dir).map_err(|e| format!("create {}: {e}", repo_dir.display()))?;
    fs::write(&repo_path, repo_rendered)
        .map_err(|e| format!("write {}: {e}", repo_path.display()))?;
    if let Some(parent) = user_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    fs::write(&user_path, user_rendered)
        .map_err(|e| format!("write {}: {e}", user_path.display()))?;
    println!(
        "setup-cargo: linker `{label}` — repo {} (alias-only), user {} (machine-local)",
        repo_path.display(),
        user_path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repo_config_stays_machine_independent() {
        for choice in [None, Some("mold"), Some("wild")] {
            let cfg = render_repo_config();
            assert!(cfg.contains("[alias]"));
            assert!(
                !cfg.contains("linker ="),
                "repo config must never pin a linker"
            );
            assert!(
                !cfg.contains("fuse-ld"),
                "repo config must never pin a linker flag"
            );
            let _ = choice;
        }
        let snippet = render_user_snippet(Some("mold"));
        assert!(snippet.contains("fuse-ld=mold") && snippet.contains(MARKER));
        assert!(!render_user_snippet(None).contains("linker ="));
    }

    #[test]
    fn user_merge_replaces_previous_marker_block() {
        let existing = "some user settings\n[registry]\ntoken = \"x\"\n";
        let once = merge_user_config(existing, &render_user_snippet(Some("mold")));
        assert!(once.contains("fuse-ld=mold"));
        // A second run must not duplicate the block: replace from the marker.
        let twice = merge_user_config(&once, &render_user_snippet(Some("wild")));
        assert!(twice.contains("--ld-path=wild"));
        assert!(!twice.contains("fuse-ld=mold"));
        assert!(twice.matches(MARKER).count() == 1);
        // User content above the marker survives.
        assert!(twice.starts_with("some user settings\n"));
    }
}
