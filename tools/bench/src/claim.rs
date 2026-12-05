// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Claims registry schema, TOML/JSON serialization (ADR-022), and ADR-019 comparison gates.
//!
//! Invariants enforced here:
//! - Every claim records machine identity, baseline profile (`linux-default` vs
//!   `linux-feature-matched`), runtime/kernel tuning metadata, full distribution
//!   (`samples`, `min`, `p50`, `p95`, `p99`, `max`, `mean`, `unit`), and a
//!   one-command reproduction string.
//! - Wall-clock (`wall_time`) claims may NEVER be compared across different machine
//!   identities; comparison refuses with an explicit error (ADR-019).
//! - Deterministic `count` claims (`instructions`, `allocations`, `bytes`, `ops`)
//!   may gate and compare across any host (ADR-019).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::machine::{MachineIdentity, TuningMetadata};
use crate::stats::Distribution;

pub const CLAIM_SCHEMA_VERSION: u32 = 1;

/// Which baseline or target configuration produced a claim suite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BaselineProfile {
    LinuxDefault,
    LinuxFeatureMatched,
    Soliton,
    Count,
    Boot,
    Footprint,
    Render,
}

impl BaselineProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LinuxDefault => "linux-default",
            Self::LinuxFeatureMatched => "linux-feature-matched",
            Self::Soliton => "soliton",
            Self::Count => "count",
            Self::Boot => "boot",
            Self::Footprint => "footprint",
            Self::Render => "render",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "linux-default" => Ok(Self::LinuxDefault),
            "linux-feature-matched" => Ok(Self::LinuxFeatureMatched),
            "soliton" => Ok(Self::Soliton),
            // tools/scripts/bench.py --suite profiles: deterministic counts, boot times,
            // kernel ELF footprints and render_bench frame times.
            "count" => Ok(Self::Count),
            "boot" => Ok(Self::Boot),
            "footprint" => Ok(Self::Footprint),
            "render" => Ok(Self::Render),
            other => Err(format!(
                "unknown baseline profile `{other}` (expected linux-default|linux-feature-matched|soliton|count|boot|footprint|render)"
            )),
        }
    }
}

/// Whether a claim measures wall-clock time (machine-bound) or a deterministic count (host-portable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricKind {
    WallTime,
    Count,
}

impl MetricKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::WallTime => "wall_time",
            Self::Count => "count",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "wall_time" => Ok(Self::WallTime),
            "count" => Ok(Self::Count),
            other => Err(format!(
                "unknown metric_kind `{other}` (expected wall_time|count)"
            )),
        }
    }
}

/// Whether lower or higher values represent better efficiency.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricDirection {
    LowerIsBetter,
    HigherIsBetter,
}

impl MetricDirection {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LowerIsBetter => "lower",
            Self::HigherIsBetter => "higher",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "lower" => Ok(Self::LowerIsBetter),
            "higher" => Ok(Self::HigherIsBetter),
            other => Err(format!(
                "unknown direction `{other}` (expected lower|higher)"
            )),
        }
    }
}

/// Whether a probe actually executed or was explicitly skipped with a recorded reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimStatus {
    Ok,
    NotRun,
}

impl ClaimStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::NotRun => "not_run",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            "ok" => Ok(Self::Ok),
            "not_run" => Ok(Self::NotRun),
            other => Err(format!("unknown status `{other}` (expected ok|not_run)")),
        }
    }
}

/// One measured benchmark claim inside a `ClaimSuite`.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimEntry {
    pub id: String,
    pub workload: String,
    pub budget_ref: String,
    pub metric_kind: MetricKind,
    pub direction: MetricDirection,
    pub status: ClaimStatus,
    pub reason: String,
    pub distribution: Distribution,
    pub reproduce: String,
}

/// A self-contained claim file capturing one baseline or candidate run on a named machine.
#[derive(Debug, Clone, PartialEq)]
pub struct ClaimSuite {
    pub schema_version: u32,
    pub captured_utc: String,
    pub git_commit: String,
    pub profile: BaselineProfile,
    pub machine: MachineIdentity,
    pub tuning: TuningMetadata,
    pub reproduce: String,
    pub claims: Vec<ClaimEntry>,
}

/// Error returned when two claims cannot legally be compared under ADR-019.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompareError {
    CrossMachineWallClock {
        claim_id: String,
        baseline_machine: String,
        candidate_machine: String,
    },
    MetricKindMismatch {
        claim_id: String,
        baseline: MetricKind,
        candidate: MetricKind,
    },
    DirectionMismatch {
        claim_id: String,
        baseline: MetricDirection,
        candidate: MetricDirection,
    },
    DuplicateClaimId {
        side: &'static str,
        claim_id: String,
    },
    UnitMismatch {
        claim_id: String,
        baseline: String,
        candidate: String,
    },
}

