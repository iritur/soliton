// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Single source of truth for pinned stable & isolated nightly Rust toolchains (ADR-006).

use crate::toml_lite::{self, Doc};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ToolchainPins {
    pub stable: String,
    pub stable_components: Vec<String>,
    pub stable_targets: Vec<String>,
    pub nightly: String,
    pub nightly_components: Vec<String>,
    pub nightly_targets: Vec<String>,
    pub nightly_target_dir: String,
    pub minimal_kernel_max_bytes: u64,
    pub xtask_max_loc: usize,
}

fn req_str(doc: &Doc, sec: &str, key: &str) -> Result<String, String> {
    doc.get(sec)
        .and_then(|t| t.get(key))
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .ok_or_else(|| format!("missing [{sec}].{key} in tools/toolchain-pins.toml"))
}

fn req_list(doc: &Doc, sec: &str, key: &str) -> Result<Vec<String>, String> {
    doc.get(sec)
        .and_then(|t| t.get(key))
        .and_then(|v| v.as_list())
        .map(|s| s.to_vec())
        .ok_or_else(|| format!("missing [{sec}].{key} list in tools/toolchain-pins.toml"))
}

fn req_int(doc: &Doc, sec: &str, key: &str) -> Result<i64, String> {
    doc.get(sec)
        .and_then(|t| t.get(key))
        .and_then(|v| v.as_int())
        .ok_or_else(|| format!("missing [{sec}].{key} integer in tools/toolchain-pins.toml"))
}

pub fn load(repo_root: &Path) -> Result<ToolchainPins, String> {
    let path = repo_root.join("tools/toolchain-pins.toml");
    let raw = fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&raw)?;
    Ok(ToolchainPins {
        stable: req_str(&doc, "rust", "stable")?,
        stable_components: req_list(&doc, "rust", "stable_components")?,
        stable_targets: req_list(&doc, "rust", "stable_targets")?,
        nightly: req_str(&doc, "rust", "nightly")?,
        nightly_components: req_list(&doc, "rust", "nightly_components")?,
        nightly_targets: req_list(&doc, "rust", "nightly_targets")?,
        nightly_target_dir: req_str(&doc, "rust", "nightly_target_dir")?,
        minimal_kernel_max_bytes: req_int(&doc, "limits", "minimal_kernel_max_bytes")? as u64,
        xtask_max_loc: req_int(&doc, "limits", "xtask_max_loc")? as usize,
    })
}

pub fn read_workspace_channel(repo_root: &Path) -> Result<String, String> {
    let path = repo_root.join("rust-toolchain.toml");
    let raw = fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let doc = toml_lite::parse(&raw)?;
    req_str(&doc, "toolchain", "channel")
}

pub fn print_summary(repo_root: &Path) -> Result<(), String> {
    let pins = load(repo_root)?;
    let ws = read_workspace_channel(repo_root)?;
    println!("Soliton toolchain contract (ADR-006):");
    println!("  rust-toolchain.toml : {ws}");
    println!("  pinned stable       : {}", pins.stable);
    println!("  stable targets      : {}", pins.stable_targets.join(", "));
    println!(
        "  stable components   : {}",
        pins.stable_components.join(", ")
    );
    println!(
        "  isolated nightly    : {} (CARGO_TARGET_DIR={})",
        pins.nightly, pins.nightly_target_dir
    );
    println!(
        "  nightly targets     : {}",
        pins.nightly_targets.join(", ")
    );
    println!(
        "  nightly components  : {}",
        pins.nightly_components.join(", ")
    );
    if ws != pins.stable {
        return Err(format!(
            "drift: rust-toolchain.toml ({ws}) != tools/toolchain-pins.toml ({})",
            pins.stable
        ));
    }
    Ok(())
}
