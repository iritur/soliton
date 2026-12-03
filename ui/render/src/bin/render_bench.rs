// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Host CPU whole-frame benchmark runner for `sol-render` (M0.3).
//!
//! Sweeps all 18 matrix combinations (`1920x1080` and `2560x1440` x `1.0x`, `1.5x`,
//! `2.0x` x `text-heavy-desktop`, `scrolling-list`, `image-grid`) across both full
//! redraw (`100%`) and damage-clipped incremental redraw (`<= 5%`), reporting
//! 5-phase timing distributions (`min/p50/p95/p99/max`) and gating on `0` tracked
//! steady-state scratch allocations (`R-UI-2`).
//!
//! Reproduction command:
//!   `cargo run --release -p sol-render --bin soliton-render-bench`

use std::env;
use std::fs;
use std::process::ExitCode;
use std::thread;

use sol_render::{
    FrameDriver, M0_DECLARED_GAPS, Phase, RedrawMode, Resolution, ScaleFactor, WorkloadConfig,
    WorkloadKind,
};

struct BenchOpts {
    warmup: usize,
    full_frames: usize,
    inc_frames: usize,
}

fn parse_args() -> Result<BenchOpts, String> {
    let mut opts = BenchOpts {
        warmup: 3,
        full_frames: 20,
        inc_frames: 60,
    };
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--warmup" => {
                let v = args.next().ok_or("missing value for --warmup")?;
                opts.warmup = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --warmup value: {v}"))?
                    .max(2);
            }
            "--full-frames" => {
                let v = args.next().ok_or("missing value for --full-frames")?;
                opts.full_frames = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --full-frames value: {v}"))?
                    .max(1);
            }
            "--inc-frames" => {
                let v = args.next().ok_or("missing value for --inc-frames")?;
                opts.inc_frames = v
                    .parse::<usize>()
                    .map_err(|_| format!("invalid --inc-frames value: {v}"))?
                    .max(1);
            }
            "-h" | "--help" => {
                println!(
                    "Usage: soliton-render-bench [--warmup N] [--full-frames N] [--inc-frames N]"
                );
                std::process::exit(0);
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }
    Ok(opts)
}

fn detect_cpu_model() -> String {
    if let Ok(raw) = fs::read_to_string("/proc/cpuinfo") {
        for line in raw.lines() {
            if let Some(rest) = line.strip_prefix("model name")
                && let Some((_, val)) = rest.split_once(':')
            {
                return val.trim().to_string();
            }
        }
    }
    format!("{}-{}", env::consts::ARCH, env::consts::OS)
}

fn detect_kernel_release() -> String {
    fs::read_to_string("/proc/sys/kernel/osrelease")
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|_| env::consts::OS.to_string())
}

fn main() -> ExitCode {
    let opts = match parse_args() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("soliton-render-bench: {e}");
            return ExitCode::from(2);
        }
    };

    let cpu = detect_cpu_model();
    let kernel = detect_kernel_release();
    let threads = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let profile = if cfg!(debug_assertions) {
        "debug (unoptimized — use --release for authoritative numbers)"
    } else {
        "release"
    };

    println!("# Soliton M0.3 Frame-Phase Host Benchmark (sol-render pure-Rust software baseline)");
    println!("host_cpu:      {cpu} ({threads} logical threads; benchmark runs single-threaded)");
    println!(
        "host_os:       {} {} ({kernel})",
        env::consts::OS,
        env::consts::ARCH
    );
    println!("build_profile: {profile}");
    println!("reproduce:     cargo run --release -p sol-render --bin soliton-render-bench");
    println!(
        "samples:       warmup={} full_frames={} inc_frames={} matrix=2_res x 3_scale x 3_workloads x 2_modes (36 rows)",
        opts.warmup, opts.full_frames, opts.inc_frames
    );
    println!();

    println!(
        "{:<18} {:<9} {:<4} {:<7} {:>6} | {:>7} {:>7} {:>7} {:>7} {:>7} | {:>7} {:>7} {:>7} {:>7} {:>7} | {:>6}",
        "workload",
        "res",
        "scl",
        "mode",
        "dmg%",
        "lay_p50",
        "shp_p50",
        "ras_p50",
        "cmp_p50",
        "prs_p50",
        "tot_min",
        "tot_p50",
        "tot_p95",
        "tot_p99",
        "tot_max",
        "allocs"
    );
    println!("{}", "-".repeat(142));

    let mut total_rows = 0usize;
    let mut alloc_failures = 0usize;
    let mut damage_failures = 0usize;

    for mode in RedrawMode::ALL {
        let measured = match mode {
            RedrawMode::FullRedraw => opts.full_frames,
            RedrawMode::Incremental => opts.inc_frames,
        };
        for res in Resolution::BENCHMARK_ALL {
            for scale in ScaleFactor::ALL {
                for kind in WorkloadKind::ALL {
                    total_rows += 1;
                    let cfg = WorkloadConfig::new(kind, res, scale, mode);
                    let summary = match FrameDriver::run_benchmark(cfg, opts.warmup, measured) {
                        Ok(s) => s,
                        Err(e) => {
                            eprintln!(
                                "FAIL: {} {} {} {}: validation error: {e}",
                                kind.name(),
                                res.label(),
                                scale.label(),
                                mode.label()
                            );
                            return ExitCode::from(1);
                        }
                    };

                    let alloc_ok = summary.is_zero_alloc_steady_state();
                    if !alloc_ok {
                        alloc_failures += 1;
                    }
                    if mode == RedrawMode::Incremental
                        && (summary.max_damage_fraction <= 0.0
                            || summary.max_damage_fraction > 0.05)
                    {
                        damage_failures += 1;
                    }

                    let alloc_tag = if alloc_ok {
                        "0/ok".to_string()
                    } else {
                        format!(
                            "{}/{}",
                            summary.total_allocs.total_events(),
                            summary.all_capacity_stable
                        )
                    };

                    println!(
                        "{:<18} {:<9} {:<4} {:<7} {:>5.2}% | {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3} | {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3} | {:>6}",
                        kind.name(),
                        res.label(),
                        scale.label(),
                        mode.label(),
                        summary.max_damage_fraction * 100.0,
                        summary.phase(Phase::Layout).p50_ms(),
                        summary.phase(Phase::Shaping).p50_ms(),
                        summary.phase(Phase::Raster).p50_ms(),
                        summary.phase(Phase::Composite).p50_ms(),
                        summary.phase(Phase::Present).p50_ms(),
                        summary.total.min_ms(),
                        summary.total.p50_ms(),
                        summary.total.p95_ms(),
                        summary.total.p99_ms(),
                        summary.total.max_ms(),
                        alloc_tag
                    );
                }
            }
        }
    }

    println!();
    println!(
        "All times in milliseconds (ms). Phase columns show p50; total columns show min/p50/p95/p99/max."
    );
    println!();
    println!("Declared M0.3 gaps (ADR-020):");
    for gap in M0_DECLARED_GAPS {
        println!("  - {} [closes {}]: {}", gap.id, gap.milestone, gap.summary);
    }
    println!();
    println!(
        "Gate summary: rows={total_rows}/36 steady_state_alloc_failures={alloc_failures} incremental_damage_failures={damage_failures}"
    );

    if alloc_failures > 0 || damage_failures > 0 {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    }
}