impl fmt::Display for CompareError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CrossMachineWallClock {
                claim_id,
                baseline_machine,
                candidate_machine,
            } => write!(
                f,
                "ADR-019 violation: refused cross-machine wall_time comparison for `{claim_id}` \
                 (baseline={baseline_machine} vs candidate={candidate_machine}); \
                 wall-clock times gate only on the same machine, while deterministic counts gate anywhere"
            ),
            Self::MetricKindMismatch {
                claim_id,
                baseline,
                candidate,
            } => write!(
                f,
                "metric_kind mismatch for `{claim_id}`: baseline={} vs candidate={}",
                baseline.as_str(),
                candidate.as_str()
            ),
            Self::DirectionMismatch {
                claim_id,
                baseline,
                candidate,
            } => write!(
                f,
                "direction mismatch for `{claim_id}`: baseline={} vs candidate={}",
                baseline.as_str(),
                candidate.as_str()
            ),
            Self::DuplicateClaimId { side, claim_id } => {
                write!(f, "duplicate claim id `{claim_id}` in {side} suite")
            }
            Self::UnitMismatch {
                claim_id,
                baseline,
                candidate,
            } => write!(
                f,
                "unit mismatch for `{claim_id}`: baseline=`{baseline}` vs candidate=`{candidate}`"
            ),
        }
    }
}

impl std::error::Error for CompareError {}

/// One compared workload row (ratio = candidate / baseline, P14).
#[derive(Debug, Clone, PartialEq)]
pub struct CompareRow {
    pub id: String,
    pub workload: String,
    pub metric_kind: MetricKind,
    pub direction: MetricDirection,
    pub unit: String,
    pub base_p50: f64,
    pub cand_p50: f64,
    pub ratio_p50: f64,
    pub base_p95: f64,
    pub cand_p95: f64,
    pub ratio_p95: f64,
    pub base_p99: f64,
    pub cand_p99: f64,
    pub ratio_p99: f64,
    pub base_mean: f64,
    pub cand_mean: f64,
    pub ratio_mean: f64,
}

fn safe_ratio(cand: f64, base: f64) -> f64 {
    if base == 0.0 {
        if cand == 0.0 { 1.0 } else { f64::INFINITY }
    } else {
        cand / base
    }
}

/// Compare two individual claim entries, enforcing ADR-019 machine identity checks.
pub fn compare_entry(
    base_machine: &MachineIdentity,
    base_claim: &ClaimEntry,
    cand_machine: &MachineIdentity,
    cand_claim: &ClaimEntry,
) -> Result<CompareRow, CompareError> {
    if base_claim.metric_kind != cand_claim.metric_kind {
        return Err(CompareError::MetricKindMismatch {
            claim_id: base_claim.id.clone(),
            baseline: base_claim.metric_kind,
            candidate: cand_claim.metric_kind,
        });
    }

    if base_claim.direction != cand_claim.direction {
        return Err(CompareError::DirectionMismatch {
            claim_id: base_claim.id.clone(),
            baseline: base_claim.direction,
            candidate: cand_claim.direction,
        });
    }

    // ADR-019 (fail-closed): only deterministic `Count` claims may compare across
    // different machines; wall-clock comparisons require identical machine identity.
    if base_claim.metric_kind != MetricKind::Count && base_machine != cand_machine {
        return Err(CompareError::CrossMachineWallClock {
            claim_id: base_claim.id.clone(),
            baseline_machine: base_machine.short_id(),
            candidate_machine: cand_machine.short_id(),
        });
    }

    if base_claim.distribution.unit != cand_claim.distribution.unit {
        return Err(CompareError::UnitMismatch {
            claim_id: base_claim.id.clone(),
            baseline: base_claim.distribution.unit.clone(),
            candidate: cand_claim.distribution.unit.clone(),
        });
    }

    Ok(CompareRow {
        id: base_claim.id.clone(),
        workload: base_claim.workload.clone(),
        metric_kind: base_claim.metric_kind,
        direction: base_claim.direction,
        unit: base_claim.distribution.unit.clone(),
        base_p50: base_claim.distribution.p50,
        cand_p50: cand_claim.distribution.p50,
        ratio_p50: safe_ratio(cand_claim.distribution.p50, base_claim.distribution.p50),
        base_p95: base_claim.distribution.p95,
        cand_p95: cand_claim.distribution.p95,
        ratio_p95: safe_ratio(cand_claim.distribution.p95, base_claim.distribution.p95),
        base_p99: base_claim.distribution.p99,
        cand_p99: cand_claim.distribution.p99,
        ratio_p99: safe_ratio(cand_claim.distribution.p99, base_claim.distribution.p99),
        base_mean: base_claim.distribution.mean,
        cand_mean: cand_claim.distribution.mean,
        ratio_mean: safe_ratio(cand_claim.distribution.mean, base_claim.distribution.mean),
    })
}

/// Compare all matching `ok` claims across a baseline suite and candidate suite.
pub fn compare_suites(
    base: &ClaimSuite,
    cand: &ClaimSuite,
) -> Result<Vec<CompareRow>, CompareError> {
    let mut base_seen = BTreeSet::new();
    for b in &base.claims {
        if !base_seen.insert(b.id.as_str()) {
            return Err(CompareError::DuplicateClaimId {
                side: "baseline",
                claim_id: b.id.clone(),
            });
        }
    }
    let mut cand_by_id: BTreeMap<&str, &ClaimEntry> = BTreeMap::new();
    for c in &cand.claims {
        if cand_by_id.insert(c.id.as_str(), c).is_some() {
            return Err(CompareError::DuplicateClaimId {
                side: "candidate",
                claim_id: c.id.clone(),
            });
        }
    }
    let mut rows = Vec::new();
    for b in &base.claims {
        if b.status != ClaimStatus::Ok {
            continue;
        }
        if let Some(&c) = cand_by_id.get(b.id.as_str()) {
            if c.status != ClaimStatus::Ok {
                continue;
            }
            rows.push(compare_entry(&base.machine, b, &cand.machine, c)?);
        }
    }
    Ok(rows)
}

