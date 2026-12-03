// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Machine-checked Soliton policy lints with mandatory negative fixtures (ADR-020, ADR-024):
//!   1. `unsafe-allowlist` & zero `#![feature(...)]` in source (ADR-001, ADR-006)
//!   2. Downward-only crate `layer-graph`: kernel -> system -> ui -> apps; tools isolated
//!   3. `percpu-and-determinism`: no bare `static mut` in `kernel/`; no ambient clock/RNG in `kernel/` or `tools/sim/`
//!   4. `adr-reversal`: every `## ADR-NNN` in `docs/plan/18-decisions.md` has `**What would reverse this.**`
//!   5. `dir-hygiene`: root files <= 10, top-level dirs <= 10 (ADR-021)
//!   6. `crate-naming`: `sol-*` for library crates, `soliton-*` (`soliton-driver-*` for drivers) for all binaries and manifests (ADR-021)

use std::fs;
use std::path::{Component, Path, PathBuf};

const UNSAFE_ALLOWLIST: &[&str] = &["kernel/arch", "kernel/core", "kernel/mem"];

fn layer_rank(member: &str) -> Result<u8, String> {
    if member.starts_with("kernel/") {
        Ok(0)
    } else if member.starts_with("system/") {
        Ok(1)
    } else if member.starts_with("ui/") {
        Ok(2)
    } else if member.starts_with("apps/") {
        Ok(3)
    } else if member.starts_with("tools/") {
        Ok(99)
    } else {
        Err(format!(
            "member `{member}` does not belong to a known layer (kernel|system|ui|apps|tools)"
        ))
    }
}

fn parse_workspace_members(root_toml: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_members = false;
    for raw in root_toml.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with("members") && line.contains('[') {
            in_members = true;
            continue;
        }
        if in_members {
            if line.contains(']') {
                break;
            }
            if let Some(q1) = line.find('"')
                && let Some(q2) = line[q1 + 1..].find('"')
            {
                out.push(line[q1 + 1..q1 + 1 + q2].to_string());
            }
        }
    }
    out
}

fn normalize_rel_path(base_member: &str, dep_rel: &str) -> String {
    let joined = Path::new(base_member).join(dep_rel);
    let mut parts: Vec<String> = Vec::new();
    for comp in joined.components() {
        match comp {
            Component::Normal(s) => parts.push(s.to_string_lossy().into_owned()),
            Component::ParentDir => {
                parts.pop();
            }
            _ => {}
        }
    }
    parts.join("/")
}

fn extract_path_deps(crate_toml: &str) -> Vec<String> {
    let mut deps = Vec::new();
    let mut in_deps = false;
    for raw in crate_toml.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            let sec = &line[1..line.len() - 1];
            in_deps =
                sec == "dependencies" || sec == "dev-dependencies" || sec == "build-dependencies";
            continue;
        }
        if in_deps
            && let Some(idx) = line.find("path")
            && let Some(eq) = line[idx + 4..].find('=')
        {
            let rhs = line[idx + 4 + eq + 1..].trim();
            if let Some(q1) = rhs.find('"')
                && let Some(q2) = rhs[q1 + 1..].find('"')
            {
                deps.push(rhs[q1 + 1..q1 + 1 + q2].to_string());
            }
        }
    }
    deps
}

fn extract_toml_str_field(line: &str, key: &str) -> Option<String> {
    let (lhs, rhs) = line.split_once('=')?;
    if lhs.trim() != key {
        return None;
    }
    let val = rhs.trim();
    if let Some(rest) = val.strip_prefix('"') {
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    } else if let Some(rest) = val.strip_prefix('\'') {
        let end = rest.find('\'')?;
        Some(rest[..end].to_string())
    } else {
        None
    }
}

fn extract_package_and_bins(cargo_toml: &str) -> (Option<String>, Vec<String>) {
    #[derive(Copy, Clone, Eq, PartialEq)]
    enum Section {
        Other,
        Package,
        Bin,
    }
    let mut section = Section::Other;
    let mut pkg_name = None;
    let mut bins = Vec::new();
    for raw in cargo_toml.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            section = match line {
                "[package]" => Section::Package,
                "[[bin]]" => Section::Bin,
                _ => Section::Other,
            };
            continue;
        }
        match section {
            Section::Package if pkg_name.is_none() => {
                pkg_name = extract_toml_str_field(line, "name");
            }
            Section::Bin => {
                if let Some(bin) = extract_toml_str_field(line, "name") {
                    bins.push(bin);
                }
            }
            _ => {}
        }
    }
    (pkg_name, bins)
}

