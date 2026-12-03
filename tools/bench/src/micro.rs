// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Pure-Rust safe host Linux micro-benchmarks covering `docs/plan/16-principles-and-requirements.md` §5.
//!
//! Zero `unsafe`, zero external crates. Measures:
//! 1. `null_syscall`: Linux `getpid` syscall latency (`ns/call`)
//! 2. `pipe_ipc_rtt`: cross-process (or two-thread fallback) 8-byte pipe round-trip (`us/rtt`)
//! 3. `thread_ctx_switch`: same-process OS thread ping-pong context switch (`us/switch`)
//! 4. `anon_page_fault`: demand-paged anonymous 4 KiB page fault latency (`us/page`)
//! 5. `file_copy_buffered`: buffered 4 MiB file copy via page cache (`ms/copy`)
//! 6. `file_copy_fsync`: durable 4 MiB file copy with `sync_all()` (`ms/copy`)

use std::fs::{self, File};
use std::hint::black_box;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::Instant;

use crate::claim::{ClaimEntry, ClaimStatus, MetricDirection, MetricKind};
use crate::stats::Distribution;

const PAGE_SIZE: usize = 4096;
/// Keep every anonymous allocation strictly below the 2 MiB PMD huge-page size
/// (256 touched pages + 1 header page = 1028 KiB < 2048 KiB) so Linux cannot
/// coalesce faults into 2 MiB THP even when `transparent_hugepage = always`.
const MAX_NON_THP_CHUNK_PAGES: usize = 256;
/// Exceed glibc's default 128 KiB `M_MMAP_THRESHOLD` so every chunk comes from
/// fresh `mmap(MAP_ANONYMOUS)` demand-zero pages rather than recycled `brk` heap.
const MIN_MMAP_ALLOC_PAGES: usize = 34;
/// Require at least 90% of touched 4 KiB pages to incur real minor page faults
/// inside the timed loop (2 MiB THP coalescing drops this to ~0.2%, 64 KiB mTHP to ~6%).
const MIN_MINOR_FAULT_RATIO_PCT: u64 = 90;
const COPY_CHUNK_SIZE: usize = 64 * 1024;
const SHUTDOWN_SENTINEL: u64 = u64::MAX;

static TEMP_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Options controlling micro-benchmark sample counts and workload sizes.
#[derive(Debug, Clone)]
pub struct MicroConfig {
    pub samples: usize,
    pub syscall_batch: usize,
    pub ctx_round_trips_per_sample: usize,
    pub pages_per_sample: usize,
    pub file_copy_bytes: usize,
    pub file_copy_samples: usize,
    pub scratch_dir: PathBuf,
    pub cross_process_ipc: bool,
    pub reproduce: String,
}

impl MicroConfig {
    /// Derive the file-copy sample count from the primary micro-benchmark sample count
    /// so default runs and explicit `--samples N` replays execute identical sample counts.
    pub fn file_copy_samples_for(samples: usize) -> usize {
        (samples / 4).clamp(4, 25)
    }

    /// Production baseline configuration for host Linux measurement.
    pub fn host_default(scratch_dir: PathBuf, cross_process_ipc: bool) -> Self {
        let samples = 100;
        Self {
            samples,
            syscall_batch: 512,
            ctx_round_trips_per_sample: 32,
            // 256 x 4 KiB = 1 MiB per sample (< 2 MiB PMD THP size) so each
            // allocation faults genuine 4 KiB pages even when THP=always is active.
            pages_per_sample: MAX_NON_THP_CHUNK_PAGES,
            file_copy_bytes: 4 * 1024 * 1024,
            file_copy_samples: Self::file_copy_samples_for(samples),
            scratch_dir,
            cross_process_ipc,
            reproduce: format_micro_reproduce("linux-default", samples, None, 1, None),
        }
    }

    /// Fast sanity configuration for unit tests (finishes in < 0.2 s).
    pub fn fast_test(scratch_dir: PathBuf) -> Self {
        Self {
            samples: 8,
            syscall_batch: 64,
            ctx_round_trips_per_sample: 8,
            pages_per_sample: 64,
            file_copy_bytes: 256 * 1024,
            file_copy_samples: 4,
            scratch_dir,
            cross_process_ipc: false,
            reproduce: format_micro_reproduce("linux-default", 8, None, 1, None),
        }
    }
}

