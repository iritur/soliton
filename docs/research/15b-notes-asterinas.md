> **Soliton research dossier — full notes behind study [`15b`](15b-companion-repositories.md), Asterinas's three repositories.** Prepared 2026-11-30 by an automated researcher from clones of each repository and of each upstream; nothing was built or run, and these notes were not re-checked by a second party. Evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3.

# Asterinas companion repositories: vostd, verus, tpm-core

Researcher: parallel-study researcher (c2). Date: 2026-11-30. Status: COMPLETE.

Scope: three companion repositories of the Asterinas project
(`asterinas/vostd`, `asterinas/verus`, `asterinas/tpm-core`), assessed for the
Soliton OS reuse decisions (kernel-core verification; secure and measured boot).

Tags used throughout:
- [CODE path] read in a source tree at a recorded commit
- [DOC url] official documentation or README, or a page read from the project's own site
- [CLAIM url] a statement without independent evidence
- [INFERRED] reasoning by this researcher, premises stated
"Verified" below always means read by me in a tree or measured by a command; what a project
says about itself is marked as quoted.

## 0. Method and clone snapshots

Clones made 2026-11-30 (UTC 17:02–17:05) with `git clone --depth 500 <url> <dir>` into new,
empty directories. No build, test or script of any clone was executed; no file was written
inside a clone; no interpreter or build tool was run from inside one. History commands were
used only on these three clones. The shared Asterinas clone
(`/var/tmp/os-research/repos/asterinas`, read-only) was touched only with `rg`, `ls`, `cat`
and `wc`; it has no history commands and was not modified.

| Clone | Path | Recorded commit | Branch | Commits | Oldest commit | Newest commit | Final state |
|---|---|---|---|---|---|---|---|
| A1 | `/var/tmp/os-research/repos/c2-vostd` | `8a20d9a491a107887baf664ec83fd5cc8afd5c81` | main | 3,555 | 2022-05-17 | 2026-11-30T20:35:08+08:00 | full history (see below) |
| A2 | `/var/tmp/os-research/repos/c2-verus` | `211934e49312213c32e856eb462ec66e91fc0e44` | main | 1,080 reachable from HEAD | 2025-05-15 | authored 2026-10-03, committed 2026-11-26T23:28:23Z | shallow |
| A2 upstream | second remote `upstream` → `https://github.com/verus-lang/verus` in the same clone | `cf60594e3d3666bd4c681ad98f7b6b96f24fb70e` (`upstream/main`) | main | 1,085 reachable | 2025-05-15 | 2026-11-30T16:23:35Z | shallow |
| A3 | `/var/tmp/os-research/repos/c2-tpm-core` | `e5131462744e2bb0c6118786bd9ae53ff0a48dfb` | main | 13 (complete) | 2026-10-12T23:54:01+08:00 | 2026-11-26T22:11:40+08:00 | full |
| A3 side branch | same clone, `origin/tpm-core-verus` fetched | `9afedf71ab002f4105d2bb1befb49e5f441eeef9` | tpm-core-verus | 1 beyond main | 2026-10-13T16:34:11+08:00 | same | fetched at depth 500 |

Commands: `git -C <repo> rev-parse HEAD`, `git -C <repo> rev-list --count HEAD`,
`git -C <repo> log -1 --format='%H %ad %an | %s' --date=iso-strict`,
`git -C <repo> log --format='%ad %H' --date=iso-strict | tail -1`,
`git -C <repo> rev-parse --is-shallow-repository`.

Changes to clone state after the initial clone, all ordinary fetches into my own clones:
- A1: `git fetch --unshallow origin` (one batched fetch, 21 MB `.git`) to obtain the true first
  commit and the total, since 500 commits reached back only to 2026-05-03.
- A2: `git fetch --depth 500 upstream main`; later `--depth 15` fetches of `origin any-support`
  and `origin kverus-sledgehammer` and `--depth 30` of `origin update-test` to read their
  heads; finally `git fetch --depth 500 upstream main` and `git fetch --depth 500 origin main`
  again to restore a common boundary (see the warning below).
- A3: `git fetch --depth 500 origin tpm-core-verus`; its files were read with
  `git show 9afedf71:<path>`, never checked out.
- No `c2-up-*` directory was created: only A2 is a fork, and its upstream was added as a
  second remote as instructed.

**Warning for other researchers using shallow clones.** Every later depth-limited fetch into a
shallow clone rewrites `.git/shallow`. After the `--depth 15` fetches,
`git rev-list --left-right --count upstream/main...HEAD` on `c2-verus` reported
`8 31` instead of `8 3`, and the commits reachable from HEAD fell from 1,080 to 55, because
the two tips then had different cut-offs. Re-deepening both tips to 500 restored `8 3`.
Divergence figures from shallow clones are only meaningful when both sides share a boundary
older than the merge-base; check that before reporting.

GitHub REST API: exactly 4 calls, all on 2026-11-30 —
`GET /repos/asterinas/vostd`, `GET /repos/asterinas/verus`, `GET /repos/asterinas/tpm-core`,
`GET /repos/verus-lang/verus/releases/latest`. Everything else came from repository HTML
pages, `https://asterinas.github.io/vostd/stats/*.json`, and the crates.io API.