fn expected_package_prefix(member: &str) -> Result<&'static str, String> {
    if member.starts_with("kernel/") {
        Ok("sol-")
    } else if member.starts_with("system/drivers/") {
        Ok("soliton-driver-")
    } else if member.starts_with("system/services/") {
        Ok("soliton-")
    } else if member.starts_with("system/") {
        Ok("sol-")
    } else if member == "ui/shell" {
        Ok("soliton-")
    } else if member.starts_with("ui/") {
        Ok("sol-")
    } else if member.starts_with("apps/") || member.starts_with("tools/") {
        Ok("soliton-")
    } else {
        Err(format!(
            "member `{member}` has no crate naming rule (ADR-021)"
        ))
    }
}

pub fn check_crate_naming(member: &str, cargo_toml: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let (pkg_name, bins) = extract_package_and_bins(cargo_toml);
    match (expected_package_prefix(member), pkg_name) {
        (Err(e), _) => errs.push(e),
        (Ok(_), None) => errs.push(format!(
            "{member}/Cargo.toml: missing `[package] name` (ADR-021)"
        )),
        (Ok(prefix), Some(name)) => {
            if !name.starts_with(prefix) {
                errs.push(format!(
                    "{member}/Cargo.toml: package `{name}` must start with `{prefix}` (ADR-021)"
                ));
            }
        }
    }
    for bin in bins {
        if !bin.starts_with("soliton-") {
            errs.push(format!(
                "{member}/Cargo.toml: [[bin]] `{bin}` must start with `soliton-` (ADR-021)"
            ));
        }
    }
    errs
}

pub fn check_component_manifest(
    member: &str,
    cargo_toml: &str,
    manifest_toml: &str,
) -> Vec<String> {
    let mut errs = Vec::new();
    let mut in_component = false;
    let mut program = None;
    for raw in manifest_toml.lines() {
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.starts_with('[') && line.ends_with(']') {
            in_component = line == "[component]";
            continue;
        }
        if in_component && program.is_none() {
            program = extract_toml_str_field(line, "program");
        }
    }
    let Some(program) = program else {
        return errs;
    };
    if !program.starts_with("soliton-") {
        errs.push(format!(
            "{member}/manifest.toml: [component] program `{program}` must start with `soliton-` (ADR-021)"
        ));
    }
    let (pkg_name, bins) = extract_package_and_bins(cargo_toml);
    let expected_bins: Vec<String> = if !bins.is_empty() {
        bins
    } else {
        pkg_name.into_iter().collect()
    };
    if !expected_bins.iter().any(|b| b == &program) {
        errs.push(format!(
            "{member}/manifest.toml: [component] program `{program}` does not match crate binary {expected_bins:?} (ADR-021)"
        ));
    }
    errs
}

pub fn check_crate_manifest(member: &str, cargo_toml: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let allowed_unsafe = UNSAFE_ALLOWLIST.contains(&member);
    let inherits_ws = cargo_toml.contains("[lints]") && cargo_toml.contains("workspace = true");
    let allows_unsafe = cargo_toml.contains("unsafe_code = \"allow\"")
        || cargo_toml.contains("unsafe_code = 'allow'");

    if allowed_unsafe {
        if inherits_ws {
            errs.push(format!("{member}/Cargo.toml: unsafe allow-list crate must declare lints explicitly, not inherit workspace.lints"));
        }
    } else {
        if allows_unsafe {
            errs.push(format!("{member}/Cargo.toml: forbidden `unsafe_code = \"allow\"` outside allow-list ({UNSAFE_ALLOWLIST:?})"));
        }
        if !inherits_ws {
            errs.push(format!(
                "{member}/Cargo.toml: missing `[lints] workspace = true` (ADR-001)"
            ));
        }
    }

    match layer_rank(member) {
        Err(e) => errs.push(e),
        Ok(src_rank) => {
            for rel_dep in extract_path_deps(cargo_toml) {
                let target = normalize_rel_path(member, &rel_dep);
                match layer_rank(&target) {
                    Err(e) => errs.push(format!("{member}: dependency `{target}` invalid: {e}")),
                    Ok(dst_rank) => {
                        if src_rank == 99 || dst_rank == 99 {
                            errs.push(format!("{member} -> {target}: `tools/` must stand completely apart from OS layers"));
                        } else if dst_rank > src_rank {
                            errs.push(format!(
                                "{member} (layer {src_rank}) -> {target} (layer {dst_rank}): upward dependency forbidden (kernel -> system -> ui -> apps)"
                            ));
                        }
                    }
                }
            }
        }
    }
    errs
}