/// Count logical CPUs represented by a Linux `Cpus_allowed_list` string (e.g. `0-1`, `0,2`, `0-1,4-5`).
fn count_cpus_in_list(list: &str) -> Option<u32> {
    let trimmed = list.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut total: u32 = 0;
    for part in trimmed.split(',') {
        let token = part.trim();
        if let Some((lo_s, hi_s)) = token.split_once('-') {
            let lo = lo_s.trim().parse::<u32>().ok()?;
            let hi = hi_s.trim().parse::<u32>().ok()?;
            if hi < lo {
                return None;
            }
            total = total.checked_add(hi - lo + 1)?;
        } else {
            let _ = token.parse::<u32>().ok()?;
            total = total.checked_add(1)?;
        }
    }
    Some(total)
}

/// Format an exact one-command reproduction string for `soliton-bench run-micro`,
/// including `--profile`, `--samples`, optional `--scratch-dir`, and `taskset -c`
/// whenever CPU affinity is restricted to a subset of host logical cores.
pub fn format_micro_reproduce(
    profile: &str,
    samples: usize,
    cpu_affinity: Option<&str>,
    logical_cores: u32,
    scratch_dir_arg: Option<&str>,
) -> String {
    let mut cmd = format!(
        "cargo run --release -p soliton-bench -- run-micro --profile {profile} --samples {samples}"
    );
    if let Some(dir) = scratch_dir_arg
        && !dir.trim().is_empty()
    {
        cmd.push_str(" --scratch-dir ");
        cmd.push_str(dir.trim());
    }
    if let Some(aff) = cpu_affinity {
        let aff = aff.trim();
        if !aff.is_empty()
            && aff != "unknown"
            && let Some(pinned_cpus) = count_cpus_in_list(aff)
            && pinned_cpus > 0
            && pinned_cpus < logical_cores
        {
            return format!("taskset -c {aff} {cmd}");
        }
    }
    cmd
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(parent: &Path, label: &str) -> Result<Self, String> {
        fs::create_dir_all(parent).map_err(|e| {
            format!(
                "failed to create scratch parent `{}`: {e}",
                parent.display()
            )
        })?;
        let seq = TEMP_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = parent.join(format!(
            "soliton-bench-{label}-{}-{seq}",
            std::process::id()
        ));
        fs::create_dir_all(&dir)
            .map_err(|e| format!("failed to create temp dir `{}`: {e}", dir.display()))?;
        Ok(Self { path: dir })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

struct ChildGuard {
    child: Child,
}

impl ChildGuard {
    fn new(child: Child) -> Self {
        Self { child }
    }
}

impl Drop for ChildGuard {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Echo worker invoked by `soliton-bench internal-pipe-echo` for cross-process pipe RTT.
pub fn run_pipe_echo_worker() -> Result<(), String> {
    let mut stdin = io::stdin().lock();
    let mut stdout = io::stdout().lock();
    let mut buf = [0u8; 8];
    loop {
        match stdin.read_exact(&mut buf) {
            Ok(()) => {
                stdout
                    .write_all(&buf)
                    .map_err(|e| format!("pipe echo write failed: {e}"))?;
                stdout
                    .flush()
                    .map_err(|e| format!("pipe echo flush failed: {e}"))?;
            }
            Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(e) => return Err(format!("pipe echo read failed: {e}")),
        }
    }
}

/// 1. Null syscall (`getpid`) latency in nanoseconds per call.
pub fn bench_null_syscall(samples: usize, batch: usize) -> Result<ClaimEntry, String> {
    let samples = samples.max(1);
    let batch = batch.max(1);

    // Warm up caches and branch predictors.
    for _ in 0..batch {
        black_box(std::process::id());
    }

    let mut vals = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..batch {
            black_box(std::process::id());
        }
        let ns_per_call = t0.elapsed().as_nanos() as f64 / (batch as f64);
        vals.push(ns_per_call);
    }

    let distribution = Distribution::from_samples(&vals, "ns")?;
    Ok(ClaimEntry {
        id: "null_syscall".into(),
        workload: format!("Linux getpid null syscall ({batch} calls/sample)"),
        budget_ref: "kernel_handle_op".into(),
        metric_kind: MetricKind::WallTime,
        direction: MetricDirection::LowerIsBetter,
        status: ClaimStatus::Ok,
        reason: String::new(),
        distribution,
        reproduce: format_micro_reproduce("linux-default", samples, None, 1, None),
    })
}

/// 2. Pipe/IPC 8-byte round-trip latency in microseconds.
pub fn bench_pipe_ipc_rtt(samples: usize, cross_process: bool) -> Result<ClaimEntry, String> {
    let samples = samples.max(1);
    let (vals, mode_label) = if cross_process {
        (measure_pipe_cross_process(samples)?, "cross-process pipe")
    } else {
        (measure_pipe_two_threads(samples)?, "two-thread OS pipe")
    };

    let distribution = Distribution::from_samples(&vals, "us")?;
    Ok(ClaimEntry {
        id: "pipe_ipc_rtt".into(),
        workload: format!("8-byte IPC round-trip ({mode_label})"),
        budget_ref: "ipc_rtt".into(),
        metric_kind: MetricKind::WallTime,
        direction: MetricDirection::LowerIsBetter,
        status: ClaimStatus::Ok,
        reason: String::new(),
        distribution,
        reproduce: format_micro_reproduce("linux-default", samples, None, 1, None),
    })
}

fn measure_pipe_cross_process(samples: usize) -> Result<Vec<f64>, String> {
    let child = Command::new("/proc/self/exe")
        .arg("internal-pipe-echo")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()
        .map_err(|e| format!("failed to spawn `/proc/self/exe`: {e}"))?;
    let mut guard = ChildGuard::new(child);

    let mut to_child = guard
        .child
        .stdin
        .take()
        .ok_or_else(|| "missing child stdin pipe".to_string())?;
    let mut from_child = guard
        .child
        .stdout
        .take()
        .ok_or_else(|| "missing child stdout pipe".to_string())?;

    let mut reply = [0u8; 8];
    // Warm up the child process and pipe buffers.
    for seq in 0..8u64 {
        let token = seq.to_le_bytes();
        to_child
            .write_all(&token)
            .map_err(|e| format!("pipe warmup write failed: {e}"))?;
        to_child
            .flush()
            .map_err(|e| format!("pipe warmup flush failed: {e}"))?;
        from_child
            .read_exact(&mut reply)
            .map_err(|e| format!("pipe warmup read failed: {e}"))?;
        if reply != token {
            return Err("pipe echo warmup token mismatch".into());
        }
    }

    let mut vals = Vec::with_capacity(samples);
    for seq in 0..samples {
        let token = (seq as u64).wrapping_add(100).to_le_bytes();
        let t0 = Instant::now();
        to_child
            .write_all(&token)
            .map_err(|e| format!("pipe write failed: {e}"))?;
        to_child
            .flush()
            .map_err(|e| format!("pipe flush failed: {e}"))?;
        from_child
            .read_exact(&mut reply)
            .map_err(|e| format!("pipe read failed: {e}"))?;
        let us = t0.elapsed().as_nanos() as f64 / 1_000.0;
        if reply != token {
            return Err("pipe echo payload mismatch".into());
        }
        vals.push(us);
    }

    drop(to_child);
    drop(from_child);
    let _ = guard.child.wait();
    Ok(vals)
}

fn measure_pipe_two_threads(samples: usize) -> Result<Vec<f64>, String> {
    let (mut req_r, mut req_w) =
        io::pipe().map_err(|e| format!("failed to create request OS pipe: {e}"))?;
    let (mut rep_r, mut rep_w) =
        io::pipe().map_err(|e| format!("failed to create reply OS pipe: {e}"))?;

    let worker = thread::spawn(move || -> Result<(), String> {
        let mut buf = [0u8; 8];
        loop {
            match req_r.read_exact(&mut buf) {
                Ok(()) => {
                    rep_w
                        .write_all(&buf)
                        .map_err(|e| format!("worker pipe write failed: {e}"))?;
                }
                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(()),
                Err(e) => return Err(format!("worker pipe read failed: {e}")),
            }
        }
    });

    let mut reply = [0u8; 8];
    for seq in 0..4u64 {
        let token = seq.to_le_bytes();
        req_w
            .write_all(&token)
            .map_err(|e| format!("pipe warmup write failed: {e}"))?;
        rep_r
            .read_exact(&mut reply)
            .map_err(|e| format!("pipe warmup read failed: {e}"))?;
    }

    let mut vals = Vec::with_capacity(samples);
    for seq in 0..samples {
        let token = (seq as u64).wrapping_add(1).to_le_bytes();
        let t0 = Instant::now();
        req_w
            .write_all(&token)
            .map_err(|e| format!("pipe write failed: {e}"))?;
        rep_r
            .read_exact(&mut reply)
            .map_err(|e| format!("pipe read failed: {e}"))?;
        let us = t0.elapsed().as_nanos() as f64 / 1_000.0;
        if reply != token {
            return Err("two-thread pipe echo mismatch".into());
        }
        vals.push(us);
    }

    drop(req_w);
    drop(rep_r);
    worker
        .join()
        .map_err(|_| "pipe worker thread panicked".to_string())??;
    Ok(vals)
}

/// 3. Same-process OS thread context switch ping-pong latency in microseconds per switch.
pub fn bench_thread_ctx_switch(
    samples: usize,
    round_trips_per_sample: usize,
) -> Result<ClaimEntry, String> {
    let samples = samples.max(1);
    let round_trips = round_trips_per_sample.max(1);

    // turn == 0 -> main's turn; turn == 1 -> worker's turn; SHUTDOWN_SENTINEL -> exit.
    let turn = Arc::new(AtomicU64::new(0));
    let worker_turn = Arc::clone(&turn);
    let main_thread = thread::current();

    let worker = thread::spawn(move || {
        loop {
            loop {
                let state = worker_turn.load(Ordering::Acquire);
                if state != 0 {
                    if state == SHUTDOWN_SENTINEL {
                        return;
                    }
                    break;
                }
                thread::park();
            }
            worker_turn.store(0, Ordering::Release);
            main_thread.unpark();
        }
    });

    let worker_handle = worker.thread().clone();

    // Warmup ping-pongs.
    for _ in 0..8 {
        turn.store(1, Ordering::Release);
        worker_handle.unpark();
        while turn.load(Ordering::Acquire) != 0 {
            thread::park();
        }
    }

    let mut vals = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..round_trips {
            turn.store(1, Ordering::Release);
            worker_handle.unpark();
            while turn.load(Ordering::Acquire) != 0 {
                thread::park();
            }
        }
        let switches = (round_trips * 2) as f64;
        let us_per_switch = (t0.elapsed().as_nanos() as f64 / 1_000.0) / switches;
        vals.push(us_per_switch);
    }

    turn.store(SHUTDOWN_SENTINEL, Ordering::Release);
    worker_handle.unpark();
    worker
        .join()
        .map_err(|_| "context-switch worker panicked".to_string())?;

    let distribution = Distribution::from_samples(&vals, "us")?;
    Ok(ClaimEntry {
        id: "thread_ctx_switch".into(),
        workload: format!(
            "Same-process OS thread park/unpark ping-pong ({round_trips} round-trips/sample)"
        ),
        budget_ref: "thread_ctx_switch".into(),
        metric_kind: MetricKind::WallTime,
        direction: MetricDirection::LowerIsBetter,
        status: ClaimStatus::Ok,
        reason: String::new(),
        distribution,
        reproduce: format_micro_reproduce("linux-default", samples, None, 1, None),
    })
}

fn read_self_minflt() -> Option<u64> {
    let stat = fs::read_to_string("/proc/self/stat").ok()?;
    let rparen = stat.rfind(')')?;
    // Field 10 (minflt) is index 7 after `)` (field 3 is index 0).
    stat[rparen + 1..]
        .split_whitespace()
        .nth(7)?
        .parse::<u64>()
        .ok()
}

fn parse_smaps_anon_huge_kib(smaps: &str) -> Option<u64> {
    for line in smaps.lines() {
        if let Some(rest) = line.strip_prefix("AnonHugePages:") {
            return rest.split_whitespace().next()?.parse::<u64>().ok();
        }
    }
    None
}

fn read_self_anon_huge_kib() -> Option<u64> {
    let smaps = fs::read_to_string("/proc/self/smaps_rollup").ok()?;
    parse_smaps_anon_huge_kib(&smaps)
}

fn validate_anon_page_fault_observation(
    expected_pages: u64,
    observed_minflts: Option<u64>,
    anon_huge_before_kib: Option<u64>,
    anon_huge_after_kib: Option<u64>,
) -> Result<(), String> {
    if let (Some(before), Some(after)) = (anon_huge_before_kib, anon_huge_after_kib)
        && after > before
    {
        return Err(format!(
            "anon_page_fault observed THP coalescing (AnonHugePages grew from {before} KiB to {after} KiB); refusing to report amortized huge-page faults as 4 KiB page-fault latency"
        ));
    }
    if let Some(observed) = observed_minflts {
        let min_required = expected_pages
            .saturating_mul(MIN_MINOR_FAULT_RATIO_PCT)
            .div_ceil(100)
            .max(1);
        if observed < min_required {
            return Err(format!(
                "anon_page_fault observed only {observed} minor faults across {expected_pages} touched 4 KiB pages (minimum required: {min_required}); pages were pre-faulted or coalesced into huge pages"
            ));
        }
    }
    Ok(())
}

/// 4. Anonymous demand-paged 4 KiB page-fault latency in microseconds per page.
pub fn bench_anon_page_fault(
    samples: usize,
    pages_per_sample: usize,
) -> Result<ClaimEntry, String> {
    // Cap to 64 samples to bound resident memory per run.
    let samples = samples.clamp(1, 64);
    let pages_per_sample = pages_per_sample.max(1);
    let total_pages = (samples as u64).saturating_mul(pages_per_sample as u64);
    let chunks_per_sample = pages_per_sample.div_ceil(MAX_NON_THP_CHUNK_PAGES);

    let anon_huge_before = read_self_anon_huge_kib();
    // Hold all sample allocations until measurement completes so glibc never
    // frees an mmap chunk mid-run and raises its dynamic M_MMAP_THRESHOLD.
    let mut kept: Vec<Vec<u8>> = Vec::with_capacity(samples * chunks_per_sample);
    let mut vals = Vec::with_capacity(samples);
    let mut observed_minflts: u64 = 0;
    let mut minflt_available = true;

    for _ in 0..samples {
        let mut sample_ns = 0.0f64;
        let mut remaining_pages = pages_per_sample;
        while remaining_pages > 0 {
            let chunk_pages = remaining_pages.min(MAX_NON_THP_CHUNK_PAGES);
            // Allocate +1 page so page 0 absorbs glibc's mmap chunk header fault,
            // leaving pages 1..=chunk_pages 100% untouched demand-zero 4 KiB pages.
            // Every chunk stays strictly < 2 MiB and is faulted before allocating
            // the next chunk, so Linux populates 4 KiB PTEs and never coalesces THP.
            let alloc_pages = (chunk_pages + 1).max(MIN_MMAP_ALLOC_PAGES);
            let mut buf = vec![0u8; alloc_pages * PAGE_SIZE];

            let minflt_before = read_self_minflt();
            let t0 = Instant::now();
            for p in 1..=chunk_pages {
                buf[p * PAGE_SIZE] = (p as u8).wrapping_add(1);
            }
            black_box(&mut buf);
            sample_ns += t0.elapsed().as_nanos() as f64;
            let minflt_after = read_self_minflt();

            match (minflt_before, minflt_after) {
                (Some(before), Some(after)) => {
                    observed_minflts =
                        observed_minflts.saturating_add(after.saturating_sub(before));
                }
                _ => minflt_available = false,
            }
            kept.push(buf);
            remaining_pages -= chunk_pages;
        }
        let us_per_page = (sample_ns / 1_000.0) / (pages_per_sample as f64);
        vals.push(us_per_page);
    }
    black_box(&kept);
    let anon_huge_after = read_self_anon_huge_kib();
    drop(kept);

    validate_anon_page_fault_observation(
        total_pages,
        minflt_available.then_some(observed_minflts),
        anon_huge_before,
        anon_huge_after,
    )?;

    let distribution = Distribution::from_samples(&vals, "us")?;
    Ok(ClaimEntry {
        id: "anon_page_fault".into(),
        workload: format!(
            "Anonymous demand-zero 4 KiB page-fault touch ({pages_per_sample} pages/sample)"
        ),
        budget_ref: "page_fault".into(),
        metric_kind: MetricKind::WallTime,
        direction: MetricDirection::LowerIsBetter,
        status: ClaimStatus::Ok,
        reason: String::new(),
        distribution,
        reproduce: format_micro_reproduce("linux-default", samples, None, 1, None),
    })
}

/// 5 & 6. Buffered and `fsync` (`sync_all`) file copy latency in milliseconds per copy.
pub fn bench_file_copy(
    samples: usize,
    size_bytes: usize,
    fsync: bool,
    scratch_dir: &Path,
) -> Result<ClaimEntry, String> {
    let samples = samples.max(1);
    let size_bytes = size_bytes.max(COPY_CHUNK_SIZE);
    let mode_tag = if fsync { "fsync" } else { "buffered" };
    let guard = TempDirGuard::new(scratch_dir, mode_tag)?;

    let src_path = guard.path().join("source.bin");
    let dst_path = guard.path().join("dest.bin");

    // Populate source file with deterministic non-zero pattern so sparse-file tricks cannot trigger.
    {
        let mut src = File::create(&src_path)
            .map_err(|e| format!("failed to create `{}`: {e}", src_path.display()))?;
        let mut chunk = vec![0u8; COPY_CHUNK_SIZE];
        for (i, b) in chunk.iter_mut().enumerate() {
            *b = ((i * 31 + 17) & 0xff) as u8;
        }
        let mut remaining = size_bytes;
        while remaining > 0 {
            let n = remaining.min(COPY_CHUNK_SIZE);
            src.write_all(&chunk[..n])
                .map_err(|e| format!("failed to populate source file: {e}"))?;
            remaining -= n;
        }
        src.sync_all()
            .map_err(|e| format!("failed to sync source file: {e}"))?;
    }

    let mut buf = vec![0u8; COPY_CHUNK_SIZE];
    let mut vals = Vec::with_capacity(samples);

    for _ in 0..samples {
        let t0 = Instant::now();
        {
            let mut src =
                File::open(&src_path).map_err(|e| format!("failed to open source file: {e}"))?;
            let mut dst =
                File::create(&dst_path).map_err(|e| format!("failed to create dest file: {e}"))?;
            loop {
                let n = src
                    .read(&mut buf)
                    .map_err(|e| format!("source read failed: {e}"))?;
                if n == 0 {
                    break;
                }
                dst.write_all(&buf[..n])
                    .map_err(|e| format!("dest write failed: {e}"))?;
            }
            dst.flush().map_err(|e| format!("dest flush failed: {e}"))?;
            if fsync {
                dst.sync_all()
                    .map_err(|e| format!("dest sync_all failed: {e}"))?;
            }
        }
        let ms = t0.elapsed().as_nanos() as f64 / 1_000_000.0;
        vals.push(ms);
        let _ = fs::remove_file(&dst_path);
    }

    let size_mib = size_bytes as f64 / (1024.0 * 1024.0);
    let distribution = Distribution::from_samples(&vals, "ms")?;
    Ok(ClaimEntry {
        id: if fsync {
            "file_copy_fsync".into()
        } else {
            "file_copy_buffered".into()
        },
        workload: if fsync {
            format!("Durable file copy ({size_mib:.2} MiB, 64 KiB chunks + sync_all)")
        } else {
            format!("Buffered file copy ({size_mib:.2} MiB, 64 KiB chunks, page cache)")
        },
        budget_ref: "file_copy".into(),
        metric_kind: MetricKind::WallTime,
        direction: MetricDirection::LowerIsBetter,
        status: ClaimStatus::Ok,
        reason: String::new(),
        distribution,
        reproduce: format_micro_reproduce("linux-default", samples, None, 1, None),
    })
}

/// Run the full pure-Rust Linux host micro-benchmark suite.
pub fn run_micro_suite(cfg: &MicroConfig) -> Result<Vec<ClaimEntry>, String> {
    let mut claims = vec![
        bench_null_syscall(cfg.samples, cfg.syscall_batch)?,
        bench_pipe_ipc_rtt(cfg.samples, cfg.cross_process_ipc)?,
        bench_thread_ctx_switch(cfg.samples, cfg.ctx_round_trips_per_sample)?,
        bench_anon_page_fault(cfg.samples, cfg.pages_per_sample)?,
        bench_file_copy(
            cfg.file_copy_samples,
            cfg.file_copy_bytes,
            false,
            &cfg.scratch_dir,
        )?,
        bench_file_copy(
            cfg.file_copy_samples,
            cfg.file_copy_bytes,
            true,
            &cfg.scratch_dir,
        )?,
    ];
    for claim in &mut claims {
        claim.reproduce = cfg.reproduce.clone();
    }
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn micro_suite_runs_and_produces_valid_distributions() {
        let cfg = MicroConfig::fast_test(std::env::temp_dir());
        let claims = run_micro_suite(&cfg).expect("fast micro-benchmark suite must pass");
        assert_eq!(claims.len(), 6);
        let expected_ids = [
            "null_syscall",
            "pipe_ipc_rtt",
            "thread_ctx_switch",
            "anon_page_fault",
            "file_copy_buffered",
            "file_copy_fsync",
        ];
        for (claim, expected_id) in claims.iter().zip(expected_ids) {
            assert_eq!(claim.id, expected_id);
            assert_eq!(claim.status, ClaimStatus::Ok);
            assert_eq!(claim.metric_kind, MetricKind::WallTime);
            assert!(claim.distribution.samples >= 4);
            assert!(claim.distribution.min >= 0.0);
            assert!(claim.distribution.min <= claim.distribution.p50);
            assert!(claim.distribution.p50 <= claim.distribution.p95);
            assert!(claim.distribution.p95 <= claim.distribution.p99);
            assert!(claim.distribution.p99 <= claim.distribution.max);
            assert_eq!(claim.reproduce, cfg.reproduce);
            assert!(claim.reproduce.contains("--profile "));
            assert!(claim.reproduce.contains("--samples "));
        }
    }

    #[test]
    fn formats_micro_reproduce_with_profile_samples_and_affinity() {
        assert_eq!(
            format_micro_reproduce("linux-default", 64, Some("0-3"), 4, None),
            "cargo run --release -p soliton-bench -- run-micro --profile linux-default --samples 64"
        );
        assert_eq!(
            format_micro_reproduce(
                "linux-feature-matched",
                64,
                Some("0-1"),
                4,
                Some("target/bench-tmp")
            ),
            "taskset -c 0-1 cargo run --release -p soliton-bench -- run-micro --profile linux-feature-matched --samples 64 --scratch-dir target/bench-tmp"
        );
        assert_eq!(
            format_micro_reproduce("linux-feature-matched", 32, Some("0,2"), 4, None),
            "taskset -c 0,2 cargo run --release -p soliton-bench -- run-micro --profile linux-feature-matched --samples 32"
        );
        assert_eq!(
            format_micro_reproduce("linux-default", 100, Some("0"), 1, None),
            "cargo run --release -p soliton-bench -- run-micro --profile linux-default --samples 100"
        );
        assert_eq!(
            format_micro_reproduce("linux-default", 100, Some("unknown"), 4, None),
            "cargo run --release -p soliton-bench -- run-micro --profile linux-default --samples 100"
        );
    }

    #[test]
    fn anon_page_fault_validation_rejects_thp_coalescing_and_prefault() {
        // Exact THP coalescing symptom: 577 faults across 32,768 pages with 129024 KiB AnonHugePages.
        let thp_err =
            validate_anon_page_fault_observation(32_768, Some(577), Some(0), Some(129_024))
                .expect_err("THP AnonHugePages growth MUST be rejected");
        assert!(
            thp_err.contains("AnonHugePages"),
            "unexpected err: {thp_err}"
        );

        // Even without smaps_rollup, 577 / 32768 minor faults MUST be rejected.
        let low_flt_err = validate_anon_page_fault_observation(32_768, Some(577), None, None)
            .expect_err("THP-coalesced minor fault count MUST be rejected");
        assert!(
            low_flt_err.contains("minor faults"),
            "unexpected err: {low_flt_err}"
        );

        // Zero minor faults (pre-faulted allocation) MUST be rejected.
        assert!(validate_anon_page_fault_observation(512, Some(0), Some(0), Some(0)).is_err());

        // Genuine 4 KiB faulting (>= 90% minflt and 0 AnonHugePages growth) passes.
        assert!(
            validate_anon_page_fault_observation(16_384, Some(16_384), Some(0), Some(0)).is_ok()
        );
        assert!(
            validate_anon_page_fault_observation(16_384, Some(15_000), Some(2048), Some(2048))
                .is_ok()
        );
    }

    #[test]
    fn parses_smaps_rollup_anon_huge_kib() {
        let sample = "\
Rss:               12345 kB
Pss:               12000 kB
AnonHugePages:    129024 kB
ShmemPmdMapped:        0 kB
";
        assert_eq!(parse_smaps_anon_huge_kib(sample), Some(129_024));
        assert_eq!(parse_smaps_anon_huge_kib("Rss: 100 kB\n"), None);
    }

    #[test]
    fn host_default_file_copy_samples_matches_replay_formula() {
        let cfg = MicroConfig::host_default(std::env::temp_dir(), true);
        assert_eq!(cfg.samples, 100);
        assert_eq!(
            cfg.file_copy_samples,
            MicroConfig::file_copy_samples_for(cfg.samples)
        );
        assert_eq!(cfg.file_copy_samples, 25);
    }
}
