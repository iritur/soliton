// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Host Linux machine identity and read-only kernel tuning snapshot (ADR-019).
//!
//! Uses only safe `std::fs` reads of `/proc` and `/sys` so `soliton-bench`
//! stays 100% free of `unsafe` code and external dependencies.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// Hardware and kernel identity of the measurement host.
/// Wall-clock claims may only be compared when `MachineIdentity` matches (ADR-019).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineIdentity {
    pub hostname: String,
    pub cpu_model: String,
    pub logical_cores: u32,
    pub physical_cores: u32,
    pub ram_mib: u64,
    pub kernel: String,
    pub os: String,
    pub arch: String,
}

impl MachineIdentity {
    /// Concise one-line label used in error messages and table headers.
    pub fn short_id(&self) -> String {
        format!(
            "{} ({}, {}c/{}t, {} MiB, {}, {}/{})",
            self.hostname,
            self.cpu_model,
            self.physical_cores,
            self.logical_cores,
            self.ram_mib,
            self.kernel,
            self.os,
            self.arch,
        )
    }
}

/// Recorded runtime controls and read-only snapshot of root-only kernel settings.
/// Records unchangeable host parameters faithfully rather than assuming parity (R-EFF-1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TuningMetadata {
    pub cpu_affinity: String,
    pub process_priority: String,
    pub io_mode: String,
    pub net_mode: String,
    pub perf_event_paranoid: String,
    pub cpu_governor: String,
    pub mitigations: String,
    pub transparent_hugepage: String,
    pub extra_sysctls: BTreeMap<String, String>,
}

fn read_trimmed(path: &str) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn parse_cpuinfo(cpuinfo: &str) -> (String, u32, u32) {
    let mut model = String::new();
    let mut logical: u32 = 0;
    let mut cur_phys: Option<String> = None;
    let mut cur_core: Option<String> = None;
    let mut phys_pairs: BTreeSet<(String, String)> = BTreeSet::new();

    for line in cpuinfo.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            if let (Some(p), Some(c)) = (cur_phys.take(), cur_core.take()) {
                phys_pairs.insert((p, c));
            }
            continue;
        }
        let Some((key, val)) = trimmed.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "processor" => logical = logical.saturating_add(1),
            "model name" if model.is_empty() => model = val.to_string(),
            "physical id" => cur_phys = Some(val.to_string()),
            "core id" => cur_core = Some(val.to_string()),
            _ => {}
        }
    }
    if let (Some(p), Some(c)) = (cur_phys, cur_core) {
        phys_pairs.insert((p, c));
    }

    if model.is_empty() {
        model = "unknown".to_string();
    }
    if logical == 0 {
        logical = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1);
    }
    let physical = if phys_pairs.is_empty() {
        logical
    } else {
        phys_pairs.len() as u32
    };
    (model, logical, physical)
}

fn parse_meminfo_mib(meminfo: &str) -> u64 {
    for line in meminfo.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:")
            && let Some(tok) = rest.split_whitespace().next()
            && let Ok(kib) = tok.parse::<u64>()
        {
            return kib / 1024;
        }
    }
    0
}

fn parse_cpus_allowed(status: &str) -> String {
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("Cpus_allowed_list:") {
            return rest.trim().to_string();
        }
    }
    "unknown".to_string()
}

fn parse_self_nice(stat: &str) -> String {
    // `/proc/self/stat`: field 2 is `(comm)` which may contain spaces or parens,
    // so locate the final `)` and index fields after it (field 3 is index 0).
    // Field 19 (nice) is index 16 after `)`.
    let Some(rparen) = stat.rfind(')') else {
        return "unknown".to_string();
    };
    let fields: Vec<&str> = stat[rparen + 1..].split_whitespace().collect();
    if let Some(nice) = fields.get(16) {
        format!("nice={nice}")
    } else {
        "unknown".to_string()
    }
}

fn parse_active_bracket(raw: &str) -> String {
    if let Some(start) = raw.find('[')
        && let Some(end) = raw[start + 1..].find(']')
    {
        return raw[start + 1..start + 1 + end].to_string();
    }
    raw.trim().to_string()
}

fn read_mitigations_summary() -> String {
    let dir = Path::new("/sys/devices/system/cpu/vulnerabilities");
    let Ok(entries) = fs::read_dir(dir) else {
        return "unavailable".to_string();
    };
    let mut mitigated = 0u32;
    let mut not_affected = 0u32;
    let mut vulnerable = 0u32;
    let mut other = 0u32;

    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort();

    for name in names {
        let Ok(content) = fs::read_to_string(dir.join(&name)) else {
            continue;
        };
        let text = content.trim();
        if text.starts_with("Mitigation:") {
            mitigated += 1;
        } else if text.starts_with("Not affected") {
            not_affected += 1;
        } else if text.starts_with("Vulnerable") {
            vulnerable += 1;
        } else {
            other += 1;
        }
    }
    format!(
        "mitigated={mitigated}, not_affected={not_affected}, vulnerable={vulnerable}, other={other}"
    )
}