// ---------- Serialization helpers (TOML & JSON, ADR-022) ----------

fn escape_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn format_float(v: f64) -> String {
    if !v.is_finite() {
        return "0.0".to_string();
    }
    let normalized = if v == 0.0 { 0.0 } else { v };
    let s = format!("{normalized}");
    if s.contains('.') || s.contains('e') || s.contains('E') {
        s
    } else {
        format!("{s}.0")
    }
}

fn format_json_ratio(v: f64) -> String {
    // Non-finite ratios (e.g. `f64::INFINITY` when baseline == 0.0 and candidate > 0.0)
    // cannot be represented as JSON numbers and must never silently collapse to `0.0`.
    if !v.is_finite() {
        return "null".to_string();
    }
    format_float(v)
}

impl ClaimSuite {
    /// Validate structural claim invariants before recording or comparing.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != CLAIM_SCHEMA_VERSION {
            return Err(format!(
                "unsupported schema_version {} (expected {CLAIM_SCHEMA_VERSION})",
                self.schema_version
            ));
        }
        if self.machine.cpu_model.trim().is_empty() || self.machine.logical_cores == 0 {
            return Err("machine identity must include cpu_model and logical_cores >= 1".into());
        }
        if self.reproduce.trim().is_empty() {
            return Err("claim suite missing top-level reproduce command (ADR-019)".into());
        }
        let mut seen_ids = BTreeSet::new();
        for c in &self.claims {
            if c.id.trim().is_empty() || c.workload.trim().is_empty() {
                return Err("claim entry missing id or workload".into());
            }
            if !seen_ids.insert(c.id.as_str()) {
                return Err(format!("duplicate claim id `{}` in claim suite", c.id));
            }
            if c.reproduce.trim().is_empty() {
                return Err(format!(
                    "claim `{}` missing reproduce command (ADR-019)",
                    c.id
                ));
            }
            for (field, val) in [
                ("min", c.distribution.min),
                ("p50", c.distribution.p50),
                ("p95", c.distribution.p95),
                ("p99", c.distribution.p99),
                ("max", c.distribution.max),
                ("mean", c.distribution.mean),
            ] {
                if !val.is_finite() {
                    return Err(format!(
                        "claim `{}` has non-finite `{field}` value ({val})",
                        c.id
                    ));
                }
            }
            if c.status == ClaimStatus::Ok && c.distribution.samples == 0 {
                return Err(format!(
                    "claim `{}` marked ok but has samples = 0 (ADR-019 requires distribution)",
                    c.id
                ));
            }
            if c.status == ClaimStatus::NotRun && c.reason.trim().is_empty() {
                return Err(format!(
                    "claim `{}` marked not_run without an explicit reason",
                    c.id
                ));
            }
        }
        Ok(())
    }

    /// Serialize to canonical TOML (ADR-022: TOML for machine-facing files).
    pub fn to_toml(&self) -> String {
        let mut out = String::new();
        out.push_str("# Soliton benchmark claims file (ADR-019, ADR-022)\n");
        out.push_str(&format!("schema_version = {}\n", self.schema_version));
        out.push_str(&format!(
            "captured_utc = {}\n",
            escape_quoted(&self.captured_utc)
        ));
        out.push_str(&format!(
            "git_commit = {}\n",
            escape_quoted(&self.git_commit)
        ));
        out.push_str(&format!(
            "profile = {}\n",
            escape_quoted(self.profile.as_str())
        ));
        out.push_str(&format!(
            "reproduce = {}\n\n",
            escape_quoted(&self.reproduce)
        ));

        out.push_str("[machine]\n");
        out.push_str(&format!(
            "hostname = {}\n",
            escape_quoted(&self.machine.hostname)
        ));
        out.push_str(&format!(
            "cpu_model = {}\n",
            escape_quoted(&self.machine.cpu_model)
        ));
        out.push_str(&format!("logical_cores = {}\n", self.machine.logical_cores));
        out.push_str(&format!(
            "physical_cores = {}\n",
            self.machine.physical_cores
        ));
        out.push_str(&format!("ram_mib = {}\n", self.machine.ram_mib));
        out.push_str(&format!(
            "kernel = {}\n",
            escape_quoted(&self.machine.kernel)
        ));
        out.push_str(&format!("os = {}\n", escape_quoted(&self.machine.os)));
        out.push_str(&format!("arch = {}\n\n", escape_quoted(&self.machine.arch)));

        out.push_str("[tuning]\n");
        out.push_str(&format!(
            "cpu_affinity = {}\n",
            escape_quoted(&self.tuning.cpu_affinity)
        ));
        out.push_str(&format!(
            "process_priority = {}\n",
            escape_quoted(&self.tuning.process_priority)
        ));
        out.push_str(&format!(
            "io_mode = {}\n",
            escape_quoted(&self.tuning.io_mode)
        ));
        out.push_str(&format!(
            "net_mode = {}\n",
            escape_quoted(&self.tuning.net_mode)
        ));
        out.push_str(&format!(
            "perf_event_paranoid = {}\n",
            escape_quoted(&self.tuning.perf_event_paranoid)
        ));
        out.push_str(&format!(
            "cpu_governor = {}\n",
            escape_quoted(&self.tuning.cpu_governor)
        ));
        out.push_str(&format!(
            "mitigations = {}\n",
            escape_quoted(&self.tuning.mitigations)
        ));
        out.push_str(&format!(
            "transparent_hugepage = {}\n\n",
            escape_quoted(&self.tuning.transparent_hugepage)
        ));

        out.push_str("[tuning.extra_sysctls]\n");
        for (k, v) in &self.tuning.extra_sysctls {
            out.push_str(&format!("{} = {}\n", escape_quoted(k), escape_quoted(v)));
        }

        for c in &self.claims {
            out.push_str("\n[[claims]]\n");
            out.push_str(&format!("id = {}\n", escape_quoted(&c.id)));
            out.push_str(&format!("workload = {}\n", escape_quoted(&c.workload)));
            out.push_str(&format!("budget_ref = {}\n", escape_quoted(&c.budget_ref)));
            out.push_str(&format!(
                "metric_kind = {}\n",
                escape_quoted(c.metric_kind.as_str())
            ));
            out.push_str(&format!(
                "direction = {}\n",
                escape_quoted(c.direction.as_str())
            ));
            out.push_str(&format!("status = {}\n", escape_quoted(c.status.as_str())));
            out.push_str(&format!("reason = {}\n", escape_quoted(&c.reason)));
            out.push_str(&format!("reproduce = {}\n", escape_quoted(&c.reproduce)));
            out.push_str(&format!("samples = {}\n", c.distribution.samples));
            out.push_str(&format!("min = {}\n", format_float(c.distribution.min)));
            out.push_str(&format!("p50 = {}\n", format_float(c.distribution.p50)));
            out.push_str(&format!("p95 = {}\n", format_float(c.distribution.p95)));
            out.push_str(&format!("p99 = {}\n", format_float(c.distribution.p99)));
            out.push_str(&format!("max = {}\n", format_float(c.distribution.max)));
            out.push_str(&format!("mean = {}\n", format_float(c.distribution.mean)));
            out.push_str(&format!("unit = {}\n", escape_quoted(&c.distribution.unit)));
        }

        out
    }

    /// Parse a canonical claim TOML document produced by `soliton-bench` or `bench.py`.
    pub fn from_toml(input: &str) -> Result<Self, String> {
        enum Section {
            Root,
            Machine,
            Tuning,
            ExtraSysctls,
            Claim,
        }

        let mut sec = Section::Root;
        let mut root: BTreeMap<String, String> = BTreeMap::new();
        let mut machine: BTreeMap<String, String> = BTreeMap::new();
        let mut tuning: BTreeMap<String, String> = BTreeMap::new();
        let mut extra_sysctls: BTreeMap<String, String> = BTreeMap::new();
        let mut raw_claims: Vec<BTreeMap<String, String>> = Vec::new();

        for (idx, raw_line) in input.lines().enumerate() {
            let lineno = idx + 1;
            let line = strip_toml_comment(raw_line).trim();
            if line.is_empty() {
                continue;
            }
            if line == "[[claims]]" {
                raw_claims.push(BTreeMap::new());
                sec = Section::Claim;
                continue;
            }
            if line.starts_with('[') && line.ends_with(']') {
                sec = match line {
                    "[machine]" => Section::Machine,
                    "[tuning]" => Section::Tuning,
                    "[tuning.extra_sysctls]" => Section::ExtraSysctls,
                    other => {
                        return Err(format!("line {lineno}: unknown TOML section `{other}`"));
                    }
                };
                continue;
            }
            let (raw_key, raw_val) = split_key_value(line)
                .ok_or_else(|| format!("line {lineno}: expected `key = value`, got `{line}`"))?;
            let key = parse_toml_key(raw_key)
                .map_err(|e| format!("line {lineno}: invalid key `{raw_key}`: {e}"))?;
            let val = raw_val.trim().to_string();
            let (target, table_name, value) = match sec {
                Section::Root => (&mut root, "root", val),
                Section::Machine => (&mut machine, "[machine]", val),
                Section::Tuning => (&mut tuning, "[tuning]", val),
                Section::ExtraSysctls => {
                    let parsed = parse_toml_str(&val)
                        .map_err(|e| format!("line {lineno}: invalid string for `{key}`: {e}"))?;
                    (&mut extra_sysctls, "[tuning.extra_sysctls]", parsed)
                }
                Section::Claim => (
                    raw_claims
                        .last_mut()
                        .ok_or_else(|| format!("line {lineno}: claim key outside `[[claims]]`"))?,
                    "[[claims]]",
                    val,
                ),
            };
            if target.contains_key(&key) {
                return Err(format!(
                    "line {lineno}: duplicate key `{key}` in {table_name}"
                ));
            }
            target.insert(key, value);
        }

        let req_str =
            |map: &BTreeMap<String, String>, k: &str, ctx: &str| -> Result<String, String> {
                let raw = map
                    .get(k)
                    .ok_or_else(|| format!("missing `{k}` in {ctx}"))?;
                parse_toml_str(raw).map_err(|e| format!("invalid string `{k}` in {ctx}: {e}"))
            };
        let req_u32 = |map: &BTreeMap<String, String>, k: &str, ctx: &str| -> Result<u32, String> {
            map.get(k)
                .ok_or_else(|| format!("missing `{k}` in {ctx}"))?
                .parse::<u32>()
                .map_err(|e| format!("invalid u32 `{k}` in {ctx}: {e}"))
        };
        let req_u64 = |map: &BTreeMap<String, String>, k: &str, ctx: &str| -> Result<u64, String> {
            map.get(k)
                .ok_or_else(|| format!("missing `{k}` in {ctx}"))?
                .parse::<u64>()
                .map_err(|e| format!("invalid u64 `{k}` in {ctx}: {e}"))
        };
        let req_usize =
            |map: &BTreeMap<String, String>, k: &str, ctx: &str| -> Result<usize, String> {
                map.get(k)
                    .ok_or_else(|| format!("missing `{k}` in {ctx}"))?
                    .parse::<usize>()
                    .map_err(|e| format!("invalid usize `{k}` in {ctx}: {e}"))
            };
        let req_f64 = |map: &BTreeMap<String, String>, k: &str, ctx: &str| -> Result<f64, String> {
            let v = map
                .get(k)
                .ok_or_else(|| format!("missing `{k}` in {ctx}"))?
                .parse::<f64>()
                .map_err(|e| format!("invalid f64 `{k}` in {ctx}: {e}"))?;
            if !v.is_finite() {
                return Err(format!("non-finite float `{k}` in {ctx}"));
            }
            Ok(v)
        };

        let suite = ClaimSuite {
            schema_version: req_u32(&root, "schema_version", "root")?,
            captured_utc: req_str(&root, "captured_utc", "root")?,
            git_commit: req_str(&root, "git_commit", "root")?,
            profile: BaselineProfile::parse(&req_str(&root, "profile", "root")?)?,
            reproduce: req_str(&root, "reproduce", "root")?,
            machine: MachineIdentity {
                hostname: req_str(&machine, "hostname", "[machine]")?,
                cpu_model: req_str(&machine, "cpu_model", "[machine]")?,
                logical_cores: req_u32(&machine, "logical_cores", "[machine]")?,
                physical_cores: req_u32(&machine, "physical_cores", "[machine]")?,
                ram_mib: req_u64(&machine, "ram_mib", "[machine]")?,
                kernel: req_str(&machine, "kernel", "[machine]")?,
                os: req_str(&machine, "os", "[machine]")?,
                arch: req_str(&machine, "arch", "[machine]")?,
            },
            tuning: TuningMetadata {
                cpu_affinity: req_str(&tuning, "cpu_affinity", "[tuning]")?,
                process_priority: req_str(&tuning, "process_priority", "[tuning]")?,
                io_mode: req_str(&tuning, "io_mode", "[tuning]")?,
                net_mode: req_str(&tuning, "net_mode", "[tuning]")?,
                perf_event_paranoid: req_str(&tuning, "perf_event_paranoid", "[tuning]")?,
                cpu_governor: req_str(&tuning, "cpu_governor", "[tuning]")?,
                mitigations: req_str(&tuning, "mitigations", "[tuning]")?,
                transparent_hugepage: req_str(&tuning, "transparent_hugepage", "[tuning]")?,
                extra_sysctls,
            },
            claims: {
                let mut claims = Vec::with_capacity(raw_claims.len());
                for (i, rc) in raw_claims.iter().enumerate() {
                    let ctx = format!("[[claims]][{i}]");
                    claims.push(ClaimEntry {
                        id: req_str(rc, "id", &ctx)?,
                        workload: req_str(rc, "workload", &ctx)?,
                        budget_ref: req_str(rc, "budget_ref", &ctx)?,
                        metric_kind: MetricKind::parse(&req_str(rc, "metric_kind", &ctx)?)?,
                        direction: MetricDirection::parse(&req_str(rc, "direction", &ctx)?)?,
                        status: ClaimStatus::parse(&req_str(rc, "status", &ctx)?)?,
                        reason: req_str(rc, "reason", &ctx)?,
                        reproduce: req_str(rc, "reproduce", &ctx)?,
                        distribution: Distribution {
                            samples: req_usize(rc, "samples", &ctx)?,
                            min: req_f64(rc, "min", &ctx)?,
                            p50: req_f64(rc, "p50", &ctx)?,
                            p95: req_f64(rc, "p95", &ctx)?,
                            p99: req_f64(rc, "p99", &ctx)?,
                            max: req_f64(rc, "max", &ctx)?,
                            mean: req_f64(rc, "mean", &ctx)?,
                            unit: req_str(rc, "unit", &ctx)?,
                        },
                    });
                }
                claims
            },
        };
        suite.validate()?;
        Ok(suite)
    }

    /// Serialize to generated JSON interchange format (ADR-022).
    pub fn to_json(&self) -> String {
        let mut out = String::new();
        out.push_str("{\n");
        out.push_str(&format!("  \"schema_version\": {},\n", self.schema_version));
        out.push_str(&format!(
            "  \"captured_utc\": {},\n",
            escape_quoted(&self.captured_utc)
        ));
        out.push_str(&format!(
            "  \"git_commit\": {},\n",
            escape_quoted(&self.git_commit)
        ));
        out.push_str(&format!(
            "  \"profile\": {},\n",
            escape_quoted(self.profile.as_str())
        ));
        out.push_str(&format!(
            "  \"reproduce\": {},\n",
            escape_quoted(&self.reproduce)
        ));
        out.push_str("  \"machine\": ");
        out.push_str(&machine_to_json(&self.machine));
        out.push_str(",\n  \"tuning\": ");
        out.push_str(&tuning_to_json(&self.tuning));
        out.push_str(",\n  \"claims\": [\n");
        for (i, c) in self.claims.iter().enumerate() {
            out.push_str("    ");
            out.push_str(&claim_entry_to_json(c));
            if i + 1 < self.claims.len() {
                out.push(',');
            }
            out.push('\n');
        }
        out.push_str("  ]\n}");
        out
    }
}