pub fn check_rust_source(rel_path: &str, member: &str, src: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let allowed_unsafe = UNSAFE_ALLOWLIST.contains(&member);
    let is_kernel = member.starts_with("kernel/");
    let is_sim = member == "tools/sim";

    for (idx, line) in src.lines().enumerate() {
        let lineno = idx + 1;
        let trimmed = line.trim();
        if trimmed.starts_with("//") {
            continue;
        }
        if trimmed.starts_with("#![feature(") {
            errs.push(format!(
                "{rel_path}:{lineno}: `#![feature(...)]` forbidden in source (ADR-006)"
            ));
        }
        if !allowed_unsafe
            && (trimmed.starts_with("#![allow(") || trimmed.starts_with("#[allow("))
            && trimmed.contains("unsafe_code")
        {
            errs.push(format!(
                "{rel_path}:{lineno}: `allow(unsafe_code)` forbidden outside allow-list (ADR-001)"
            ));
        }
        if is_kernel && trimmed.contains("static mut ") && !line.contains("ALLOW-STATIC-MUT:") {
            errs.push(format!(
                "{rel_path}:{lineno}: bare `static mut` forbidden in kernel (use per-CPU state, I4)"
            ));
        }
        if (is_kernel || is_sim)
            && (trimmed.contains("SystemTime::now")
                || trimmed.contains("Instant::now")
                || trimmed.contains("thread_rng"))
        {
            errs.push(format!("{rel_path}:{lineno}: ambient non-determinism forbidden in `{member}` (use `Env`, I6)"));
        }
    }
    errs
}

pub fn check_adrs(decisions_md: &str) -> Vec<String> {
    let mut errs = Vec::new();
    let mut current_adr: Option<String> = None;
    let mut has_reversal = false;

    for line in decisions_md.lines() {
        if let Some(rest) = line.strip_prefix("## ADR-") {
            if let Some(prev) = current_adr.take()
                && !has_reversal
            {
                errs.push(format!(
                    "docs/plan/18-decisions.md: {prev} missing `**What would reverse this.**`"
                ));
            }
            let title = rest.split_whitespace().next().unwrap_or("?");
            current_adr = Some(format!("ADR-{title}"));
            has_reversal = false;
        } else if line.contains("**What would reverse this.**") {
            has_reversal = true;
        }
    }
    if let Some(prev) = current_adr
        && !has_reversal
    {
        errs.push(format!(
            "docs/plan/18-decisions.md: {prev} missing `**What would reverse this.**`"
        ));
    }
    errs
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            collect_rs_files(&p, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(p);
        }
    }
}

