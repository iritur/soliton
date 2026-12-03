// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Kernel profile validator (R-MOD-1, ADR-002).
//! Turns `kernel/profiles/<name>.toml` into validated Cargo feature lists and refuses
//! inconsistent combinations with the exact conflict named.

use crate::toml_lite::{self, Doc};
use std::fs;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ValidatedProfile {
    pub name: String,
    pub scheduler: String,
    pub frames: String,
    pub iommu: String,
    pub max_cpus: i64,
    pub cargo_features: Vec<String>,
}

pub fn validate_toml(raw: &str) -> Result<ValidatedProfile, String> {
    let doc: Doc = toml_lite::parse(raw)?;
    let prof = doc
        .get("profile")
        .ok_or_else(|| "missing [profile] section".to_string())?;
    let feats = doc
        .get("features")
        .ok_or_else(|| "missing [features] section".to_string())?;

    let name = prof
        .get("name")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing profile.name".to_string())?
        .to_string();
    let scheduler = prof
        .get("scheduler")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing profile.scheduler".to_string())?
        .to_string();
    let frames = prof
        .get("frames")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing profile.frames".to_string())?
        .to_string();
    let iommu = prof
        .get("iommu")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "missing profile.iommu".to_string())?
        .to_string();

    let max_cpus = prof
        .get("smp")
        .and_then(|v| v.as_inline_table())
        .and_then(|t| t.get("max_cpus"))
        .and_then(|v| v.as_int())
        .ok_or_else(|| "missing profile.smp.max_cpus".to_string())?;
    if !(1..=1024).contains(&max_cpus) {
        return Err(format!(
            "profile `{name}`: smp.max_cpus={max_cpus} out of range 1..=1024"
        ));
    }

    if !matches!(scheduler.as_str(), "eevdf") {
        return Err(format!("profile `{name}`: unknown scheduler `{scheduler}`"));
    }
    if !matches!(frames.as_str(), "buddy-percpu") {
        return Err(format!(
            "profile `{name}`: unknown frame allocator `{frames}`"
        ));
    }
    if !matches!(iommu.as_str(), "required" | "optional" | "off") {
        return Err(format!("profile `{name}`: invalid iommu mode `{iommu}`"));
    }

    let huge_pages = prof
        .get("huge_pages")
        .and_then(|v| v.as_list())
        .ok_or_else(|| format!("profile `{name}`: missing profile.huge_pages list"))?;
    for hp in huge_pages {
        if !matches!(hp.as_str(), "2M" | "1G") {
            return Err(format!(
                "profile `{name}`: unsupported huge_pages size `{hp}`"
            ));
        }
    }

    let flag = |k: &str| feats.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
    let intel_vtd = flag("intel_vtd");
    let amd_vi = flag("amd_vi");
    let debug_tracing = flag("debug-tracing");
    let fault_injection = flag("fault-injection");

    if iommu == "required" && !(intel_vtd || amd_vi) {
        return Err(format!(
            "profile `{name}` conflict: iommu=\"required\" demands at least one IOMMU driver (intel_vtd or amd_vi)"
        ));
    }
    if iommu == "off" && (intel_vtd || amd_vi) {
        return Err(format!(
            "profile `{name}` conflict: iommu=\"off\" forbids enabling intel_vtd/amd_vi"
        ));
    }
    if name == "minimal" && (debug_tracing || fault_injection) {
        return Err(
            "profile `minimal` conflict: debug-tracing/fault-injection violate the ≤ 2 MiB minimal footprint budget"
                .into(),
        );
    }

    let mut cargo_features = vec![format!("sched-{scheduler}"), format!("frames-{frames}")];
    if iommu == "required" {
        cargo_features.push("iommu-required".into());
    } else if iommu == "optional" {
        cargo_features.push("iommu-optional".into());
    }
    for (k, v) in feats {
        if v.as_bool() == Some(true) {
            cargo_features.push(k.clone());
        }
    }
    cargo_features.sort();

    Ok(ValidatedProfile {
        name,
        scheduler,
        frames,
        iommu,
        max_cpus,
        cargo_features,
    })
}

/// Profile names become file names under `kernel/profiles/` — `[a-z0-9_-]+` only.
fn is_valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

pub fn load(repo_root: &Path, name: &str) -> Result<ValidatedProfile, String> {
    if !is_valid_profile_name(name) {
        return Err(format!("invalid profile name `{name}`"));
    }
    let path = repo_root
        .join("kernel/profiles")
        .join(format!("{name}.toml"));
    let raw = fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    let vp = validate_toml(&raw)?;
    if vp.name != name {
        return Err(format!(
            "{}: profile.name `{}` does not match file name `{name}`",
            path.display(),
            vp.name
        ));
    }
    Ok(vp)
}

pub fn check_all(repo_root: &Path, single: Option<&str>) -> Result<(), String> {
    // CLI names become file names under kernel/profiles/ — checked here and again in load().
    let names: Vec<String> = match single {
        Some(n) if is_valid_profile_name(n) => vec![n.to_string()],
        Some(n) => return Err(format!("invalid profile name `{n}` (expected [a-z0-9_-]+)")),
        None => vec!["minimal".into(), "desktop".into(), "debug".into()],
    };
    for name in names {
        let vp = load(repo_root, &name)?;
        println!(
            "profile {:<8} OK  (sched={}, frames={}, cpus={}, iommu={}, features=[{}])",
            vp.name,
            vp.scheduler,
            vp.frames,
            vp.max_cpus,
            vp.iommu,
            vp.cargo_features.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_iommu_required_without_driver() {
        let bad = r#"
[profile]
name = "broken"
scheduler = "eevdf"
frames = "buddy-percpu"
iommu = "required"
smp = { max_cpus = 4 }
huge_pages = []

[features]
intel_vtd = false
amd_vi = false
"#;
        let err = validate_toml(bad).unwrap_err();
        assert!(err.contains("iommu=\"required\""), "unexpected err: {err}");
    }

    #[test]
    fn rejects_minimal_with_debug_tracing() {
        let bad = r#"
[profile]
name = "minimal"
scheduler = "eevdf"
frames = "buddy-percpu"
iommu = "off"
smp = { max_cpus = 1 }
huge_pages = []

[features]
debug-tracing = true
"#;
        let err = validate_toml(bad).unwrap_err();
        assert!(err.contains("minimal"), "unexpected err: {err}");
    }
}