/// Capture the current host's `MachineIdentity` from Linux `/proc`.
pub fn capture_machine_identity() -> MachineIdentity {
    let hostname = read_trimmed("/proc/sys/kernel/hostname").unwrap_or_else(|| "unknown".into());
    let (cpu_model, logical_cores, physical_cores) = fs::read_to_string("/proc/cpuinfo")
        .map(|s| parse_cpuinfo(&s))
        .unwrap_or_else(|_| {
            let n = std::thread::available_parallelism()
                .map(|p| p.get() as u32)
                .unwrap_or(1);
            ("unknown".into(), n, n)
        });
    let ram_mib = fs::read_to_string("/proc/meminfo")
        .map(|s| parse_meminfo_mib(&s))
        .unwrap_or(0);
    let ostype = read_trimmed("/proc/sys/kernel/ostype").unwrap_or_else(|| "Linux".into());
    let osrelease = read_trimmed("/proc/sys/kernel/osrelease").unwrap_or_else(|| "unknown".into());

    MachineIdentity {
        hostname,
        cpu_model,
        logical_cores,
        physical_cores,
        ram_mib,
        kernel: format!("{ostype} {osrelease}"),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
    }
}

/// Capture the current process tuning knobs and read-only host kernel parameters.
pub fn capture_tuning_snapshot(
    io_mode: impl Into<String>,
    net_mode: impl Into<String>,
) -> TuningMetadata {
    let cpu_affinity = fs::read_to_string("/proc/self/status")
        .map(|s| parse_cpus_allowed(&s))
        .unwrap_or_else(|_| "unknown".into());
    let process_priority = fs::read_to_string("/proc/self/stat")
        .map(|s| parse_self_nice(&s))
        .unwrap_or_else(|_| "unknown".into());
    let perf_event_paranoid =
        read_trimmed("/proc/sys/kernel/perf_event_paranoid").unwrap_or_else(|| "unreadable".into());
    let cpu_governor = read_trimmed("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor")
        .unwrap_or_else(|| "unavailable".into());
    let mitigations = read_mitigations_summary();
    let transparent_hugepage = read_trimmed("/sys/kernel/mm/transparent_hugepage/enabled")
        .map(|s| parse_active_bracket(&s))
        .unwrap_or_else(|| "unavailable".into());

    let mut extra_sysctls = BTreeMap::new();
    for (key, path) in [
        (
            "kernel.randomize_va_space",
            "/proc/sys/kernel/randomize_va_space",
        ),
        (
            "kernel.sched_autogroup_enabled",
            "/proc/sys/kernel/sched_autogroup_enabled",
        ),
        ("sys.cpu.smt_active", "/sys/devices/system/cpu/smt/active"),
    ] {
        let val = read_trimmed(path).unwrap_or_else(|| "unavailable".into());
        extra_sysctls.insert(key.to_string(), val);
    }

    TuningMetadata {
        cpu_affinity,
        process_priority,
        io_mode: io_mode.into(),
        net_mode: net_mode.into(),
        perf_event_paranoid,
        cpu_governor,
        mitigations,
        transparent_hugepage,
        extra_sysctls,
    }
}

/// Format current UTC wall time as `YYYY-MM-DDTHH:MM:SSZ` using pure stdlib arithmetic.
pub fn current_utc_iso8601() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_unix_secs_utc(secs)
}

/// Howard Hinnant's civil-from-days conversion for UTC timestamps.
pub fn format_unix_secs_utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let hour = rem / 3_600;
    let min = (rem % 3_600) / 60;
    let sec = rem % 60;

    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{min:02}:{sec:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_proc_cpuinfo_and_meminfo() {
        let cpuinfo = "\
processor\t: 0
model name\t: Test CPU @ 3.0GHz
physical id\t: 0
core id\t\t: 0

processor\t: 1
model name\t: Test CPU @ 3.0GHz
physical id\t: 0
core id\t\t: 0

processor\t: 2
model name\t: Test CPU @ 3.0GHz
physical id\t: 0
core id\t\t: 1
";
        let (model, logical, physical) = parse_cpuinfo(cpuinfo);
        assert_eq!(model, "Test CPU @ 3.0GHz");
        assert_eq!(logical, 3);
        assert_eq!(physical, 2);

        let meminfo = "MemTotal:       16384000 kB\nMemFree:        1000000 kB\n";
        assert_eq!(parse_meminfo_mib(meminfo), 16_000);
    }

    #[test]
    fn parses_active_bracket_and_nice() {
        assert_eq!(parse_active_bracket("[always] madvise never"), "always");
        assert_eq!(parse_active_bracket("always [madvise] never"), "madvise");
        // Synthetic /proc/self/stat with nice = -5 at field 19 (index 16 after ')').
        let stat = "1234 (soliton bench) R 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 -5 1 0 99";
        assert_eq!(parse_self_nice(stat), "nice=-5");
    }

    #[test]
    fn formats_known_utc_timestamps() {
        assert_eq!(format_unix_secs_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_unix_secs_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn captures_host_identity_and_tuning() {
        let id = capture_machine_identity();
        assert!(id.logical_cores >= 1);
        assert!(!id.arch.is_empty());
        assert!(!id.os.is_empty());

        let tuning = capture_tuning_snapshot("buffered", "default");
        assert_eq!(tuning.io_mode, "buffered");
        assert_eq!(tuning.net_mode, "default");
        assert!(!tuning.cpu_affinity.is_empty());
    }
}
