// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The benchmark harness and claims registry CLI (`soliton-bench`).
//!
//! Subcommands:
//!   run-micro [--profile default|feature-matched] [--samples N] [--scratch-dir DIR] [--json]
//!   det-workload [--iters N] [--json]
//!   machine [--json]
//!   compare <base.toml> <cand.toml> [--json]
//!   validate <claim.toml>
//!   internal-pipe-echo

use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use soliton_bench::claim::{
    BaselineProfile, CLAIM_SCHEMA_VERSION, ClaimSuite, compare_rows_to_json, compare_suites,
    machine_to_json, tuning_to_json,
};
use soliton_bench::det_workload::{DEFAULT_DET_ITERS, run_det_workload};
use soliton_bench::machine::{
    capture_machine_identity, capture_tuning_snapshot, current_utc_iso8601,
};
use soliton_bench::micro::{
    MicroConfig, format_micro_reproduce, run_micro_suite, run_pipe_echo_worker,
};

fn print_usage() {
    eprintln!(
        "\
soliton-bench — Soliton benchmark harness and claims registry (ADR-019, ADR-022)

Usage:
  soliton-bench run-micro [--profile default|feature-matched] [--samples N] [--scratch-dir DIR] [--json]
  soliton-bench det-workload [--iters N] [--json]
  soliton-bench machine [--json]
  soliton-bench compare <base.toml> <cand.toml> [--json]
  soliton-bench validate <claim.toml>"
    );
}

fn cmd_run_micro(args: &[String]) -> Result<(), String> {
    let mut profile = BaselineProfile::LinuxDefault;
    let mut samples: Option<usize> = None;
    let mut scratch_dir = env::temp_dir();
    let mut scratch_dir_arg: Option<String> = None;
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--profile" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| "--profile requires a value".to_string())?;
                profile = match raw.as_str() {
                    "default" | "linux-default" => BaselineProfile::LinuxDefault,
                    "feature-matched" | "linux-feature-matched" => {
                        BaselineProfile::LinuxFeatureMatched
                    }
                    "soliton" => BaselineProfile::Soliton,
                    other => return Err(format!("unknown --profile `{other}`")),
                };
            }
            "--samples" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| "--samples requires a positive integer".to_string())?;
                samples = Some(
                    raw.parse::<usize>()
                        .map_err(|e| format!("invalid --samples `{raw}`: {e}"))?,
                );
            }
            "--scratch-dir" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| "--scratch-dir requires a path".to_string())?;
                scratch_dir = PathBuf::from(raw);
                scratch_dir_arg = Some(raw.clone());
            }
            "--json" => json_out = true,
            other => return Err(format!("unknown argument `{other}` for run-micro")),
        }
        i += 1;
    }

    let mut cfg = MicroConfig::host_default(scratch_dir, true);
    if let Some(n) = samples {
        cfg.samples = n.max(1);
        cfg.file_copy_samples = MicroConfig::file_copy_samples_for(cfg.samples);
    }

    let io_mode = match profile {
        BaselineProfile::LinuxFeatureMatched => "fsync+direct-io",
        BaselineProfile::LinuxDefault => "buffered",
        BaselineProfile::Soliton => "soliton-native",
        // the python-side suites never go through run-micro; these arms only keep the match total
        BaselineProfile::Count
        | BaselineProfile::Boot
        | BaselineProfile::Footprint
        | BaselineProfile::Render => "not-applicable",
    };
    let net_mode = match profile {
        BaselineProfile::LinuxFeatureMatched => "single-flow-loopback",
        BaselineProfile::LinuxDefault => "default",
        BaselineProfile::Soliton => "soliton-native",
        BaselineProfile::Count
        | BaselineProfile::Boot
        | BaselineProfile::Footprint
        | BaselineProfile::Render => "not-applicable",
    };

    let machine = capture_machine_identity();
    let tuning = capture_tuning_snapshot(io_mode, net_mode);
    let reproduce = format_micro_reproduce(
        profile.as_str(),
        cfg.samples,
        Some(&tuning.cpu_affinity),
        machine.logical_cores,
        scratch_dir_arg.as_deref(),
    );
    cfg.reproduce = reproduce.clone();

    let claims = run_micro_suite(&cfg)?;
    let suite = ClaimSuite {
        schema_version: CLAIM_SCHEMA_VERSION,
        captured_utc: current_utc_iso8601(),
        git_commit: "unknown".into(),
        profile,
        machine,
        tuning,
        reproduce,
        claims,
    };
    suite.validate()?;

    if json_out {
        println!("{}", suite.to_json());
    } else {
        println!("{}", suite.to_toml());
    }
    Ok(())
}