pub fn machine_to_json(m: &MachineIdentity) -> String {
    format!(
        "{{\"hostname\": {}, \"cpu_model\": {}, \"logical_cores\": {}, \"physical_cores\": {}, \"ram_mib\": {}, \"kernel\": {}, \"os\": {}, \"arch\": {}}}",
        escape_quoted(&m.hostname),
        escape_quoted(&m.cpu_model),
        m.logical_cores,
        m.physical_cores,
        m.ram_mib,
        escape_quoted(&m.kernel),
        escape_quoted(&m.os),
        escape_quoted(&m.arch),
    )
}

pub fn tuning_to_json(t: &TuningMetadata) -> String {
    let mut sysctls = String::from("{");
    for (i, (k, v)) in t.extra_sysctls.iter().enumerate() {
        if i > 0 {
            sysctls.push_str(", ");
        }
        sysctls.push_str(&format!("{}: {}", escape_quoted(k), escape_quoted(v)));
    }
    sysctls.push('}');
    format!(
        "{{\"cpu_affinity\": {}, \"process_priority\": {}, \"io_mode\": {}, \"net_mode\": {}, \"perf_event_paranoid\": {}, \"cpu_governor\": {}, \"mitigations\": {}, \"transparent_hugepage\": {}, \"extra_sysctls\": {}}}",
        escape_quoted(&t.cpu_affinity),
        escape_quoted(&t.process_priority),
        escape_quoted(&t.io_mode),
        escape_quoted(&t.net_mode),
        escape_quoted(&t.perf_event_paranoid),
        escape_quoted(&t.cpu_governor),
        escape_quoted(&t.mitigations),
        escape_quoted(&t.transparent_hugepage),
        sysctls,
    )
}