pub fn check_repo(repo_root: &Path) -> Result<(), String> {
    let mut errs = Vec::new();

    // 1 & 2 & 3: Workspace members, unsafe allow-list, layer graph, per-CPU & determinism
    let root_toml_path = repo_root.join("Cargo.toml");
    let root_toml = fs::read_to_string(&root_toml_path)
        .map_err(|e| format!("read {}: {e}", root_toml_path.display()))?;
    if !root_toml.contains("unsafe_code = \"forbid\"") {
        errs.push("Cargo.toml: root workspace must set `unsafe_code = \"forbid\"`".into());
    }

    let members = parse_workspace_members(&root_toml);
    if members.is_empty() {
        return Err("Cargo.toml: failed to parse workspace members".into());
    }

    for member in &members {
        let cargo_path = repo_root.join(member).join("Cargo.toml");
        let cargo_raw = fs::read_to_string(&cargo_path)
            .map_err(|e| format!("read {}: {e}", cargo_path.display()))?;
        errs.extend(check_crate_manifest(member, &cargo_raw));
        errs.extend(check_crate_naming(member, &cargo_raw));

        let manifest_path = repo_root.join(member).join("manifest.toml");
        if manifest_path.is_file() {
            let manifest_raw = fs::read_to_string(&manifest_path)
                .map_err(|e| format!("read {}: {e}", manifest_path.display()))?;
            errs.extend(check_component_manifest(member, &cargo_raw, &manifest_raw));
        }

        let mut rs_files = Vec::new();
        collect_rs_files(&repo_root.join(member).join("src"), &mut rs_files);
        for rs in rs_files {
            let rel = rs
                .strip_prefix(repo_root)
                .unwrap_or(&rs)
                .to_string_lossy()
                .into_owned();
            let src = fs::read_to_string(&rs).map_err(|e| format!("read {}: {e}", rs.display()))?;
            errs.extend(check_rust_source(&rel, member, &src));
        }
    }

    // 4: ADR reversal condition check
    let adrs_path = repo_root.join("docs/plan/18-decisions.md");
    let adrs_raw =
        fs::read_to_string(&adrs_path).map_err(|e| format!("read {}: {e}", adrs_path.display()))?;
    errs.extend(check_adrs(&adrs_raw));

    // 5: Root directory hygiene (ADR-021)
    let mut root_dirs = 0usize;
    let mut root_files = 0usize;
    for entry in fs::read_dir(repo_root)
        .map_err(|e| format!("read_dir root: {e}"))?
        .flatten()
    {
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if name_str.starts_with('.') || name_str == "target" || name_str == "build" {
            continue;
        }
        if entry.path().is_dir() {
            root_dirs += 1;
        } else {
            root_files += 1;
        }
    }
    if root_dirs > 10 {
        errs.push(format!(
            "root directory hygiene (ADR-021): {root_dirs} top-level dirs > 10"
        ));
    }
    if root_files > 10 {
        errs.push(format!(
            "root directory hygiene (ADR-021): {root_files} root files > 10"
        ));
    }

    if !errs.is_empty() {
        return Err(format!(
            "policy lint failed ({} violation(s)):\n  - {}",
            errs.len(),
            errs.join("\n  - ")
        ));
    }
    println!(
        "lint: OK ({} crates checked: unsafe-allowlist, zero-#![feature], layer-graph, crate-naming, percpu/determinism, ADR reversals, root={root_dirs} dirs/{root_files} files)",
        members.len()
    );
    Ok(())
}