fn cmd_det_workload(args: &[String]) -> Result<(), String> {
    let mut iters = DEFAULT_DET_ITERS;
    let mut json_out = false;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--iters" => {
                i += 1;
                let raw = args
                    .get(i)
                    .ok_or_else(|| "--iters requires a positive integer".to_string())?;
                iters = raw
                    .parse::<u64>()
                    .map_err(|e| format!("invalid --iters `{raw}`: {e}"))?;
            }
            "--json" => json_out = true,
            other => return Err(format!("unknown argument `{other}` for det-workload")),
        }
        i += 1;
    }

    let report = run_det_workload(iters)?;
    if json_out {
        println!("{}", report.to_json());
    } else {
        println!(
            "det-workload: iters={} ops={} ring_transfers={} bytes={} checksum=0x{:016x}",
            report.iters,
            report.ops_completed,
            report.ring_transfers,
            report.bytes_processed,
            report.checksum,
        );
    }
    Ok(())
}

fn cmd_machine(args: &[String]) -> Result<(), String> {
    let json_out = args.iter().any(|a| a == "--json");
    let machine = capture_machine_identity();
    let tuning = capture_tuning_snapshot("buffered", "default");
    if json_out {
        println!(
            "{{\"machine\": {}, \"tuning\": {}}}",
            machine_to_json(&machine),
            tuning_to_json(&tuning),
        );
    } else {
        println!("machine: {}", machine.short_id());
        println!(
            "tuning : affinity={} priority={} paranoid={} governor={} thp={}",
            tuning.cpu_affinity,
            tuning.process_priority,
            tuning.perf_event_paranoid,
            tuning.cpu_governor,
            tuning.transparent_hugepage,
        );
    }
    Ok(())
}

fn cmd_compare(args: &[String]) -> Result<(), String> {
    let mut paths: Vec<&str> = Vec::new();
    let mut json_out = false;
    for a in args {
        if a == "--json" {
            json_out = true;
        } else {
            paths.push(a.as_str());
        }
    }
    if paths.len() != 2 {
        return Err("compare expects `<base.toml> <cand.toml> [--json]`".into());
    }
    let base_raw =
        fs::read_to_string(paths[0]).map_err(|e| format!("failed to read `{}`: {e}", paths[0]))?;
    let cand_raw =
        fs::read_to_string(paths[1]).map_err(|e| format!("failed to read `{}`: {e}", paths[1]))?;
    let base = ClaimSuite::from_toml(&base_raw)?;
    let cand = ClaimSuite::from_toml(&cand_raw)?;
    let rows = compare_suites(&base, &cand).map_err(|e| e.to_string())?;
    if json_out {
        println!("{}", compare_rows_to_json(&rows));
    } else {
        println!(
            "{:<24} {:<10} {:>10} {:>10} {:>8} {:>10} {:>10} {:>8} {:<12}",
            "ID", "KIND", "BASE p50", "CAND p50", "RATIO", "BASE p99", "CAND p99", "RATIO", "UNIT"
        );
        for r in &rows {
            println!(
                "{:<24} {:<10} {:>10.2} {:>10.2} {:>7.2}x {:>10.2} {:>10.2} {:>7.2}x {:<12}",
                r.id,
                r.metric_kind.as_str(),
                r.base_p50,
                r.cand_p50,
                r.ratio_p50,
                r.base_p99,
                r.cand_p99,
                r.ratio_p99,
                r.unit,
            );
        }
    }
    Ok(())
}

fn cmd_validate(args: &[String]) -> Result<(), String> {
    let path = args
        .first()
        .ok_or_else(|| "validate expects `<claim.toml>`".to_string())?;
    let raw = fs::read_to_string(path).map_err(|e| format!("failed to read `{path}`: {e}"))?;
    let suite = ClaimSuite::from_toml(&raw)?;
    println!(
        "valid claim suite: profile={} machine={} claims={}",
        suite.profile.as_str(),
        suite.machine.hostname,
        suite.claims.len(),
    );
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(cmd) = args.first().map(String::as_str) else {
        print_usage();
        return Ok(());
    };
    let rest = &args[1..];
    match cmd {
        "run-micro" => cmd_run_micro(rest),
        "det-workload" => cmd_det_workload(rest),
        "machine" => cmd_machine(rest),
        "compare" => cmd_compare(rest),
        "validate" => cmd_validate(rest),
        "internal-pipe-echo" => run_pipe_echo_worker(),
        "-h" | "--help" | "help" => {
            print_usage();
            Ok(())
        }
        other => Err(format!("unknown subcommand `{other}` (try --help)")),
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}