Size method (no tokei/cloc on the host, and the projects' own counters may not be run):
- Total lines: `git -C <repo> ls-files -z | grep -z '\.rs$' | xargs -0 -I{} cat <repo>/{} | wc -l`
  (tracked `.rs` files only, `wc -l` semantics: newline count). For files on a side branch,
  `git show <commit>:<path>` was piped to `wc -l`.
- Spec/proof versus implementation split (A1 and the A3 verified branch, the only trees that
  hold both): a regex-and-brace-tracking awk classifier written for this study, run over the
  file list with paths passed as arguments. Rules: every non-blank, non-`//` line from a
  `fn`/`spec fn`/`proof fn` header up to the opening brace of its body is SPEC (it holds
  `requires`/`ensures`/`invariant`/`returns` clauses, including blocks inside clauses); bodies
  of `spec fn`/`proof fn` and `proof { .. }`/`proof! { .. }` blocks are SPEC/PROOF; the
  parenthesised body of `#[verus_spec(...)]` is SPEC; `assert`/`assume`/`admit`/
  `#[verifier::..]` inside executable functions are SPEC; everything inside a plain `fn` body
  is EXEC; struct/enum/trait/impl/const/use/mod/attribute lines are STRUCTURAL. It is a
  heuristic (string and comment stripping is simple, unusual layouts are miscounted), so the
  numbers are indicative, not the project's own count. The project's own counter
  (`cargo dv count`, `dv/src/count.rs`) delegates to Verus's `source/tools/line_count`, which
  I could not run; where the project publishes its own count, both are given.
- Occurrence counts (`assume(`, `external_body`, `spec fn`, …) are `rg -c` sums over the stated
  directory: `rg -c '<pattern>' <dir> | awk -F: '{s+=$2} END{print s}'`. They count matching
  lines, including commented-out ones.

## 1. Verdict table

| # | Repository | Kind | Licence | Size (Rust) | Last commit | Maturity evidence | Verdict | Plan need |
|---|---|---|---|---|---|---|---|---|
| A1 | `asterinas/vostd` | Original project: Verus proof development for a copy of OSTD (not a GitHub fork; history inherited from Asterinas) | MPL-2.0; 6 trap files "MPL-2.0 OR MIT"; 6 `vstd_extra` files MIT; 3 manifests without a licence key | 126,006 lines / 401 files; OSTD: ≈37k spec+proof vs ≈23k executable (heuristic) | 2026-11-30 (the day of the study) | Verify workflow on 4 targets, green at the studied commit (run #4081); project-measured coverage 7,175 of 20,256 executable lines (35 %); 13 bugs listed (9 fixed); no release; not used by Asterinas main | **REFERENCE ONLY** | Verification of the kernel's core |
| A2 | `asterinas/verus` | GitHub fork of `verus-lang/verus` | MIT (as upstream); 52 of 60 manifests carry no licence key (upstream's state) | 759,462 lines / 1,097 files, of which fork-only 208 insertions in 3 files | 2026-11-26 on `main` (authored dates 2026-09-10 … 2026-10-03) | 8 behind / 3 ahead of upstream; delta = one open upstream PR (#2921) + two sync workflows; no release; no README statement | **TAKE THE UPSTREAM INSTEAD** (`verus-lang/verus`, release `0.2026.11.29.f823b28`) | Verification of the kernel's core |
| A3 | `asterinas/tpm-core` | Original project (not a fork); published on crates.io 0.1.4 | MPL-2.0; verified branch's workspace manifest says MIT | 4,136 lines / 31 files on `main`; verified side branch +8,741 lines (≈2.8k spec+proof, ≈2.4k executable) | 2026-11-26 | 2 unit tests + 4 compile-fail doctests; no CI; no simulator or hardware run shown; one bounds bug found by reading after release; verification only on a stale unpublished copy | **SKIP** (narrow reference value for the verification plan) | Secure and measured boot — which it does not address |

No repository among the three is recommended for direct inclusion. For the two plan needs:
- *Verification of the kernel's core*: take **upstream Verus**, and treat vostd as the reference for how to structure, measure and police an in-file proof effort over a kernel's unsafe base.
- *Secure and measured boot*: nothing here supplies it. `tpm-core` is a transport and session layer with no PCR-extend flow, event log, Quote or device discovery, and without a demonstrated run against anything; the Rust measured-boot gap recorded in the earlier Asterinas study remains open.

## 2. Per-repository findings

### 2.1 A1 — asterinas/vostd

**What it is.** Not a fork and not a tool: an original project — the Verus proof
development for OSTD. It carries a *copy* of OSTD's source tree (`ostd/src`,
`ostd/libs`) into which Verus specifications and proofs are written in the same
files, a separate pure-specification tree (`ostd/specs`), two verified helper
libraries (`verified_libs/`), and its own build wrapper (`dv/`, "Rust Deductive
Verifier", a thin project-specific wrapper around `cargo-verus`).
- README title: "Formal Verification of Asterinas OSTD with Verus" [DOC https://github.com/asterinas/vostd/blob/main/README.md] [CODE c2-vostd/README.md].
- "The `vostd` project provides a formally-verified version of OSTD ... The goal of `vostd` is to bolster this soundness through formal verification with Verus. This work is ongoing. Our current focus is OSTD's *memory management* and *synchronization* subsystems" [DOC README lines 12–14] — the project's own words.
- Transition notice in the README [DOC line 8]: "`ostd/src/sync`, `ostd/libs/id-alloc`, `ostd/src/io/io_port` and `ostd/src/boot/memory_region.rs` track Asterinas v0.19.0, while every other OSTD component is still based on v0.16.0." So most of the tree lags the Asterinas main line by three minor versions.

**Identity.**
- GitHub API (call 1 of 4): `"fork": false`, `created_at 2025-01-21T10:40:59Z`, description "Ongoing formal verification for Asterinas OSTD", homepage `https://asterinas.github.io/vostd/`, 63 stars, 19 forks, 56 open issues, licence MPL-2.0.
- The git history is *inherited from Asterinas*: first commit `17e53f9bba84afb81916ae16303b4028fe227af0` 2022-05-17 "Initial commit" by "Tate, Hongliang Tian" [CODE; `git -C c2-vostd log --reverse --format='%H %ad %an | %s' --date=iso-strict | head -1`]. The repository began as a copy of the whole Asterinas tree with history: `kernel/Cargo.toml` was deleted only on 2026-07-17 ("chore: delete `kernel` and `osdk` (#652)", [CODE; `git log --diff-filter=D -- kernel/Cargo.toml`]); the first commit whose message mentions Verus is `dc9731f6` 2025-08-12 "Arguments for verus_spec(with)" [CODE; `git log --reverse -i --grep='verus' --grep='vostd'`]; `ostd/specs` first appears with "Merge Phase II/verified into main (#295)" 2026-02-02.
- Not on crates.io (`https://crates.io/api/v1/crates/vostd` returns `"errors"`; same for `vstd_extra`). The *unverified* `ostd` is published there by Asterinas (41 versions, latest 0.19.0).
- Not consumed by Asterinas main: `rg -n -i --no-ignore --hidden -g '!.git' 'vostd' <asterinas>` → 0 files; `'verus'` in `*.rs`/`*.toml`/`*.yml` → 0 files; `'\bspec fn\b'`, `'\bproof fn\b'`, `'verus_spec'` under `<asterinas>/ostd` → 0 occurrences (control query `'tdx'` → 38 files, so the search is live). The shared clone is at VERSION 0.19.0.
- Not built by Asterinas' CI: no `.github` reference exists (search above covers all files).

**Licence.** MPL-2.0 throughout the project's own code [CODE c2-vostd/LICENSE-MPL, COPYRIGHT ("The Asterinas project is licensed under the Mozilla Public License Version 2.0")]. Workspace `license = "MPL-2.0"` [CODE Cargo.toml:62]; 12 member manifests use `license.workspace = true`; `ostd/libs/ostd-pod/derive` repeats `"MPL-2.0"` explicitly. Differences:
- Three manifests carry **no licence key**: `dv/Cargo.toml` (build tool), `verified_libs/bitflags/Cargo.toml`, `verified_libs/vstd_extra/Cargo.toml` [CODE].
- Per-file SPDX headers: 277 files carry one — 265 headed `MPL-2.0`, 6 headed `MPL-2.0 OR MIT`, 6 headed `MIT` (`rg -l 'SPDX-License-Identifier' c2-vostd | wc -l`; first identifier per file). The twelve exceptions: six trap files under `ostd/src/arch/{x86,riscv}/trap/` headed `MPL-2.0 OR MIT` (derived from `rcore-os/trapframe-rs`, "Copyright (c) 2020 - 2024 Runji Wang"; the files state the original is MIT and "We make the following new changes ... released under ... MPL-2.0") and six files under `verified_libs/vstd_extra/src/{state_machine,temporal_logic}/` headed "Copyright 2022 VMware, Inc. SPDX-License-Identifier: MIT" (from the Anvil project).
- `verified_libs/bitflags` is "A verified subset of `bitflags` 2.13.0" [CODE `verified_libs/bitflags/src/lib.rs:3`] and has neither a manifest licence nor an SPDX header — a licence gap to raise before reusing it (upstream bitflags is MIT OR Apache-2.0).

**Size** (all commands at HEAD `8a20d9a`).
- Rust total: **126,006 lines in 401 files** (`git ls-files | grep -c '\.rs$'`; line command in §0). By area: `ostd/src` 66,032 (205 files) · `ostd/specs` 25,938 (64) · `ostd/libs` 5,688 (31) · `verified_libs` 21,917 (75; `vstd_extra` 20,878 + `bitflags` 1,039) · `dv` 6,360 (23) · `tools` 71 (3).
- Crates: 13 Cargo workspace members [CODE Cargo.toml:12–28] plus `dv` (excluded from the workspace) and two non-member manifests (`ostd/libs/ostd-macros`, `ostd/libs/ostd-pod/derive`); 17 `Cargo.toml` files in total.
- Specification/proof versus implementation (heuristic classifier, §0), non-blank non-comment lines:

| Area | total lines | blank/comment | spec + proof | executable | structural |
|---|---|---|---|---|---|
| `ostd/src` | 66,032 | 18,224 | 19,009 | 20,091 | 8,708 |
| `ostd/specs` | 25,938 | 4,943 | 17,258 | 795 | 2,942 |
| `ostd/libs` | 5,688 | 1,438 | 757 | 2,464 | 1,029 |
| `verified_libs/vstd_extra` | 20,878 | 4,241 | 12,770 | 1,131 | 2,736 |
| `verified_libs/bitflags` | 1,039 | 198 | 344 | 234 | 263 |
| `dv` | 6,360 | 893 | 139 | 4,324 | 1,004 |

  For OSTD proper (`ostd/`): about **37,000 specification/proof lines against about 23,400 executable lines**. The project's own tool reports, for the same commit, `spec_all` 20,666 and `proof_all` 19,548 lines (published snapshot below) — the same order of magnitude as the heuristic.
- Baseline for comparison: unverified OSTD in Asterinas main (0.19.0) is 55,151 lines in 302 files (`rg --files --no-ignore -0 -g '*.rs' <asterinas>/ostd | xargs -0 cat | wc -l`). vostd's `mm` is 29,743 lines against 13,980 unverified; `sync` 7,170 against 2,885. Main has `irq`, `log`, `power`, `vm` modules that vostd does not have.
- Documentation: 1,500 lines of written Verus coding guidelines under `docs/coding-guidelines/` (proof-engineering 421, maintainability 835, proof-patterns 83, workflow 88, index 69).

**Activity** (full history after `git fetch --unshallow`; all `git log` on `c2-vostd`).
- 3,555 commits total, of which about 2,600 predate the verification work (inherited Asterinas history). Commits since 2025-08-01: 938 (`git log --since=2025-08-01 --format=%H | wc -l`); **commits in the last 12 months: 702** (`git rev-list --count --since=2025-11-30 HEAD`). Per month May–Nov 2026: 46, 99, 75, 41, 78, 64, 97.
- First commit 2022-05-17 (inherited) / first Verus commit 2025-08-12; last commit 2026-11-30T20:35:08+08:00 (the day of this study).
- Authors: 22 e-mail identities since 2025-08-01, 16 in the last 12 months; dominated by three people (Xinyi Wan 326, SNoAnd 200, Yuwei LIU 154 commits since 2025-08-01).
- Releases: none. `git tag` is empty, no GitHub release is referenced, nothing on crates.io. `VERSION` file says 0.16.0 while the workspace package version is 0.19.0.

**Divergence from upstream.** Not a fork in GitHub's sense, but it is a divergent copy of Asterinas' `ostd/` directory. The README states most components are at v0.16.0 with four at v0.19.0 [DOC line 8]. Fixes found by verification are pushed to Asterinas as separate PRs (e.g. asterinas#3007, #3166, #3587, #3610, #3683 in the published bug list), which is the only path by which vostd affects the shipped kernel.

**What it contains and what it changes.**
- Proof and implementation are in the same file (e.g. `ostd/src/mm/page_table/cursor/locking.rs` holds `#[verus_spec(ret => ... requires ... ensures ...)]` attributes directly above the executable functions) [CODE]. The style used — `#[verus_spec(...)]`, `verus! { }`, `spec fn`/`proof fn` — keeps files acceptable to both rustc and Verus; the `cargo dv` wrapper delegates to `cargo-verus verify/focus/build` [CODE c2-vostd/dv/README.md]. Verified helper libraries: `vstd_extra` (models for external crates under `src/external/`: zerocopy, xmas-elf, uefi-raw, tdx-guest, acpi, fmt, cmp, iter, str; plus ghost trees, TLA-style state machines, temporal logic) and `bitflags`.
- Trust surface, counted with rg over `c2-vostd/ostd` and `verified_libs` (live lines, i.e. not comments): `external_body` 102 in `ostd/src`, 11 in `ostd/specs`, 46 in `verified_libs`; `assume(` 29 occurrences, of which 9 in `io/io_port/allocator.rs` inside four test-style functions (`illegal_region`, `conflict_region`, `overlapping_region`, `last_region`) whose `#[ktest]` attributes are commented out, each of the form `proof! { assume(x is Ok); }`, and the rest in `sync/wait.rs`, `sync/rwmutex.rs`, `sync/rwarc.rs`, `mm/page_table/cursor/locking.rs`, `mm/frame/segment.rs`, `mm/frame/mod.rs`, `arch/x86/kernel/tsc.rs`, `mm/vm_space.rs`, `mm/page_table/node/entry.rs`, `mm/dma/dma_stream.rs`, `mm/frame/test.rs`, and 2 in `libs/linux-bzimage/builder/src/mapping.rs`); `admit()` 4 occurrences, all live code (not comments) in `ostd/src/sync/wait.rs` at lines 136, 381, 383 and 389, annotated `// FIXME: https://github.com/verus-lang/verus/issues/2295`; they sit inside the public functions `wait_until` (from line 124) and `wait_until_or_cancelled` (from line 368), so what those two functions ensure is admitted, not proved. The in-code `assume`s carry justification comments, e.g. `mm/frame/segment.rs:955–957` "This is a verification limitation that the `#[verifier::type_invariant]` can not be broken. It is still sound because `Segment` is always exposed with `inv`", and `arch/x86/kernel/tsc.rs:118–121` assumes two intermediate products fit in u32 "as on practical CPUs". So the proofs are **not assumption-free**; the assumptions are few, localised and commented, but they are part of the trusted base.
- `AGENTS.md` hard constraints [CODE]: "Never add `#[verifier::external_body]`, `admit()`, or `assume()` unless instructed"; "Avoid changing executable Rust code unless required to support verification (e.g., use `PPtr` instead of raw pointers)".
- Experimental: `tools/patches/verus-irc11.patch` (2,117 lines, 8 files, all under Verus `source/vstd/`: `atomic.rs`, `atomic_ghost.rs`, `atomic_weak.rs`, `invariant.rs`, `thread_view.rs`, `vstd.rs`, `Cargo.toml`, one test) applied to a pinned fork commit `3c1b4849798b9400ba5f0291d7cfa26f4a5571c7` for an "IRC11" weak-memory toolchain (`.github/workflows/ci-irc11.yml`). Commit 2026-11-25 "Sync the IRC11 vstd patch with upstream verus irc11 (#952)".

**Maturity and evidence.**
- *A proof runs in CI.* `.github/workflows/ci.yml` ("Verify VOSTD") runs `cargo dv verify --package ostd --target <triple> -- --time-expanded` on push and pull request for `x86_64-unknown-none` (Ubuntu and macOS), `riscv64imac-unknown-none-elf`, `loongarch64-unknown-none-softfloat`, 240-minute timeout, and fails on a list of warning patterns [CODE]. A second workflow, `ci-upstream-verus.yml`, bootstraps *upstream* Verus plus PR 2921 and re-verifies all four targets on push to main. The README warns: "we do not guarantee our code will always verify with the upstream version" [DOC line 61]. The CI resolves the fork by `git ls-remote https://github.com/asterinas/verus HEAD` — the tip of the fork, not a pinned commit [CODE `.github/actions/setup-verus/action.yml`].
- I did not run the verification (rule 1). What the project's own run history shows: the "Verify VOSTD" workflow page lists 2,500+ runs in total; of the 25 most recent (all dated 2026-11-30) 22 succeeded, 1 failed (pull request #1018), 2 were cancelled (superseded runs). The run for the commit studied here, #4081 "update: utils (#1017)" on `main` (`8a20d9a`), completed successfully in 8 min 7 s [DOC https://github.com/asterinas/vostd/actions/workflows/ci.yml]. That is GitHub's record of the project's run, not a check performed in this study.
- *Coverage, as the project measures it.* The `stats` job runs Verus's `line_count` against a "mainline" baseline and publishes a dashboard; `https://asterinas.github.io/vostd/stats/snapshot.json` (fetched 2026-11-30; `sha` `8a20d9a…`, identical to the clone HEAD, `mainline_sha` `8096be654be7ab8b9bd4a8e69a2528fceb8ca4af`) reports in its `totals` object: executable-line budget 20,256; **verified 7,175**; trusted (`external_body`) 659; **unverified 10,126**; unplanned 2,296; `spec_all` 20,666; `proof_all` 19,548; `verified_apis` 379 of `total_apis` 816. Per group (verified / budget): `mm` 3,224 / 5,672; `sync` 1,033 / 1,187; `arch` 1,214 / 6,376 (plus 2,100 unplanned); `libs` 797 / 2,796; `task` 68 / 666; `bus` 39 / 743; `io` 213 / 367 (113 trusted); `util` 161 / 937; `cpu` 180 / 614; `boot` 199 / 391. So roughly **35 % of the executable lines of the baseline are verified, 50 % unverified, 3 % trusted, 11 % outside the plan**. History (`stats/history.json`): 2025-08-31 → 355 verified of 16,466; 2026-11-30 → 7,175 of 20,256. These are the project's own numbers from its own tool, taken from its publication; I only summed them.
- *Bugs found.* `https://asterinas.github.io/vostd/stats/verification-bugs.json` lists 13 entries, 9 "fixed" and 4 "confirmed": undefined behaviour in `<Weak as NonNullPtr>::into_raw` (asterinas#2801); deadlocks in `RwLock::try_upgrade` and `RwMutex::try_upgrade` (asterinas#3007); missing panic condition in `Cursor::jump` (#3166); arithmetic overflows in `Segment::slice` (#3587), `is_valid_range` (vostd#603, #3610), `Cursor::find_next_impl` (#3159, #3610), `CursorMut::unmap`, `VmIo::write`; a wrong safety condition of `drop_meta_in_place` (#3683); `IoPort::acquire_overlapping` permitting access beyond the I/O address-space limit; a counter wraparound in `WaitQueue` (#3283); a reachable debug assert in `KernelPtConfig::item_raw_info` (#3597). These are the project's statements with links to the main repository; I did not open each upstream PR.
- *Other evidence.* An advisory `ensures-coverage` workflow (third-party tool `alpha-beta-eta/ensures-coverage`, Racket) runs on push and PR and "never blocks a PR". A `verus-update-test.yml` workflow, triggered from the Verus fork, re-verifies all four targets on a fork branch before the fork promotes it. Papers listed in the README [CLAIM, not read]: CortenMM (SOSP 2025, best paper), KVerus (ASE 2026), StarVerus (KDD 2026), "Beyond Benchmarks" (ASE 2026). `rcu_paper.pdf` (487 kB) is in the tree.
- Recent history shows the specs themselves still moving: 2026-11-28 "Drop unsound newest-write ensures from PAtomicWeakPtr RMWs (#1001)" [CODE `git log -i --grep='release'` matched it].
- **Design only / not established:** completeness of OSTD (half unverified by the project's own count); soundness of the model against hardware behaviour (MMU semantics, atomics — the IRC11 experiment and the `assume`s show this is open); any connection between the verified copy and the code Asterinas ships (none: separate repositories, v0.16.0 base for most modules, zero shared CI).

**Verdict for A1: REFERENCE ONLY** — it serves the *verification-of-the-kernel-core* plan, as the closest existing precedent for "proofs in the shipped file of a Rust kernel's unsafe base", not as a dependency. Reasons: (1) it is a copy of a different kernel's unsafe base under MPL-2.0, tied to the Asterinas tree and to a Verus fork tip; (2) it does not verify Asterinas as shipped — [INFERRED] a project that had proved its kernel's base would build the kernel from the proved tree, and Asterinas does not; (3) it is complete only for parts of `mm` and `sync`. What is worth taking: its engineering conventions (`docs/coding-guidelines`, the `tie-panic-permission`, `centralize-trusted-boundaries` and `restrict-generic-trusted-models` rules), its statistics pipeline as a way to track verified/unverified/trusted lines and `assume`/`admit` counts over time, the `ci-upstream-verus` pattern (verify against the upstream tool too, so a fork cannot hide breakage), and its bug list as evidence that this kind of proof finds real defects.

### 2.2 A2 — asterinas/verus

**What it is.** A true GitHub fork of `verus-lang/verus` whose `main` is upstream Verus plus (a) one eleven-line fix that is also an open upstream pull request, and (b) two workflow files that automate following upstream. The README is the unmodified upstream README — it states no purpose; the purpose lives in the repository description ("Verified Rust for Asterinas code") and in the workflows.

**Identity.**
- GitHub API (call 2 of 4): `"fork": true`, parent `verus-lang/verus` ("Verified Rust for low-level systems code", created 2021-10-19), fork `created_at 2025-03-30T11:11:23Z`, `pushed_at 2026-11-30T07:29:14Z`, 2 stars, licence MIT. Repository page: "forked from verus-lang/verus", 5,009 commits, no releases [DOC https://github.com/asterinas/verus].
- Branches (22, `git ls-remote --heads`): sixteen named after Rust toolchain versions — `1.82.0`, `1.85.1`, `1.86.0`, `1.88.0`, `1.91.0`, `1.92.0`, `1.93.0`, `1.93.1`, `1.94.0`, `1.95.0`, `1.96.0`, `1.97.1`, `1.98.0`, `1.98.1`, `1.99.1`, `1.100.0` — plus `main`, `update-test`, `any-support`, `kverus-sledgehammer`, `sosp25-artifact`, `archive-20251225`.
- Not published under its own identity: crates.io `verus` is a `0.0.0` placeholder with one version, and `vstd` `0.0.0-2026-11-29-0413` is upstream's dated snapshot (crates.io API).
- Not referenced by Asterinas main (`rg 'asterinas/verus' <asterinas>` → 0 files). It is referenced by **vostd**, which is its only consumer found: `dv/src/verus.rs:1110` `VERUS_REPO_HTTPS: &str = "https://github.com/asterinas/verus.git"` and `.github/actions/setup-verus/action.yml` resolving `git ls-remote https://github.com/asterinas/verus HEAD` [CODE c2-vostd].

**Licence.** MIT, as upstream: `LICENSE` = "MIT License / Copyright (c) 2021 The Verus Contributors" [CODE c2-verus/LICENSE]. Per-file SPDX headers: 14 files carry one, all `MIT` (26 occurrences; the rest of the tree has none). Manifests (60 `Cargo.toml`): 5 declare `license = "MIT"` (`source/builtin`, `source/builtin_macros`, `source/state_machines_macros`, `source/vstd`, `tools/verita`), 3 declare `"MIT OR Apache-2.0"` (vendored `dependencies/syn`, `dependencies/syn/json`, `dependencies/prettyplease`), and **52 carry no licence key** — the upstream repository's state, not the fork's. The fork's three added files carry no licence header.

**Size.** 759,462 lines of Rust in 1,097 files at HEAD `211934e` (command in §0), of which `source/` 499,374 (`vstd` 63,703, `rust_verify` 39,683, `rust_verify_test` 139,972) and `examples/` 32,776. **Fork-only content: 208 insertions, 2 deletions, 3 files.** Verus itself is written in verified Rust: `vstd` contains 1,736 `spec fn` and 1,550 `proof fn` declarations (`rg -c '\bspec fn\b' c2-verus/source/vstd`); a full spec/proof/executable line split was not made for this repository.

**Activity.** Fork created 2025-03-30. Fork-specific commits on `main`: **3** — `2f104307` 2026-09-10 (fix), `32ecfd38` 2026-11-26T23:09:23Z (merge of PR 2921, "Verus CI Bot"), `211934e4` authored 2026-10-03, committed 2026-11-26T23:28:23Z (workflows); two author identities, one of them a bot. Everything else on `main` is inherited upstream history: 983 commits since 2025-11-30 by 79 authors (`git rev-list --count --since=2025-11-30 HEAD`; `git log --since=2025-11-30 --format=%ae | sort -u | wc -l`), none of it the fork's own work. Last commit on `main`: authored 2026-10-03, committed 2026-11-26; the fork was pushed to on 2026-11-30 (other branches). Releases: none of its own.

**Divergence from upstream** (`git fetch --depth 500 upstream main` into `c2-verus`, remote `upstream` → `https://github.com/verus-lang/verus`; upstream tip `cf60594e3d3666bd4c681ad98f7b6b96f24fb70e`, 2026-11-30T16:23:35Z).
- `git rev-list --left-right --count upstream/main...HEAD` → **8 behind, 3 ahead**.
- Merge-base `0bb39a3c18fb6abe3bbb2d828eb3389fbb73b9e0`, 2026-11-26T17:46:30Z, "verita patch (#3625)", Chris Hawblitzel — four days before this study.
- Has the fork merged upstream? Yes, continuously: its `main` *is* upstream at the merge-base plus three commits, and the sync workflow hard-resets `update-test` to `upstream/main` daily.
- The eight upstream commits not yet in the fork (2026-11-27…30): "Check implicit drops using rustc's MIR (#3228)", "Make call_ensures (etc.) all prophetic (#3510)", "Check auto-derived Debug impls (#3436)", "verita patch (#3632)", "Update crate version numbers (#3634)", "Add toolchain manifest for Release 0.2026.11.29.f823b28 (#3636)", "Support `Pin::new_unchecked` (#3617)", "Evaluate the view of a string literal in the by(compute) interpreter (#3404)". Two of these (#3228, #3510) are new checker behaviour that could break existing proofs.
- Sync state: the fork's `update-test` head `992d9031` (2026-11-29T23:09:11Z) already is upstream `f823b28a` plus the PR 2921 merge, so the daily job ran, but `main` has not been promoted since 2026-11-26. [INFERRED, premises: promotion happens only on `verus-update-test-success` dispatched by vostd; a candidate newer than `main` exists; it was not promoted] the vostd re-verification did not pass on the candidates, or promotion is still pending — I did not check the Actions logs.

**What the fork changes.** `git diff --stat 0bb39a3c..HEAD`:
```
 .github/workflows/promote-update-test.yml  |  48 +++++++++
 .github/workflows/upstream-sync.yml        | 151 +++++++++++++++++++++++++++++
 source/rust_verify/src/rust_to_vir_impl.rs |  11 ++-
 3 files changed, 208 insertions(+), 2 deletions(-)
```
1. *One verifier fix* [CODE `source/rust_verify/src/rust_to_vir_impl.rs`, hunk at `collect_external_trait_impls`]: before filtering an external trait implementation's associated type, it normalises it with `tcx.try_normalize_erasing_regions(TypingEnv::post_analysis(tcx, assoc_item.def_id), tcx.type_of(assoc_item.def_id).instantiate_identity())` and calls `mid_arg_filter_for_external_impls(ctxt, typ.walk(), external_info)` instead of `mid_ty_filter_for_external_impls(ctxt, &tcx.type_of(assoc_item.def_id).skip_binder(), external_info)`; comment: "Normalize projections so filtering sees the resolved types." It is byte-for-byte the content of **upstream PR 2921 "fix: normalize projections before filtering external trait impls"** — Open, author Marsman1996 (the same person as the fork's committer), opened 2026-09-10, one commit `2f10430`, closed and reopened 2026-11-12, review requested from Chris-Hawblitzel, would close issue #2920 [DOC https://github.com/verus-lang/verus/pull/2921].
2. *`.github/workflows/upstream-sync.yml`* ("Sync Upstream Verus & Dispatch", daily cron 23:00 UTC or manual) [CODE]: reads `channel` from `rust-toolchain.toml` in `upstream/main` and in the fork; if they differ it fails the run and creates or updates an issue titled "Detected upstream Verus rust-toolchain version change" with "Automation is halted ... Please manually update local code before re-running this workflow"; otherwise checks out `update-test`, `git reset --hard upstream/main`, merges `pull/2921/head`, force-pushes `update-test`, and dispatches `verus-update-test` to `asterinas/vostd`.
3. *`.github/workflows/promote-update-test.yml`* [CODE]: on `verus-update-test-success` (vostd's `verus-update-test.yml` dispatches it after verifying all four targets on `update-test`), force-pushes the branch to `origin/<rust-channel>` (this is where the `1.82.0`…`1.100.0` branches come from), cherry-picks "Add Verus update test workflow" from `main`, and force-pushes `main`.
- A commented-out step, "Cherry-pick 'Fix for asterinas' commit", remains in `upstream-sync.yml`; that commit (`1bc64fe1`, 2025-03-30) now lives only on the old `kverus-sledgehammer` branch.

**Rust toolchain tracked.** The same as upstream: `channel = "1.100.0"` in both the fork's HEAD and `upstream/main` (`cat c2-verus/rust-toolchain.toml`; `git show upstream/main:rust-toolchain.toml`). The toolchain bumps in the fork's history are all upstream commits: 1.98.0 (#2835, 2026-09-04), 1.98.1 (#2909, 2026-09-08), 1.99 (#3125, 2026-10-17), 1.100 (#3470, 2026-11-18). The fork's rule is to follow upstream's toolchain, never to lead it; its own gate is the vostd re-verification before promotion.

**Other branches.** `any-support` (head `07ed52e7`, 2026-11-23, Sean Anderson, five commits on top of fork `main`: "Support `core::any::Any`: `dyn Any`, `is`, and the downcasts", "Give `dyn T` the trait impls of `T`'s supertraits, transitively"; toolchain 1.100.0) — a Verus feature under development inside the fork. `kverus-sledgehammer` (head `3edac637`, 2026-01-05; merges upstream PR 2048; toolchain 1.91.0) — tied to the KVerus proof-synthesis work. `sosp25-artifact` and `archive-20251225` were not fetched.

**State of the upstream itself.** Active: last commit on the day of this study (`cf60594`, 2026-11-30T16:23:35Z). Latest release **`release/0.2026.11.29.f823b28`**, not a pre-release, created 2026-11-29T04:37:27Z, published 2026-11-30T06:34:14Z, with binary assets such as `verus-0.2026.11.29.f823b28-arm64-linux.zip` (GitHub API call 4 of 4). Upstream does **not** contain the fork's change: `git log upstream/main -i --grep='#2921' --grep='#2920' --grep='normalize projections' --grep='external trait impl'` finds none of them in the 1,085 commits reachable (since 2025-05-15); the only hit is a different upstream change to the same code, `1e2fb371` 2026-02-23 "Allow Box, Rc, Arc, Ghost, etc. when filtering external trait impls" (Chris Hawblitzel). Control: `--grep='#3625'` does find the merge-base commit, so the search itself works. PR 2921 is open.

**Maturity and evidence.** The verifier is upstream's maturity; the fork adds no verification evidence of its own beyond the cross-repository gate (fork `update-test` → vostd verifies four targets → promotion). The fork has no release, no tag of its own, no README statement, and two stars; its fix has been awaiting upstream review since 2026-09-10. Nothing here says the fork is unsafe to use — it is upstream plus one hunk whose upstream review is still pending — but it is also not something to build on.

**Verdict for A2: TAKE THE UPSTREAM INSTEAD** — `verus-lang/verus` at a release tag (today `0.2026.11.29.f823b28`), for the *verification-of-the-kernel-core* plan. Reasons: the fork's whole delta is one open upstream PR and CI plumbing for a different project (vostd); depending on it would tie Soliton to a fork tip that vostd's CI resolves unpinned (`ls-remote HEAD`). If the external-trait-impl fix is needed, track upstream PR 2921. Worth taking as a pattern: gating every toolchain upgrade of the verifier on a complete re-verification of the dependent code base, and halting automation with a filed issue when the toolchain changes.

### 2.3 A3 — asterinas/tpm-core

**What it is.** A small, dependency-free, `no_std` crate with the *register and protocol* layers for talking to a TPM 2.0 device from a kernel: the FIFO (TIS) and CRB register interfaces, locality handling, command/response encoding, HMAC session authorisation, context-slot bookkeeping and device start-up. It is **not** a TPM 2.0 stack and contains **no measured boot**: nothing extends PCRs in an orchestrated way, nothing builds or exports an event log, nothing quotes, nothing touches NV storage, nothing finds the device. The published code is unverified; a Verus-verified variant exists only on a side branch, as a separate copy of the code.

README, in the project's words [DOC https://github.com/asterinas/tpm-core/blob/main/README.md] [CODE c2-tpm-core/README.md]: "`tpm-core` is the runtime-focused TPM 2.0 core crate extracted from the Asterinas TPM stack. This crate is the runtime-oriented extraction of the Verus verified version in the branch tpm-core-verus of https://github.com/asterinas/tpm-core. This package is designed for normal Rust users who need TPM transport/session primitives without requiring a Verus toolchain."

**Identity.**
- GitHub API (call 3 of 4): `"fork": false`, `created_at 2026-10-12T14:53:15Z`, description `null`, 1 star, 2 forks, 0 open issues, licence MPL-2.0, size 226 kB.
- Two branches (`git ls-remote --heads`): `main` (`e513146274`) and `tpm-core-verus` (`9afedf71ab`). No tags.
- **Published on crates.io**: `tpm-core`, owner `CaiYufan-NUS`, description "TPM 2.0 core transport/session library with verification-oriented design.", five versions — 0.1.0 (2026-10-12T14:27Z), 0.1.1 (2026-10-12T16:06Z), 0.1.2 (2026-10-13T08:31Z), 0.1.3 (2026-10-13T14:14Z), **0.1.4 (2026-10-16T03:24Z, latest)** — none yanked, about 55 kB each, 235 downloads in total (`https://crates.io/api/v1/crates/tpm-core` and `/versions`). docs.rs shows generated documentation for 0.1.4 [DOC https://docs.rs/tpm-core].
- The published 0.1.4 predates the only correctness fix merged after release (PR #18, 2026-11-26, see below): the repository's `main` is still labelled 0.1.4 but is not what was published.
- **Not used in Asterinas.** `rg -l -i --no-ignore --hidden -g '!.git' 'tpm' <asterinas>` → 2 files, both false positives (a gVisor test name, a compatibility document); nothing in its `Cargo.lock`; no TPM module in its workspace members. An organisation search shows `tpm-core` is the only TPM-related repository of `asterinas` [DOC https://github.com/orgs/asterinas/repositories?q=tpm]. The "Asterinas TPM stack" the README says the crate was extracted from is therefore not in the public Asterinas main line (VERSION 0.19.0). [INFERRED] it lives in a branch or unpublished tree; I could not find it.
- Not built by any CI: the repository has no `.github` directory at all (`git ls-files | grep -c '^\.github'` → 0).

**Licence.** MPL-2.0. `LICENSE` is the Mozilla Public License 2.0 text (373 lines) and has been since the first commit `f6fcbec`. The manifest field `license = "MPL-2.0"` [CODE Cargo.toml:5] was added by `35d6c4b` "update the license" on 2026-10-13T00:06 — the three commits before it carried no licence field. crates.io records MPL-2.0. One discrepancy inside the repository: the `tpm-core-verus` branch replaces the manifest with a workspace whose `[workspace.package]` says **`license = "MIT"`** and `rust-version = "1.75"`, inherited by its `tpm-core-verus` sub-crate (`license.workspace = true`, `publish = false`), while the `LICENSE` file on that branch is still MPL-2.0 [CODE `git show 9afedf71:Cargo.toml`, `:tpm-core-verus/Cargo.toml`]. Per-file SPDX headers on `main`: exactly one (`src/compat.rs:1`, `// SPDX-License-Identifier: MPL-2.0`); the other 30 source files carry no header. A macOS `.DS_Store` (8,196 bytes) is committed. The manifest's `rust-version = "1.87"` contradicts the README's "MSRV: `1.75`".

**Size.**
- `main` (HEAD `e513146`): **4,136 lines of Rust in 31 files, one crate, zero dependencies** (command in §0; `Cargo.lock` lists only `tpm-core`). Largest files: `buf.rs` 319, `boot.rs` 288, `session.rs` 271, `tis_core.rs` 247, `auth.rs` 236, `chip.rs` 237, `xfer.rs` 220. Specification/proof annotations on `main`: none (the words "ghost", "proof", "Verus" occur 11 times, all in comments inherited from the verified version).
- Branch `tpm-core-verus` (`9afedf71`): 61 `.rs` files, 12,766 lines — the runtime copy (4,036) plus the verified sub-crate `tpm-core-verus/src/` in 30 files. The sub-crate, by the §0 classifier: 8,741 lines = 2,665 blank/comment + **2,761 specification/proof** + **2,391 executable** + 924 structural. Constructs counted with grep over `git show 9afedf71:<path>`: `spec fn` 111, `proof fn` 20, `proof {`/`proof! {` 45, `requires` 130, `ensures` 211, `invariant` 50, `decreases` 11.

**Activity.** 13 commits on `main` (complete history): first `f6fcbec` 2026-10-12T23:54:01+08:00 "init", last `e513146` 2026-11-26T22:11:40+08:00 "Merge pull request #18"; all 13 within the last 12 months. Two contributors: Yufan Cai (12 commits under two e-mail identities, messages such as "init", "update", "update the repository", "format", "version") and Görkem Taha (1 commit, via PR #18). Last release: crates.io 0.1.4, 2026-10-16. The verified branch has **one** commit, `9afedf7` 2026-10-13T16:34:11+08:00 "branch for tpm-core-verus", made three minutes after its branch point `5341eb4`; `git rev-list --left-right --count main...9afedf71` → main is 8 ahead, the branch 1 ahead, and it has not moved in seven weeks.

**What it contains** (all [CODE c2-tpm-core/src/…]):
- *Transport.* `phy.rs`: trait `TisPhy` (read8/read32/write8/write32/read_fifo/write_fifo/reset_fifo/delay) that the platform implements. `mmio.rs`: `TisMmio<B: TisMmioBackend>` adapting a register backend with little-endian conversion and a spin-loop `delay`. `tis.rs`/`tis_core.rs`: FIFO interface state machine (`Tis`). `crb.rs`/`crb_core.rs`/`crb_phy.rs`: CRB interface (`Crb`, `CrbPhy`; comment: "models the CRB 2.0 control-area register semantics according to TCG PTP"). No device discovery: zero occurrences of ACPI, TPM2 table, device tree.
- *Command encoding* (`cmd.rs`): constants for ten command codes (Startup, Shutdown, SelfTest, ContextLoad, ContextSave, FlushContext, GetCapability, GetRandom, PCR_Read, PCR_Extend) and payload builders `pcr_read_payload`, `pcr_extend_payload` (the parameter area only — the caller supplies the handle and an authorisation area), `get_capability_payload`, `get_random_payload`, `shutdown_payload`, `flush_context_payload`.
- *Boot* (`boot.rs`): `bring_up` = `TPM2_Startup` → `TPM2_SelfTest` → four `TPM2_GetCapability` fixed-property queries checked against static buffer sizes. This is bringing the device up, not measuring the platform.
- *Authorisation* (`auth.rs`, `session.rs`, `secure.rs`, `handoff.rs`, `link.rs`): HMAC sessions, parameter encryption, an `Authenticated` marker for responses that passed MAC validation. `crypto.rs` defines no cryptography: traits `Sha256Ctx`, `HmacSha256Ctx`, `NonceSource`, `AesCfb` that the platform must implement, plus `kdfa32` (KDFa, one counter round).
- *Context bookkeeping* (`table.rs`, `module.rs`, `space_glue.rs`, `rewrite.rs`, `chip.rs`, `handle.rs`): a slot table for handles saved to and loaded from the device.
- *Absent*: `PCR_Extend` orchestration, event log, `Quote`/`Certify`/attestation, NV indices, key creation, policy sessions beyond a handle type, any simulator or device model. Vocabulary counts over `src/` and the README: `Quote` 0, `attest` 0, `NV_` 0, `event log` 0, `measured` 0, `simulator` 0, `swtpm` 0, `QEMU` 0.
- The README's "Kernel/Platform Contract" lists six conditions the integrator must uphold (single-owner access per TPM instance, locality discipline, little-endian MMIO with failures reported, FIFO bounds "Violating these bounds can panic", `delay()` must return, self-consistent header lengths).
- `unsafe` on `main`: 0 occurrences. Panics are possible by contract: `mmio.rs` documents "# Panics — Panics if `off + n > out.len()`" on both FIFO methods.

**The verified branch.** `tpm-core-verus/Cargo.toml` [CODE]: name `tpm-core-verus` 0.1.0, "Verus-enabled TPM core verification crate for Asterinas internal use.", `publish = false`, `[package.metadata.verus] verify = true`, dependency `vstd = "=0.0.0-2026-07-27-0206"` — **upstream** Verus's library snapshot from crates.io, not the Asterinas fork. No `rust-toolchain.toml` is committed, so the compiler the proofs were checked with is not recorded; no CI workflow exists on the branch either, so nothing re-checks the proofs. Its trusted boundary is explicit: 31 occurrences of the word `external_body`, of which 25 are `#[verifier::external_body]` attributes (the rest comments), and 3 `assume_specification` statements, all in `mmio.rs` (lines 8–10: `[u32::from_le]`, `[u32::to_le]`, `[core::hint::spin_loop]`); 0 `assume(`, 0 `admit()`. The trusted items are the crypto axioms (`axiom_sha256_len`, `axiom_hmac_len`, `axiom_draw_len`, `axiom_cfb_len`, `axiom_cfb_roundtrip`), the byte-order conversions, the MMIO/FIFO backend methods, `probe_family`, two ledger observers in `link.rs` (`observe_load` ensures `valid_phandle(_h)`), and one *proof* function (`lemma_handle_unchanged_by_write`). The code says so itself, `phy.rs:12–13` on the branch: "`#[verifier::external_body]`, so **every postcondition written below is an assumption, not a theorem**. They should be checked one by one against the interface specification".
- The verified crate is a **copy**, not the shipped file: `tpm-core-verus/src/*.rs` duplicates `src/*.rs` with specifications added, and `main` has received eight commits since, including a correctness fix the verified copy lacks.
- What the proofs are about is protocol plumbing — buffer lengths, header/length consistency, FIFO accounting, retry termination, the authorisation ledger — not cryptographic strength or conformance to the TPM specification; the device's behaviour is entirely behind the trusted interface. [INFERRED from the module list, the trusted-site listing and the runtime code's documentation comments; the proofs themselves were not read line by line.]

**Maturity and evidence.**
- *Tests*: exactly two unit tests on `main` (`#[test]` count 2): `chip.rs::tests::context_load_rc_handle_short_response_is_not_protocol` with an in-file `FakeChip` transport, and `buf.rs::tests::constructors_accept_minimum_header_sizes`. No `tests/` directory. PR #18's author reports "cargo test --all-features (2 unit tests and 4 compile-fail doctests passed)" [DOC https://github.com/asterinas/tpm-core/pull/18].
- *CI*: none. No workflow, no badge, no check configuration in either branch.
- *Simulator or hardware*: **neither is shown anywhere.** No simulator integration, no QEMU configuration, no device name, no boot log, no measurement. [INFERRED, premises: the README mentions neither, the code contains neither, the two public threads (#7, #18) mention neither] whether the crate has ever exchanged a byte with a real TPM or a simulator is not established by anything public.
- *Found and fixed by reading*: issue #7 "TpmBuf::<N> constructors panic for undersized N, with no `# Panics` doc" (Marsman1996, opened 2026-11-16) — "`new_command` to panic for N < 10 and `new_sized` for N < 2 ... reachable purely through the public API and fires in release builds too", demonstrated with PoC calls against tpm-core 0.1.4 at commit `08c14d10` [DOC https://github.com/asterinas/tpm-core/issues/7]. Fixed by PR #18 "fix: reject undersized TPM buffers at compile time" (Görkem Taha, merged 2026-11-26): +63 lines in `src/buf.rs`, `const { assert!(N >= TPM_HEADER_SIZE, …) }` and `compile_fail` doctests [CODE `git show 37ec620`]. A bounds defect in the buffer code was thus found by inspection, a month after the crate was published and 34 days after the verified branch was cut — the verification had not been applied to the shipped file and did not prevent it. Whether the verified copy's specifications rule the panic out for its own code was not checked.
- *Downloads*: 235 in total on crates.io since 2026-10-12. No consumer is known: the two forks on GitHub are the author's (`CaiYufan-NUS/tpm-core`) and the contributor's (`Gorkem-Taha/tpm-core`) [DOC https://github.com/asterinas/tpm-core/forks]; neither was inspected.
- **Design only / not established**: the verification of anything that is published (the proof-checked crate is unpublished, unpinned to a toolchain, and not re-checked by CI); conformance to the TPM 2.0 specification (no test vectors, no inter-operability run); behaviour on any device; cryptographic correctness (delegated).

**Verdict for A3: SKIP** as a component for the *secure and measured boot* plan. Reasons: (1) it does not do measured boot — no PCR extend flow, no event log, no Quote, no device discovery — so it cannot close Soliton's gap; (2) what it does contain is 4.1k lines with two unit tests, no CI, and no demonstrated run against hardware or a simulator; (3) its "verification-oriented" label refers to a stale, unpublished copy on a side branch whose proofs rest on 25 `#[verifier::external_body]` sites and 3 `assume_specification` statements and are not re-checked anywhere. A narrow **reference** value remains for the *verification* plan: the `tpm-core-verus` sub-crate is a compact worked example (about 2.8k lines of specification and proof over 2.4k lines of driver code) of verifying a device driver's protocol logic with Verus while putting the hardware behind a trait, and of stating the trusted boundary plainly. If Soliton wants a Rust TPM transport to start from, compare it against a simulator-tested implementation rather than adopting this one; none was evaluated here.

## 3. Cross-cutting observations for Soliton's verification and secure-boot plans

Everything in this section is [INFERRED] from the evidence in §2; the premises are named.

1. **Verus is demonstrably usable for a `no_std` kernel base on Soliton's target triple.**
   Premises: vostd's default verification target is `x86_64-unknown-none` (`dv/README.md`,
   `Makefile`), it verifies on that triple on every push, and its latest run succeeded
   (run #4081). It does so with Rust `1.100.0` (`c2-vostd/rust-toolchain.toml`), the same
   version upstream Verus pins, on a numbered release channel rather than a dated nightly
   (`channel = "1.100.0"`; Verus's `cargo-verus` sets `RUSTC_BOOTSTRAP`,
   `c2-verus/source/cargo-verus/src/subcommands.rs`), and with proofs written into the same
   files that rustc compiles
   (`#[verus_spec(...)]`, `spec fn`, `proof fn`). No floating-point type occurs in the
   verified code (`rg '\bf(32|64)\b'` over `ostd` and `verified_libs`: one hit, in a target
   specification JSON), so a kernel without floating point loses nothing by using it. The
   `assume` that depends on hardware values is an integer one (`arch/x86/kernel/tsc.rs`: two
   products assumed to fit in `u32`), the kind of arithmetic Soliton means to prove rather
   than assume.

2. **"The proof compiles the shipped file" has two halves, and Asterinas achieves only one.**
   In vostd the proof and the implementation are one file, and the same file is what
   `cargo dv build` compiles — but it is *vostd's* file; the OSTD that Asterinas ships
   (`asterinas/asterinas` 0.19.0, 55,151 lines, zero Verus annotations) is a different,
   unverified tree, with fixes carried over by hand as pull requests. In `tpm-core` the
   verified crate is literally a second copy that went stale within weeks. Premise for the
   consequence: if Soliton verifies a file, the kernel image must be built from that same
   verified tree in the same CI, or the proof says nothing about the image.

3. **The most advanced effort in this space is about a third of the way through its own base,
   and unevenly.** Premises: vostd's published totals at the studied commit — 20,256
   executable lines in its baseline, 7,175 verified, 659 trusted, 10,126 unverified, 2,296
   unplanned — after about 15.5 months (first Verus commit 2025-08-12), 938 commits and 22
   contributor identities. Per group (verified / budget, from the same snapshot): `sync`
   1,033 / 1,187 (87 %), `mm` 3,224 / 5,672 (57 %), `io` 213 / 367, `task` 68 / 666 (10 %;
   `task/scheduler` 32 / 283, `task/processor` 0 / 57), `bus` 39 / 743, `libs` 797 / 2,796
   (`id-alloc` 100 / 111, `align_ext` 24 / 24). By the project's own numbers 40,214 lines of
   specification and proof (`spec_all` + `proof_all`) stand behind 7,175 verified lines;
   `mm/page_table` needed 5,390 for 826 (≈6.5 : 1) and `mm/frame` 2,844 for 1,073 (≈2.6 : 1).
   The closest analogues to a capability table and allocator arithmetic — `id-alloc`,
   `mm/frame` — are at the cheaper end; scheduling (`task`) is where vostd has done least,
   so it offers little precedent there. A plan for "verification of the kernel's core"
   should carry effort ratios of that order per subsystem.

4. **The trusted base of a Verus proof must be counted and policed, not assumed absent.**
   Premises: vostd carries 102 live `external_body` in `ostd/src`, 46 in `verified_libs`, 29
   `assume(` and 4 `admit()`; its `AGENTS.md` forbids adding them without instruction; its
   coding guidelines have named rules for trusted boundaries (`centralize-trusted-boundaries`,
   `restrict-generic-trusted-models`, `name-assume-spec-receivers`). The verified `tpm-core`
   copy labels its trait methods "an assumption, not a theorem" and yet trusts a *proof*
   function and a ledger observer with `external_body`. For Soliton's three unsafe crates,
   the useful rule is that hardware access and external calls are the only things allowed to
   be trusted, each with a written contract, and that `admit()` count is zero on `main`.

5. **A Verus dependency is a toolchain commitment that needs a gate.**
   Premises: upstream Verus moved its Rust pin from 1.98.0 (2026-09-04) to 1.100 (2026-11-18)
   in four steps and publishes dated releases (`0.2026.11.29.f823b28`); two of the eight
   upstream commits the Asterinas fork had not yet absorbed change checker behaviour
   (#3228 implicit drops, #3510 prophetic `call_ensures`); the fork's `main` stopped being
   promoted on 2026-11-26 while candidates piled up on `update-test`. The fork's design is
   the reusable part: pin a release tag, re-verify the whole dependent tree on every
   candidate upgrade, and stop with a filed issue when the toolchain changes. vostd itself
   resolves the fork by `ls-remote HEAD` — a moving target that Soliton should not copy.

6. **Kani and Verus divide along the line vostd's coverage table draws.** [INFERRED, weak]
   vostd uses Verus for unbounded functional properties of pointer manipulation, ownership
   (ghost trees, ledgers) and concurrency; its statistics count trusted, verified and
   unverified *lines*, which is the unit in which a bounded model checker's coverage cannot
   be expressed. Soliton's stated split (Kani for the capability table, ring admission and
   allocator arithmetic; Verus "where it fits") is consistent with that; this study did not
   examine Kani and makes no claim about it.

7. **Measured boot: none of the three repositories helps, and the gap is wider than "a TPM
   crate".** Premises: `tpm-core` `main` contains ten command-code constants and payload
   builders but no PCR-extend sequence, no event log, no Quote, no key provisioning, no
   device discovery, no simulator, no CI; Asterinas main has no TPM code; vostd verifies
   memory and synchronisation only. A measured-boot chain needs, beyond transport: TPM2
   table / device-tree discovery and locality selection, Startup and SelfTest, a digest
   list per component, an event log in a format an attester can read (canonical event log
   or CEL), an attestation key with Quote, and a policy tying the firmware's measurements
   (the "firmware → bootloader → kernel → system image" chain) to PCRs. For verified boot
   alone — checking signatures before mapping the kernel and the system image — no TPM is
   required, and none of these repositories contains a signature checker either.

8. **Licence fit.** MPL-2.0 (vostd, tpm-core) is file-level copyleft: code may be taken into
   a `MIT OR Apache-2.0` project only as separate MPL-licensed files whose source remains
   available, with notices kept; the three vostd manifests without a licence key, the
   header-less verified `bitflags` subset, and the `tpm-core-verus` branch that says MIT
   over an MPL `LICENSE` file are defects to resolve before copying anything. Upstream
   Verus is MIT, which is no obstacle. This is a reading of the licence files, not legal
   advice.

9. **What vostd found is the best available estimate of what such proofs buy.** Its list of
   13 bugs (undefined behaviour in `Weak::into_raw`, two upgrade deadlocks, several
   arithmetic overflows reachable from public APIs, a wrong safety condition, an I/O
   port-range overrun, a counter wraparound, a reachable debug assert) are the class of
   defect that code with a small unsafe base can be expected to host, and four of the
   thirteen still carry the status "confirmed" rather than "fixed".

## 4. Not verified

General
- Nothing was built, verified, tested or executed from any clone (rule 1). Every statement
  of the form "it verifies", "the build passes" or "tests pass" is either the project's own
  claim or GitHub's record of the project's run.
- Licence statements are readings of `LICENSE` files, SPDX headers and `license` fields.
  They are not a legal review.
- Repository statistics from the GitHub API (stars, forks, open issues, `pushed_at`) are as
  of 2026-11-30, the time of the four calls.

A1 vostd
- The Actions page was read only for the "Verify VOSTD" workflow and only its 25 most recent
  runs; the `ci-upstream-verus`, `ensures-coverage`, `verus-update-test` and IRC11 workflows'
  results were not read. So "vostd verifies with *upstream* Verus" is established by the
  workflow's existence, not by a recorded success.
- The published coverage figures are the project's own tool's output; I summed them but did
  not reproduce them. What the "mainline" baseline (`8096be654be7ab8b9bd4a8e69a2528fceb8ca4af`)
  contains was not examined; `verified_mainline_apis: 0` in the same snapshot is unexplained.
- Of the 13 listed bugs, the linked Asterinas issues and pull requests were not opened
  individually; their descriptions are taken from the dashboard data.
- The four papers cited in the README (CortenMM, KVerus, StarVerus, "Beyond Benchmarks")
  were not read; the "Best Paper Award" is the README's statement.
- How the copy of Asterinas history entered a repository GitHub records as created
  2025-01-21 and not a fork (a push of a full clone, presumably) is [INFERRED] from the
  commit log only.
- The mapping between vostd modules and Asterinas versions rests on the README's note
  (v0.16.0 / v0.19.0) and on the module lists I compared; no file-level diff against
  Asterinas main was made.

A2 asterinas/verus
- Why `main` has not absorbed upstream since 2026-11-26 was not determined: the fork's and
  vostd's Actions logs were not read. The three possible reasons (vostd verification failing
  on the candidate, promotion pending, automation halted) are not distinguished.
- The branches `sosp25-artifact` and `archive-20251225` were not fetched; `any-support` and
  `kverus-sledgehammer` were read only through their last 8 and 15 commits.
- Upstream history was searched for the fork's fix within the final depth of 500 commits
  (1,085 commits reachable from `upstream/main`, since 2025-05-15 on both sides); that the
  fix is absent upstream rests on that search and on PR 2921's page showing "Open".
- Verus's own test suite, release process and documentation were not assessed; upstream is
  treated as "the thing to take" on the strength of its activity and release cadence only.

A3 tpm-core
- No public evidence was found that the crate has ever run against a real TPM or a
  simulator, and none was found that it has not; absence of evidence is the finding.
- The "Asterinas TPM stack" named in the README was not located in any public Asterinas
  repository or branch I could see.
- The two forks (the author's and the contributor's) were not inspected beyond the fork list.
- The verified sub-crate was read but not checked: whether its proofs hold, with which
  toolchain, and whether they rule out the undersized-buffer panic is unknown. The
  `vstd` pin `0.0.0-2026-07-27-0206` fixes the library version but no `rust-toolchain.toml`
  fixes the compiler.
- The published crate 0.1.4 was not downloaded or compared byte-for-byte with the tree at
  commit `08c14d1`; the claim that it lacks PR #18 rests on dates (published 2026-10-16,
  fix merged 2026-11-26).
- docs.rs shows documentation for 0.1.4 but the page did not expose build metadata; that the
  crate compiles on docs.rs is [INFERRED] from the documentation existing.
- No TPM simulator-based or otherwise tested Rust transport was evaluated for comparison;
  the closing remark of §2.3 is a suggestion, not a finding.

Not in scope
- Kani, the Rust `tpm2` protocol crates, `rust-tpm`/`tss`-style libraries, and Linux's own
  TPM driver were not examined; nothing in this report ranks `tpm-core` against them.

## 5. Sources

Local trees (all under `/var/tmp/os-research/repos/`; commits in §0)
- `c2-vostd/` — `README.md`, `AGENTS.md`, `Cargo.toml`, `Makefile`, `VERSION`,
  `rust-toolchain.toml`, `COPYRIGHT`, `LICENSE-MPL`, `.licenserc.yaml`, `.cargo/config.toml`,
  `dv/README.md`, `dv/Cargo.toml`, `dv/src/count.rs`, `dv/src/verus.rs` (searched),
  `.github/workflows/{ci,ci-upstream-verus,ci-irc11,ensures-coverage,verus-update-test}.yml`
  (`ci-perf-comment.yml` was not read),
  `.github/actions/{verify,setup-verus,stats,pages}/action.yml`, `tools/verus_stats.py` (head and searched),
  `tools/patches/verus-irc11.patch` (file list only), `docs/coding-guidelines/{README,proof-engineering}.md` (outline),
  `ostd/src/**` (read in part: `mm/page_table/cursor/locking.rs`, `sync/wait.rs`,
  `mm/frame/segment.rs`, `arch/x86/kernel/tsc.rs`, `io/io_port/allocator.rs`,
  `sync/rwmutex.rs`, `arch/x86/trap/{trap.S,syscall.rs}`, `arch/riscv/trap/trap.rs`,
  `util/range_alloc.rs`; the rest by line and pattern counts),
  `ostd/specs/mm/page_table/{owners.rs,cursor/owners.rs,cursor/va_lemmas.rs}` (read in part),
  `verified_libs/vstd_extra/{Cargo.toml,src/lib.rs,src/state_machine/mod.rs,src/temporal_logic/mod.rs}`,
  `verified_libs/bitflags/src/lib.rs`; git history of the same clone.
- `c2-verus/` (fork, `main` at `211934e`) — `README.md`, `LICENSE`, `rust-toolchain.toml`,
  `.github/workflows/upstream-sync.yml`, `.github/workflows/promote-update-test.yml`,
  `source/rust_verify/src/rust_to_vir_impl.rs` (fork hunk), `source/vstd/` (counts only);
  remotes `origin` and `upstream` (`upstream/main` at `cf60594e`); `FETCH_HEAD`s of
  `any-support`, `kverus-sledgehammer`, `update-test`.
- `c2-tpm-core/` (`main` at `e513146`; `tpm-core-verus` at `9afedf71`, read via `git show`) —
  `README.md`, `Cargo.toml`, `Cargo.lock`, `LICENSE`, `.gitignore`,
  `src/{lib,crypto,boot,probe,cmd,xfer,mmio,phy,crb,buf,chip}.rs` (read in full or in part),
  all other `src/*.rs` (line counts, pattern counts); on the side branch
  `Cargo.toml`, `tpm-core-verus/Cargo.toml`, `tpm-core-verus/Cargo.lock`, `README.md`,
  `tpm-core-verus/src/**` (pattern counts and classifier), `tpm-core-verus/src/phy.rs` (quoted).
- `asterinas/` (shared clone, VERSION 0.19.0; `rg`, `ls`, `wc` only) — top-level `Cargo.toml`,
  `Cargo.lock`, `ostd/**`, `test/initramfs/src/conformance/gvisor/blocklists/tcp_socket_test`,
  `book/src/kernel/linux-compatibility/README.md`.

GitHub REST API (4 calls, 2026-11-30)
- `https://api.github.com/repos/asterinas/vostd`
- `https://api.github.com/repos/asterinas/verus`
- `https://api.github.com/repos/asterinas/tpm-core`
- `https://api.github.com/repos/verus-lang/verus/releases/latest`

Web pages
- https://github.com/asterinas/vostd ; `.../blob/main/README.md`
- https://github.com/asterinas/vostd/actions/workflows/ci.yml
- https://github.com/asterinas/vostd/commit/8a20d9a491a107887baf664ec83fd5cc8afd5c81 (no checks panel rendered)
- https://asterinas.github.io/vostd/ → `stats/snapshot.json`, `stats/history.json`, `stats/verification-bugs.json`
- https://github.com/asterinas/verus (fork page)
- https://github.com/verus-lang/verus/pull/2921
- https://github.com/asterinas/tpm-core ; `.../blob/main/README.md`
- https://github.com/asterinas/tpm-core/pull/18 ; https://github.com/asterinas/tpm-core/issues/7
- https://github.com/asterinas/tpm-core/forks
- https://github.com/orgs/asterinas/repositories?q=tpm
- https://docs.rs/tpm-core
- Papers named by vostd's README (not read): https://dl.acm.org/doi/10.1145/3731569.3764836
  (CortenMM), https://dl.acm.org/doi/10.1145/3832783.3834503 (KVerus),
  https://dl.acm.org/doi/10.1145/3770855.3818485 (StarVerus),
  https://dl.acm.org/doi/10.1145/3832783.3834504 (Beyond Benchmarks).

crates.io API
- `https://crates.io/api/v1/crates/{vostd,ostd,tpm-core,tpm_core,verus,vstd,vstd_extra}`
- `https://crates.io/api/v1/crates/tpm-core/versions` ; `.../tpm-core/owners`

Search
- Web search for `"tpm-core" Asterinas Verus TPM 2.0` (2026-11-30): returned the repository
  and the organisation page; no public "Asterinas TPM stack" and no third-party user.