pub fn run_selftest(repo_root: &Path) -> Result<(), String> {
    // Every policy lint MUST fail on its negative fixture (ADR-020).
    let bad_unsafe = check_crate_manifest("ui/render", "[lints.rust]\nunsafe_code = \"allow\"\n");
    if bad_unsafe.is_empty() {
        return Err("selftest: unsafe-allowlist fixture did not fail".into());
    }
    let bad_layer = check_crate_manifest(
        "kernel/core",
        "[dependencies]\nsol-render = { path = \"../../ui/render\" }\n[lints]\nworkspace = true\n",
    );
    if !bad_layer.iter().any(|e| e.contains("upward dependency")) {
        return Err(format!(
            "selftest: layer-graph upward fixture did not fail: {bad_layer:?}"
        ));
    }
    let bad_tools = check_crate_manifest(
        "system/runtime",
        "[dependencies]\nsoliton-xtask = { path = \"../../tools/xtask\" }\n[lints]\nworkspace = true\n",
    );
    if !bad_tools.iter().any(|e| e.contains("tools/")) {
        return Err("selftest: tools isolation fixture did not fail".into());
    }
    let bad_feature = check_rust_source(
        "kernel/abi/src/lib.rs",
        "kernel/abi",
        "#![feature(generic_const_exprs)]\n",
    );
    if bad_feature.is_empty() {
        return Err("selftest: #![feature] fixture did not fail".into());
    }
    let bad_static = check_rust_source(
        "kernel/core/src/x.rs",
        "kernel/core",
        "static mut BAD: u32 = 0;\n",
    );
    if bad_static.is_empty() {
        return Err("selftest: kernel static mut fixture did not fail".into());
    }
    let bad_det = check_rust_source(
        "tools/sim/src/main.rs",
        "tools/sim",
        "let t = SystemTime::now();\n",
    );
    if bad_det.is_empty() {
        return Err("selftest: determinism fixture did not fail".into());
    }
    let bad_adr = check_adrs("## ADR-999 — Broken\n**Decision.** Yes.\n");
    if bad_adr.is_empty() {
        return Err("selftest: missing ADR reversal fixture did not fail".into());
    }
    let bad_lib_name = check_crate_naming("ui/render", "[package]\nname = \"soliton-render\"\n");
    if bad_lib_name.is_empty() {
        return Err("selftest: library crate naming fixture did not fail".into());
    }
    let bad_driver_name = check_crate_naming(
        "system/drivers/nvme",
        "[package]\nname = \"sol-driver-nvme\"\n",
    );
    if bad_driver_name.is_empty() {
        return Err("selftest: driver crate naming fixture did not fail".into());
    }
    let bad_service_name =
        check_crate_naming("system/services/pkg", "[package]\nname = \"sol-pkg\"\n");
    if bad_service_name.is_empty() {
        return Err("selftest: service crate naming fixture did not fail".into());
    }
    let bad_bin_name = check_crate_naming(
        "ui/compositor",
        "[package]\nname = \"sol-compositor\"\n[[bin]]\nname = \"sol-graphics\"\n",
    );
    if bad_bin_name.is_empty() {
        return Err("selftest: [[bin]] naming fixture did not fail".into());
    }
    let bad_manifest_prog = check_component_manifest(
        "system/drivers/virtio",
        "[package]\nname = \"soliton-driver-virtio\"\n",
        "[component]\nname = \"driver-virtio\"\nprogram = \"sol-driver-virtio\"\n",
    );
    if bad_manifest_prog.is_empty() {
        return Err("selftest: manifest program naming fixture did not fail".into());
    }
    println!("lint selftest: 12 negative fixtures refused cleanly");
    check_repo(repo_root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn negative_fixtures_all_fail() {
        assert!(
            !check_crate_manifest("ui/render", "[lints.rust]\nunsafe_code = \"allow\"\n")
                .is_empty()
        );
        assert!(
            !check_crate_manifest(
                "kernel/core",
                "[dependencies]\nx = { path = \"../../ui/render\" }\n[lints]\nworkspace = true\n"
            )
            .is_empty()
        );
        assert!(!check_rust_source("ui/app/src/lib.rs", "ui/app", "#![feature(foo)]\n").is_empty());
        assert!(
            !check_rust_source(
                "kernel/core/src/a.rs",
                "kernel/core",
                "static mut X: usize = 0;\n"
            )
            .is_empty()
        );
        assert!(
            !check_rust_source(
                "tools/sim/src/a.rs",
                "tools/sim",
                "let _ = Instant::now();\n"
            )
            .is_empty()
        );
        assert!(!check_adrs("## ADR-099 — Missing\nNo reversal here.\n").is_empty());
        assert!(
            !check_crate_naming("ui/render", "[package]\nname = \"soliton-render\"\n").is_empty()
        );
        assert!(
            !check_crate_naming(
                "system/drivers/nvme",
                "[package]\nname = \"sol-driver-nvme\"\n"
            )
            .is_empty()
        );
        assert!(
            !check_crate_naming("system/services/pkg", "[package]\nname = \"sol-pkg\"\n")
                .is_empty()
        );
        assert!(
            !check_crate_naming(
                "ui/compositor",
                "[package]\nname = \"sol-compositor\"\n[[bin]]\nname = \"sol-graphics\"\n"
            )
            .is_empty()
        );
        assert!(
            !check_component_manifest(
                "system/drivers/virtio",
                "[package]\nname = \"soliton-driver-virtio\"\n",
                "[component]\nprogram = \"sol-driver-virtio\"\n"
            )
            .is_empty()
        );
    }
}
