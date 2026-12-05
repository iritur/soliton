// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Cargo configuration split (ADR-006, ADR-024 §2).
//!
//! `cargo xtask setup-cargo` keeps the two config layers honest: the committed
//! project `.cargo/config.toml` stays machine-independent, alias-only (a committed
//! linker broke CI without that linker, 2026-12-02); the user `~/.cargo/config.toml`
//! is machine-local, written only here: sccache `rustc-wrapper` + fast linker when
//! installed, unchanged build when neither is.

use std::fs;
use std::path::{Path, PathBuf};

const MARKER: &str = "# --- machine-local linker (added by cargo xtask setup-cargo) ---";

fn exe_exists(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|path| std::env::split_paths(&path).any(|dir| dir.join(name).is_file()))
}

/// The committed project config: alias only, never a linker or wrapper.
pub fn render_repo_config() -> String {
    "# Soliton workspace Cargo configuration (ADR-006, ADR-024).\n\
     # Project-level and machine-independent: identical on every clone and CI runner.\n\
     # Machine-local build acceleration (fast linker) lives in ~/.cargo/config.toml —\n\
     # write it with `cargo xtask setup-cargo`, never here.\n\n\
     [alias]\n\
     xtask = \"run --package soliton-xtask --bin soliton-xtask --\"\n"
        .to_string()
}

/// The machine-local snippet for the detected sccache wrapper and fast linker.
/// sccache fronts rustc itself (`[build] rustc-wrapper`), so it composes with any `[target]` linker.
pub fn render_user_snippet(linker_choice: Option<&str>, sccache: bool) -> String {
    let mut snippet = String::new();
    if sccache {
        snippet.push_str("[build]\nrustc-wrapper = \"sccache\"\n\n");
    }
    snippet.push_str(match linker_choice {
        Some("mold") => "[target.x86_64-unknown-linux-gnu]\nlinker = \"clang\"\nrustflags = [\"-Csplit-debuginfo=unpacked\", \"-Clink-arg=-fuse-ld=mold\"]\n",
        Some("wild") => "[target.x86_64-unknown-linux-gnu]\nlinker = \"clang\"\nrustflags = [\"-Csplit-debuginfo=unpacked\", \"-Clink-arg=--ld-path=wild\"]\n",
        _ => "",
    });
    if snippet.is_empty() {
        return format!("{MARKER} (no sccache or fast linker detected — default ld, no wrapper)\n");
    }
    format!("{MARKER}\n{snippet}")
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
/// setup-cargo marker onward, or append; content above the marker is never touched.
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

/// Write both configs; a dry run prints the plan and writes nothing.
pub fn run(repo_root: &Path, dry_run: bool) -> Result<(), String> {
    let choice = detect_linker();
    let sccache = exe_exists("sccache");
    let label = format!(
        "{}sccache {}",
        choice
            .map(|l| format!("linker `{l}`, "))
            .unwrap_or_default(),
        if sccache { "on" } else { "off" }
    );

    // Repo config: canonical alias-only template (CI regression 2026-12-02); user config: machine-local snippet, marker-safe.
    let repo_dir = repo_root.join(".cargo");
    let repo_path = repo_dir.join("config.toml");
    let repo_rendered = render_repo_config();

    let user_path = home_config_path()
        .ok_or_else(|| "cannot resolve $HOME for user cargo config".to_string())?;
    let existing_user = fs::read_to_string(&user_path).unwrap_or_default();
    let user_rendered = merge_user_config(&existing_user, &render_user_snippet(choice, sccache));

    if dry_run {
        println!(
            "setup-cargo (dry-run): {label}\n  repo {} — alias-only template\n  user {} — machine-local build-accel block",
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
        "setup-cargo: {label} — repo {} (alias-only), user {} (machine-local)",
        repo_path.display(),
        user_path.display()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_stay_machine_independent_and_composable() {
        // render_repo_config() takes no input, so one render proves the rule.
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
        assert!(
            !cfg.contains("rustc-wrapper"),
            "repo config must never pin a wrapper"
        );

        let both = render_user_snippet(Some("mold"), true);
        assert!(both.contains("fuse-ld=mold") && both.contains(MARKER));
        assert!(both.contains("[build]\nrustc-wrapper = \"sccache\""));
        assert!(both.find("[build]").unwrap() < both.find("[target").unwrap());
        let only = render_user_snippet(None, true);
        assert!(only.contains("rustc-wrapper = \"sccache\"") && !only.contains("linker ="));
        let neither = render_user_snippet(None, false);
        assert!(!neither.contains("[build]"));
        assert!(neither.contains("no sccache or fast linker detected"));
    }

    #[test]
    fn user_merge_replaces_previous_marker_block() {
        let existing = "some user settings\n[registry]\ntoken = \"x\"\n";
        let once = merge_user_config(existing, &render_user_snippet(Some("mold"), true));
        assert!(once.contains("fuse-ld=mold"));
        // A second run must not duplicate the block: replace from the marker.
        let twice = merge_user_config(&once, &render_user_snippet(Some("wild"), true));
        assert!(twice.contains("--ld-path=wild"));
        assert!(!twice.contains("fuse-ld=mold"));
        assert!(twice.matches(MARKER).count() == 1);
        assert!(twice.matches("rustc-wrapper").count() == 1);
        // User content above the marker survives.
        assert!(twice.starts_with("some user settings\n"));
    }
}