pub fn claim_entry_to_json(c: &ClaimEntry) -> String {
    format!(
        "{{\"id\": {}, \"workload\": {}, \"budget_ref\": {}, \"metric_kind\": {}, \"direction\": {}, \"status\": {}, \"reason\": {}, \"reproduce\": {}, \"distribution\": {{\"samples\": {}, \"min\": {}, \"p50\": {}, \"p95\": {}, \"p99\": {}, \"max\": {}, \"mean\": {}, \"unit\": {}}}}}",
        escape_quoted(&c.id),
        escape_quoted(&c.workload),
        escape_quoted(&c.budget_ref),
        escape_quoted(c.metric_kind.as_str()),
        escape_quoted(c.direction.as_str()),
        escape_quoted(c.status.as_str()),
        escape_quoted(&c.reason),
        escape_quoted(&c.reproduce),
        c.distribution.samples,
        format_float(c.distribution.min),
        format_float(c.distribution.p50),
        format_float(c.distribution.p95),
        format_float(c.distribution.p99),
        format_float(c.distribution.max),
        format_float(c.distribution.mean),
        escape_quoted(&c.distribution.unit),
    )
}

pub fn compare_rows_to_json(rows: &[CompareRow]) -> String {
    let mut out = String::from("[\n");
    for (i, r) in rows.iter().enumerate() {
        out.push_str(&format!(
            "  {{\"id\": {}, \"workload\": {}, \"metric_kind\": {}, \"direction\": {}, \"unit\": {}, \"base_p50\": {}, \"cand_p50\": {}, \"ratio_p50\": {}, \"base_p95\": {}, \"cand_p95\": {}, \"ratio_p95\": {}, \"base_p99\": {}, \"cand_p99\": {}, \"ratio_p99\": {}, \"base_mean\": {}, \"cand_mean\": {}, \"ratio_mean\": {}}}",
            escape_quoted(&r.id),
            escape_quoted(&r.workload),
            escape_quoted(r.metric_kind.as_str()),
            escape_quoted(r.direction.as_str()),
            escape_quoted(&r.unit),
            format_float(r.base_p50),
            format_float(r.cand_p50),
            format_json_ratio(r.ratio_p50),
            format_float(r.base_p95),
            format_float(r.cand_p95),
            format_json_ratio(r.ratio_p95),
            format_float(r.base_p99),
            format_float(r.cand_p99),
            format_json_ratio(r.ratio_p99),
            format_float(r.base_mean),
            format_float(r.cand_mean),
            format_json_ratio(r.ratio_mean),
        ));
        if i + 1 < rows.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push(']');
    out
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == '#' {
            return &line[..idx];
        }
    }
    line
}

fn split_key_value(line: &str) -> Option<(&str, &str)> {
    let mut in_str = false;
    let mut escaped = false;
    for (idx, ch) in line.char_indices() {
        if in_str {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_str = false;
            }
        } else if ch == '"' {
            in_str = true;
        } else if ch == '=' {
            return Some((line[..idx].trim(), line[idx + 1..].trim()));
        }
    }
    None
}

fn parse_toml_key(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.starts_with('"') {
        parse_toml_str(trimmed)
    } else if !trimmed.is_empty()
        && trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        Ok(trimmed.to_string())
    } else {
        Err(format!("invalid bare key `{trimmed}`"))
    }
}

fn parse_toml_str(raw: &str) -> Result<String, String> {
    let s = raw.trim();
    if !(s.starts_with('"') && s.ends_with('"') && s.len() >= 2) {
        return Err(format!("expected quoted string, got `{s}`"));
    }
    let mut out = String::new();
    let mut chars = s[1..s.len() - 1].chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('u') => {
                    let hex: String = chars.by_ref().take(4).collect();
                    let code = u32::from_str_radix(&hex, 16)
                        .map_err(|_| format!("invalid unicode escape `\\u{hex}`"))?;
                    let ch = char::from_u32(code)
                        .ok_or_else(|| format!("invalid unicode scalar `{code}`"))?;
                    out.push(ch);
                }
                Some(other) => return Err(format!("unsupported escape `\\{other}`")),
                None => return Err("dangling escape".into()),
            }
        } else if c == '"' {
            return Err("unescaped quote inside string".into());
        } else {
            out.push(c);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_machine(hostname: &str, cpu: &str) -> MachineIdentity {
        MachineIdentity {
            hostname: hostname.to_string(),
            cpu_model: cpu.to_string(),
            logical_cores: 4,
            physical_cores: 2,
            ram_mib: 16_384,
            kernel: "Linux 7.3.6-arch1-1".to_string(),
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
        }
    }

    fn sample_tuning() -> TuningMetadata {
        let mut extra = BTreeMap::new();
        extra.insert("kernel.randomize_va_space".into(), "2".into());
        TuningMetadata {
            cpu_affinity: "0-3".into(),
            process_priority: "nice=0".into(),
            io_mode: "buffered".into(),
            net_mode: "default".into(),
            perf_event_paranoid: "0".into(),
            cpu_governor: "schedutil".into(),
            mitigations: "mitigated=10, not_affected=5, vulnerable=0, other=0".into(),
            transparent_hugepage: "always".into(),
            extra_sysctls: extra,
        }
    }

    fn sample_suite(machine: MachineIdentity, wall_p50: f64, count_p50: f64) -> ClaimSuite {
        ClaimSuite {
            schema_version: CLAIM_SCHEMA_VERSION,
            captured_utc: "2026-12-02T23:55:00Z".into(),
            git_commit: "deadbeef".into(),
            profile: BaselineProfile::LinuxDefault,
            machine,
            tuning: sample_tuning(),
            reproduce: "python3 -I tools/scripts/bench.py --baseline linux --config default".into(),
            claims: vec![
                ClaimEntry {
                    id: "null_syscall".into(),
                    workload: "Linux getpid null syscall".into(),
                    budget_ref: "kernel_handle_op".into(),
                    metric_kind: MetricKind::WallTime,
                    direction: MetricDirection::LowerIsBetter,
                    status: ClaimStatus::Ok,
                    reason: String::new(),
                    distribution: Distribution {
                        samples: 100,
                        min: wall_p50 * 0.9,
                        p50: wall_p50,
                        p95: wall_p50 * 1.1,
                        p99: wall_p50 * 1.2,
                        max: wall_p50 * 1.5,
                        mean: wall_p50 * 1.02,
                        unit: "ns".into(),
                    },
                    reproduce: "soliton-bench run-micro --profile default".into(),
                },
                ClaimEntry {
                    id: "det_instructions".into(),
                    workload: "Deterministic ring+claim workload instruction count".into(),
                    budget_ref: "det_count_gate".into(),
                    metric_kind: MetricKind::Count,
                    direction: MetricDirection::LowerIsBetter,
                    status: ClaimStatus::Ok,
                    reason: String::new(),
                    distribution: Distribution {
                        samples: 1,
                        min: count_p50,
                        p50: count_p50,
                        p95: count_p50,
                        p99: count_p50,
                        max: count_p50,
                        mean: count_p50,
                        unit: "instructions".into(),
                    },
                    reproduce: "python3 -I tools/scripts/bench.py --count-gate".into(),
                },
            ],
        }
    }

    #[test]
    fn toml_round_trip_preserves_all_fields() {
        let suite = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let toml_text = suite.to_toml();
        let parsed = ClaimSuite::from_toml(&toml_text).expect("TOML round-trip must succeed");
        assert_eq!(parsed, suite);

        let json_text = suite.to_json();
        assert!(json_text.contains("\"profile\": \"linux-default\""));
        assert!(json_text.contains("\"id\": \"null_syscall\""));
    }

    #[test]
    fn refuses_cross_machine_wall_clock_comparison_adr019() {
        let base = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let cand = sample_suite(sample_machine("host-b", "AMD Ryzen 9"), 180.0, 490_000.0);

        let err = compare_suites(&base, &cand).expect_err("cross-machine wall_time MUST fail");
        match err {
            CompareError::CrossMachineWallClock { claim_id, .. } => {
                assert_eq!(claim_id, "null_syscall");
            }
            other => panic!("expected CrossMachineWallClock, got {other:?}"),
        }
    }

    #[test]
    fn permits_cross_machine_count_comparison_adr019() {
        let mut base = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let mut cand = sample_suite(sample_machine("host-b", "AMD Ryzen 9"), 180.0, 450_000.0);
        base.claims.retain(|c| c.metric_kind == MetricKind::Count);
        cand.claims.retain(|c| c.metric_kind == MetricKind::Count);

        let rows =
            compare_suites(&base, &cand).expect("cross-machine deterministic count MUST succeed");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "det_instructions");
        assert!((rows[0].ratio_p50 - 0.9).abs() < 1e-9);
    }

    #[test]
    fn permits_same_machine_wall_clock_comparison_with_ratio() {
        let base = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let cand = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 150.0, 500_000.0);
        let rows = compare_suites(&base, &cand).expect("same-machine comparison succeeds");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "null_syscall");
        assert!((rows[0].ratio_p50 - 0.75).abs() < 1e-9);
    }

    #[test]
    fn rejects_duplicate_claim_ids_and_non_finite_floats() {
        let mut dup = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let extra = dup.claims[0].clone();
        dup.claims.push(extra);
        let err = dup.validate().expect_err("duplicate claim id MUST fail");
        assert!(err.contains("duplicate claim id"), "unexpected err: {err}");

        let dup_toml = dup.to_toml();
        assert!(ClaimSuite::from_toml(&dup_toml).is_err());

        let cmp_err = compare_suites(
            &dup,
            &sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0),
        )
        .expect_err("compare_suites MUST reject duplicate claim ids");
        assert!(matches!(cmp_err, CompareError::DuplicateClaimId { .. }));

        let mut bad_float =
            sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        bad_float.claims[0].distribution.p95 = f64::NAN;
        assert!(bad_float.validate().is_err());
    }

    #[test]
    fn rejects_direction_mismatch_in_compare_suites() {
        let base = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let mut cand = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 150.0, 500_000.0);
        cand.claims[0].direction = MetricDirection::HigherIsBetter;
        let err = compare_suites(&base, &cand).expect_err("direction mismatch MUST fail");
        assert!(matches!(
            err,
            CompareError::DirectionMismatch { ref claim_id, .. } if claim_id == "null_syscall"
        ));
    }

    #[test]
    fn compare_rows_to_json_serializes_non_finite_ratios_as_null() {
        let base = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 0.0);
        let cand = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 150.0, 42.0);
        let rows = compare_suites(&base, &cand).expect("same-machine comparison succeeds");
        assert_eq!(rows.len(), 2);
        assert!((rows[0].ratio_p50 - 0.75).abs() < 1e-9);
        assert!(rows[1].ratio_p50.is_infinite());
        assert!(rows[1].ratio_p95.is_infinite());
        assert!(rows[1].ratio_p99.is_infinite());
        assert!(rows[1].ratio_mean.is_infinite());

        let json = compare_rows_to_json(&rows);
        assert!(json.contains("\"ratio_p50\": 0.75"), "json was:\n{json}");
        assert!(json.contains("\"ratio_p50\": null"), "json was:\n{json}");
        assert!(json.contains("\"ratio_p95\": null"), "json was:\n{json}");
        assert!(json.contains("\"ratio_p99\": null"), "json was:\n{json}");
        assert!(json.contains("\"ratio_mean\": null"), "json was:\n{json}");
        assert!(!json.contains("\"ratio_p50\": 0.0"), "json was:\n{json}");
        assert!(!json.contains("\"ratio_p95\": 0.0"), "json was:\n{json}");
        assert!(!json.contains("\"ratio_p99\": 0.0"), "json was:\n{json}");
        assert!(!json.contains("\"ratio_mean\": 0.0"), "json was:\n{json}");
    }

    #[test]
    fn from_toml_rejects_duplicate_keys_in_same_table() {
        let suite = sample_suite(sample_machine("host-a", "Intel i7-5500U"), 200.0, 500_000.0);
        let valid = suite.to_toml();

        let cases = [
            (
                "root",
                valid.replacen(
                    "schema_version = 1\n",
                    "schema_version = 1\nschema_version = 1\n",
                    1,
                ),
            ),
            (
                "[machine]",
                valid.replacen(
                    "hostname = \"host-a\"\n",
                    "hostname = \"host-a\"\nhostname = \"host-b\"\n",
                    1,
                ),
            ),
            (
                "[tuning]",
                valid.replacen(
                    "io_mode = \"buffered\"\n",
                    "io_mode = \"buffered\"\nio_mode = \"direct\"\n",
                    1,
                ),
            ),
            (
                "[tuning.extra_sysctls]",
                valid.replacen(
                    "\"kernel.randomize_va_space\" = \"2\"\n",
                    "\"kernel.randomize_va_space\" = \"2\"\n\"kernel.randomize_va_space\" = \"0\"\n",
                    1,
                ),
            ),
            (
                "[[claims]]",
                valid.replacen(
                    "p50 = 200.0\n",
                    "p50 = 200.0\np50 = 100.0\n",
                    1,
                ),
            ),
        ];

        for (table, bad_toml) in cases {
            let err = ClaimSuite::from_toml(&bad_toml)
                .expect_err(&format!("duplicate key in {table} MUST be rejected"));
            assert!(
                err.contains("duplicate key") && err.contains(table),
                "unexpected error for {table}: {err}"
            );
        }
    }
}
