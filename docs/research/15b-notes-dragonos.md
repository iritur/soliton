> **Soliton research dossier — full notes behind study [`15b`](15b-companion-repositories.md), DragonOS's six repositories.** Prepared 2026-11-30 by an automated researcher from clones of each repository and of each upstream; nothing was built or run, and these notes were not re-checked by a second party. Evidence classes are defined in [00-methodology.md](00-methodology.md) §3.3.

# DragonOS companion repositories — reuse assessment for Soliton

Research date: 2026-11-30. Researcher: C1 (companions). Status: COMPLETE.
Scope: six repositories under https://github.com/DragonOS-Community/ — smoltcp (D1),
virtio-drivers (D2), acpi-rs (D3), xarray (D4), libfuse (D5), DADK (D6).

Tag legend: [CODE path@commit] read in a source tree at a recorded commit ·
[DOC url] official documentation or README (what the project says about itself) ·
[API url] a JSON API record quoted through WebFetch · [MEASURED] a number produced by
the exact command given next to it · [CLAIM url] a statement without independent
evidence · [INFERRED] reasoning from stated premises.

Constraints honoured: read-only (nothing built, tested or executed from any clone; no
interpreter or build tool run inside a clone), one new empty directory per clone, no
pickaxe search on partial clones, exactly 4 GitHub REST API calls (repo metadata only),
crates.io API via WebFetch.

## 0. Method and clone snapshots

### 0.1 Procedure

1. Each fork cloned with `git clone --depth 500 <url> /var/tmp/os-research/repos/c1-<name>`
   into a new empty directory.
2. Each upstream (the fork parent where one exists) cloned the same way into
   `c1-up-<name>`, then added to the fork clone as a second remote and fetched with the
   same depth: `git -C <fork> remote add upstream <url> && git -C <fork> fetch --depth 500 upstream <default-branch>`.
3. Divergence read with `git -C <fork> rev-list --left-right --count upstream/<default>...HEAD`
   (output = `behind<TAB>ahead`) and `git -C <fork> merge-base upstream/<default> HEAD`.
4. Fork changes read from `git log --reverse --format='%h %ad %an | %s' --date=short upstream/<default>..HEAD`,
   `git log --numstat`, and `git diff --stat <merge-base> HEAD` / `git diff <merge-base> HEAD -- <path>`.
5. Upstream checked by commit MESSAGE with `git log --no-merges -i -E --grep='<pattern>' --format='%h %cs %an | %s' HEAD..upstream/<default>`
   and by public-item signature with `rg` on the upstream working tree.

**Method note (trap for other researchers).** Fetching a shallow upstream into a shallow
fork clone rewrote the SHARED shallow boundary and silently truncated the fork's own
reachable history: smoltcp fell from 1,400 to 1,388 reachable commits and acpi-rs from
618 (complete) to 395. [MEASURED `git rev-list --count HEAD` before/after the fetch] To
make every count exact rather than a lower bound, the fork-side clones were then
deepened from their own remotes with a larger bounded depth (`git fetch --depth 3000
origin <branch>` and `... upstream <branch>`; libfuse 4000/3000; acpi 1000). All five
fork-side clones are now unshallow (`git rev-parse --is-shallow-repository` = false)
and hold the complete history of both sides; the counts below come from that state.
The separate `c1-up-*` directories were left at depth 500 and were used only for
working-tree reads of the upstream tip.

### 0.2 Command legend (every measured number cites one of these)

| Key | Command |
|-----|---------|
| K1 | `git -C <repo> rev-list --count <ref>` (total commits; add `--no-merges` / `--merges` as stated) |
| K2 | `git -C <repo> log --reverse --format='%cs' <ref> \| head -1` (first commit date); `git -C <repo> log -1 --format='%cs' <ref>` (last) |
| K3 | `git -C <repo> rev-list --count <ref> --since=2025-11-30` (commits in the last 12 months; 2025-11-30 minus one year, research date 2026-11-30) |
| K4 | `git -C <repo> log --format='%ae' <ref> \| sort -u \| wc -l` (distinct author e-mails; add `--since=2025-11-30` for the 12-month figure) |
| K5 | `git -C <repo> ls-files -- '*.rs' \| xargs -I{} wc -l <repo>/{} \| awk '{s+=$1} END {print s+0}'` (lines of Rust in tracked `.rs` files, blanks and comments included) |
| K6 | `rg -N --no-filename '^\[package\]' <repo> -g 'Cargo.toml' \| wc -l` (number of crates) |
| K7 | `git -C <fork> rev-list --left-right --count upstream/<default>...HEAD` (behind, ahead) |
| K8 | `git -C <fork> merge-base upstream/<default> HEAD` |
| K9 | `git -C <fork> diff --stat=160 <merge-base> HEAD` |
| K10 | `git -C <fork> log --no-merges -i -E --grep='<pattern>' --format='%h %cs %an \| %s' HEAD..upstream/<default>` |
| K11 | `git for-each-ref --sort=-creatordate --format='%(refname:short) %(creatordate:short)' refs/tags` |
| K12 | for libfuse the same as K5 with `'*.c'` / `'*.h'` instead of `'*.rs'` |

### 0.3 Clone snapshots

| Side | Directory | Remote / URL | Ref | Commit | Commit date | History state at end |
|------|-----------|--------------|-----|--------|-------------|----------------------|
| D1 fork | `c1-smoltcp` | https://github.com/DragonOS-Community/smoltcp | `HEAD` = `origin/dragonos/v0.12.0` (default) | `51cf0f2a10503dcf5be6438a387b8116d8173b67` | 2026-10-24 15:52:18 +0800 | complete, 1,880 commits |
| D1 upstream | `c1-smoltcp` remote `upstream`; also `c1-up-smoltcp` | https://github.com/smoltcp-rs/smoltcp | `upstream/main` | `7de37764f793ad70c44096d746f9f8715496709b` | 2026-11-24 10:24:49 +0000 | complete in `c1-smoltcp` (2,118 commits); `c1-up-smoltcp` stays depth 500 |
| D2 fork | `c1-virtio-drivers` | https://github.com/DragonOS-Community/virtio-drivers | `master` | `82d783c935084a67c2e0a3bead0266a66aed80fd` | 2026-07-23 13:57:37 +0800 | complete at depth 500 (340 commits) |
| D2 upstream | `c1-virtio-drivers` remote `upstream`; also `c1-up-virtio-drivers` | https://github.com/rcore-os/virtio-drivers | `upstream/master` | `4d3200fd073b11591b27cfcf92fcfc1ab4824d5d` | 2026-11-19 16:09:22 +0000 | complete at depth 500 (724 commits) |
| D3 fork | `c1-acpi-rs` | https://github.com/DragonOS-Community/acpi-rs | `main` | `1bbdc9767ac72725fa7bdbc53260b5b6baa2bce1` | 2026-07-18 16:42:12 +0800 | complete, 618 commits |
| D3 upstream | `c1-acpi-rs` remote `upstream`; also `c1-up-acpi` | https://github.com/rust-osdev/acpi | `upstream/main` | `65c203d2557625b3d940368f9909190dad1917c6` | 2026-11-26 17:58:31 +0000 | complete in `c1-acpi-rs` (906 commits); `c1-up-acpi` stays depth 500 |
| D4 fork | `c1-xarray` | https://github.com/DragonOS-Community/xarray | `main` | `5113ad0ea01e92a24e4017d4abe3ac10e9262afb` | 2026-02-24 17:26:25 +0800 | complete, 20 commits |
| D4 upstream | `c1-xarray` remote `upstream`; also `c1-up-xarray` | https://github.com/asterinas/xarray | `upstream/main` | `1dad5d9b74aac30193bd242a97077b4c54933830` | 2024-07-01 22:52:18 +0800 | complete, 18 commits |
| D5 fork | `c1-libfuse` | https://github.com/DragonOS-Community/libfuse | `master` | `ecfb20412081b54814bf8f0fb059ec5c24633c17` | 2026-02-11 10:37:45 +0100 | complete, 2,332 commits |
| D5 upstream | `c1-libfuse` remote `upstream`; also `c1-up-libfuse` | https://github.com/libfuse/libfuse | `upstream/master` | `a007dfb1f8b1545b2b6501e59e39fd30889f1cba` | 2026-11-27 13:54:35 +0100 | complete in `c1-libfuse` (2,898 commits); `c1-up-libfuse` stays depth 500 |
| D6 | `c1-dadk` (no upstream: original project) | https://github.com/DragonOS-Community/DADK | `main` | `3c2246f2bb91ba9585652db99b11b8df74e07d8d` | 2026-02-10 10:55:34 +0800 | complete at depth 500 (93 commits) |

Every fork clone has exactly one own branch (the default); `git branch -a` showed no
other remote branches. Cross-references into two clones that belong to other
researchers (`/var/tmp/os-research/repos/dragonos` at `cf2dd5db`, 2026-11-30;
`/var/tmp/os-research/repos/asterinas` at `8c3943b21`, 2026-11-30) were read-only
`rg`/`git ls-files` looks and are marked as such.

## 1. Verdict table

| # | Repository | Kind | Fork of | Licence | Rust lines (K5) | Last commit | Ahead / behind upstream (K7) | What the DragonOS side adds | Upstream state | Verdict | Soliton need |
|---|-----------|------|---------|---------|------------------|-------------|------------------------------|-----------------------------|----------------|---------|--------------|
| D1 | smoltcp | GitHub fork, branch `dragonos/v0.12.0` | smoltcp-rs/smoltcp | 0BSD | 70,783 (125 files) | 2026-10-24 | +63 / −301, base = v0.12.0 (2024-11-28), never merged upstream since | 45 non-merge commits, +16,084/−782: integration-owned packet storage, alloc-backed TIME-WAIT table, dynamic TCP buffers, PMTU, explicit next-hop dispatch, ingress hooks | active: 0.14.0 (2026-08-17), 209 commits / 12 months | **USE THE UPSTREAM**; fork = reference only | (1) TCP/IP |
| D2 | virtio-drivers | re-hosted copy (not a GitHub fork) | rcore-os/virtio-drivers | MIT | 10,359 (44 files) | 2026-07-23 | +10 / −394, base = v0.7.2 (2024-04-23), one upstream merge on 2024-04-29 | queue: heap constructor, teardown detach, race-free notify enable, checked ids; console irq control; net prepare/pending; non-blocking flush; FileSystem/Pmem device types | active: 0.13.0 (2026-03-03), 113 commits / 12 months | **USE THE UPSTREAM**; port 4 small queue ideas | (2) virtio |
| D3 | acpi-rs | GitHub fork | rust-osdev/acpi | MIT OR Apache-2.0 | 11,745 (34 files) | 2026-07-18 | +5 / −293, base 2023-10-18, never merged (one squash carried upstream work) | SDT header iterator, whole-table mapper, public RSDP fields, RSDP revision/checksum fix — all already upstream in another form | active: 6.1.1 (2026-03-08), 7.0.0-pre2 (2026-11-15), 139 commits / 12 months | **USE THE UPSTREAM** (7.0.0-pre2 carries the RSDP fix; 6.1.1 does not) | (3) ACPI |
| D4 | xarray | GitHub fork | asterinas/xarray | none in either repo; crates.io metadata says MPL-2.0 | 2,519 (9 files) | 2026-02-24 | +2 / −0, base = upstream HEAD (2024-07-01) | optional `slab-friendly` feature (heap-allocated node slots, 2 tests), `smallvec` pin, `ty()` rewrite | dormant: HEAD 2024-07-01; crates.io 0.1.1 (2024-07-08) | **USE THE UPSTREAM** (conditional: MPL-2.0, nightly); fork = reference only | (4) index-keyed store |
| D5 | libfuse | GitHub fork = unmodified snapshot | libfuse/libfuse | LGPL-2.1 (`lib/`, `include/`) + GPL-2.0 (rest); `fuse_kernel.h` BSD-2-Clause OR GPL-2.0-with-syscall-note | 0 (C: 30,342 `.c` + 8,071 `.h`) | 2026-02-11 | +0 / −566 | nothing: zero own commits | active: fuse-3.18.3 latest; master at 3.19.0-rc0; 607 commits / 12 months | **SKIP** the fork; references for the protocol live elsewhere | serves none directly; (5) only as protocol reference |
| D6 | DADK | original DragonOS project | — | GPL-2.0-only (one file SPDX MPL-2.0, one file GPLv2-or-later notice) | 10,038 (65 files, 4 crates) | 2026-02-10 | n/a | n/a | last release v0.6.1 (2026-02-10); crates.io `dadk` stops at 0.4.0 | **SKIP** (reference only for its task-manifest design) | (6): fails the no-Linux-ABI test |

## 2. Per-repository assessment

### D1 — DragonOS-Community/smoltcp

**Identity.** GitHub fork: the repository page says "forked from smoltcp-rs/smoltcp"
[DOC https://github.com/DragonOS-Community/smoltcp]; the API record confirms
`"fork": true`, `"parent": {"full_name": "smoltcp-rs/smoltcp"}`, `"created_at":
"2023-03-18T09:48:38Z"`, `"default_branch": "dragonos/v0.12.0"`, `"pushed_at":
"2026-10-24T07:52:18Z"`, `"stargazers_count": 0`, `"forks_count": 1` [API
https://api.github.com/repos/DragonOS-Community/smoltcp]. The crate manifest keeps the
upstream name and repository field: `name = "smoltcp"`, `version = "0.12.0"`,
`repository = "https://github.com/smoltcp-rs/smoltcp.git"` [CODE
c1-smoltcp/Cargo.toml@51cf0f2a lines 2-10]. Not published under its own name: the
crates.io crate `smoltcp` is the upstream's (`"repository":
"https://github.com/smoltcp-rs/smoltcp.git"`, 24 versions, latest `"0.14.0"` created
`2026-08-17T01:47:21Z`, then 0.13.1 2026-04-30, 0.13.0 2026-03-20, 0.12.0 2024-11-28)
[API https://crates.io/api/v1/crates/smoltcp]. The fork carries no tag beyond the
inherited `v0.12.0` (9 tags; K11) and has no releases.

**Self-description vs verified.** The README is byte-for-byte the v0.12.0 README: it is
not in the list of files changed since the merge-base (`git diff --name-only
d2d64709 HEAD` lists 65 files, none of them README, licence or CI files) [CODE]. It
contains no statement of the fork's purpose; it still advertises `smoltcp = "0.10.0"`
and says "Selective acknowledgements are not implemented", "Congestion control is not
implemented", "Time-wait timeout has a fixed interval of 10 s" [DOC
c1-smoltcp/README.md]. The purpose is therefore only recoverable from commit messages
and code.

**Licence.** `license = "0BSD"` in the only library manifest [CODE Cargo.toml line 14];
`fuzz/Cargo.toml` (`smoltcp-fuzz` 0.0.1) declares no licence [CODE]. The licence file
`LICENSE-0BSD.txt` ("Copyright (C) smoltcp contributors") is byte-identical to the
upstream's (`cmp` → identical) [CODE]. No `.rs` file in the fork contains a copyright,
licence or SPDX line (`rg -i 'copyright|licen[sc]e|SPDX'` over all tracked `.rs` → 0
files), so the 7 new files and all changed files carry no separate statement; they fall
under the crate's 0BSD file. [INFERRED] Compatible with `MIT OR Apache-2.0`.

**Size.** 70,783 lines of Rust in 125 files (K5), of which 67,089 under `src/`;
upstream tip: 61,939 lines in 120 files (K5). 1 library crate + 1 fuzz crate (2
`[package]` blocks, K6).

**Activity.** Fork: 1,880 commits total (K1; 1,503 non-merge, 377 merges), which equals
the "1,880 Commits" on the repository page [DOC]; first commit 2016-12-10 (`bc8b038`,
whitequark, inherited from upstream), last 2026-10-24 (K2); 63 commits in the last 12
months, all fork-only, 45 non-merge (K3); 159 author identities in all history (K4), of
which 3 in the last 12 months (K4): `LoGin <longjin@DragonOS.org>` 44, `longjin
<longjin@dragonos.org>` 18, `jinlong <jinlong@tencent.com>` 1 (`git log --format='%an
<%ae>' upstream/main..HEAD | sort | uniq -c`) [INFERRED: one person, the DragonOS
maintainer, under three identities]. Last release: none of its own. Upstream: 2,118
commits, 195 authors, last commit 2026-11-24, 209 commits in the last 12 months (143
non-merge) by 29 authors (K1-K4 on `upstream/main`).

**Divergence from upstream.** K7 → `301 63`: 301 behind, 63 ahead, exact (both sides
complete). Merge-base `d2d647090d544b1e7c142571da9d55f7280f664b`, 2024-11-28, "Release
v0.12.0" (K8). The first fork-only commit `861e605` (2025-12-30, "refactor: make
internal APIs public for external use") has that commit as its direct parent, so the
branch is strictly linear from the v0.12.0 release. The fork has NEVER merged upstream:
all 18 merge commits in `upstream/main..HEAD` have fork-only second parents (checked
with `git merge-base --is-ancestor <p2> upstream/main` for each) and their subjects are
"Merge pull request #N from DragonOS-Community/codex/issue-2233-…" or
"…/dragonos/onlink-route-next-hop" [CODE]. Upstream has since released 0.13.0, 0.13.1
and 0.14.0 [API crates.io; tags v0.14.0 2026-08-17, v0.13.1 2026-04-30, v0.13.0
2026-03-20 by K11].

**What the fork changes.** K9: `65 files changed, 16084 insertions(+), 782
deletions(-)`. Files added (7): `src/iface/ingress_packet.rs` (356), `src/iface/
tcp_time_wait.rs` (337), `src/socket/tcp/time_wait.rs` (744), `src/storage/
packet_bytes.rs` (222), `src/iface/interface/tests/tcp_listener.rs` (555),
`src/iface/interface/tests/tcp_transport.rs` (425), `tests/owned_buffers.rs` (523).
Per-file figures from `git diff --numstat <merge-base> HEAD` (insertions/deletions):
`src/socket/tcp.rs` +3,860/−103, `src/iface/interface/tests/ipv4.rs` +2,627/−14,
`src/iface/interface/mod.rs` +909/−88, `src/iface/interface/tests/ipv6.rs`
+1,390/−13, `src/iface/interface/multicast.rs` +538/−95,
`src/iface/interface/ipv4.rs` +492/−77, `src/socket/udp.rs` +358/−29,
`src/iface/fragmentation.rs` +348/−31, `src/iface/socket_set.rs` +348/−19,
`src/iface/interface/tests/sixlowpan.rs` +313/−28, `src/iface/interface/tests/mod.rs`
+254/−1, `src/phy/mod.rs` +223/−2, `src/storage/ring_buffer.rs` +198/−2,
`src/iface/neighbor.rs` +99/−15; `Cargo.toml` +5/−2 (pins `defmt` to `>=0.3.8,
<0.3.100` and `url` to `=2.4.1`, both commented as MSRV 1.80 keeps). Test files
(`tests/` paths) account for +6,087 of the 16,084 inserted lines (37.8%) [MEASURED:
`git diff --numstat <merge-base> HEAD | awk '$3 ~ /(^|\/)tests?\// {a+=$1; d+=$2} END {print a, d}'`
→ 6087 56]. Substance, from
the fork-only messages and code [CODE]:

- "make internal APIs public for external use" (first commit), then features added by
  DragonOS for its kernel integration: TCP getters for metrics, "dynamic buffer
  resizing and improved window handling" (#2), "reset FIN-WAIT data after receive
  shutdown" (#5), on-link routes without gateways, "routed L3 transmit tokens" in the
  PHY layer, lazy egress admission, bounded IPv4 reassembly memory, "dispatch IPv4 via
  explicit next hops", neighbour-resolution state and invalidation, "runtime link
  configuration", listener IP-version constraints, PMTU learning and resegmentation
  (#41), "owned socket buffers and prepared replacement" (#42), UDP receive filters,
  "prepare transmit buffers before emission" (#47, #48).
- New modules state their purpose in their first line: `src/socket/tcp/time_wait.rs`
  "Compact protocol state shared by attached and detached TIME-WAIT sockets.";
  `src/iface/tcp_time_wait.rs` "Alloc-backed TIME-WAIT storage, excluded from active
  socket polling."; `src/storage/packet_bytes.rs` "Integration-owned linear packet
  bytes. Allocation is prepared before emission." and "Unique packet bytes supporting
  zero-copy ownership transfer."; `src/iface/ingress_packet.rs` "A single received IP
  packet that is copied only if a hook needs to rewrite it.", defining `trait
  IpIngressFilter` with `PreRoutingVerdict` / `RouteInputVerdict` / `LocalInputVerdict`
  (a netfilter-like hook model).
- Public API present in the fork's `src/socket/tcp.rs` and absent from upstream `main`:
  79 `pub`/`pub(crate) fn` names in the fork's file for which no `fn <name>` exists
  anywhere under upstream `src/socket/` [MEASURED: `rg -o --no-filename 'pub(\(crate\))? fn [a-z_0-9]+' <fork>/src/socket/tcp.rs | awk '{print $NF}' | sort -u | while read fn; do rg -q "fn $fn\b" <upstream>/src/socket || echo "$fn"; done | wc -l` → 79; spot-checked names such as `cwnd`, `rtt`, `open_connection` do not exist as functions at the merge-base v0.12.0 either, so they are fork additions], among them
  `set_send_buffer_size`, `set_recv_buffer_size`, `set_receive_buffer_limit`,
  `replace_prepared_send_buffer`, `replace_prepared_receive_buffer`,
  `ensure_time_wait`, `retire_time_wait`, `set_time_wait_duration`, `pmtu_discover`,
  `set_pmtu_discover`, `schedule_pmtu_retransmit`, `send_slice_with_urgent`,
  `at_urgent_mark`, `consume_urgent`, `set_listen_ip_version`, `set_bound_device`,
  `set_lifecycle_observer`, `set_recv_error_policy`, `cwnd`, `ssthresh`, `rtt`, `rto`,
  `retransmits`. The PHY layer adds types rather than functions: `IpOutputClass`,
  `IpOutputError`, `TxEgressError`, `TxEgressOverride` (`src/phy/mod.rs:506-538`; all
  four absent from upstream `src/`). On the interface: `dispatch_ip_packet`,
  `dispatch_ipv4_packet`, `invalidate_neighbor`, `is_neighbor_resolved`,
  `set_packet_buffer_allocator`, `set_neighbor_discovery_enabled`, `poll_filtered`. On
  UDP: `set_receive_filter`, `swap_prepared_receive_buffer`, `unbind`.
- Term frequency in `src/` (`rg -c -i --no-filename <term> | awk '{s+=$1} END {print s}'`),
  fork vs upstream tip: `time_wait` 122 vs 14; `resize` 44 vs 4; `owned` 102 vs 4;
  `next_hop` 55 vs 11; `egress` 133 vs 28; `slaac` 0 vs 162.
- Many PR branch names are `codex/issue-2233-…` [CODE merge subjects]; [INFERRED] they
  were produced with an AI coding agent against DragonOS issue 2233.

**Upstream state and whether it already has the fork's changes.** Upstream is very
active (above). Search of the 301 upstream-only commit messages (K10) for
`time.?wait|timewait`, `resiz|dynamic (buffer|window)|grow`,
`owned (buffer|socket)|packet_bytes|PacketBytes`, `next.?hop`, `window scal`,
`plpmtu|path mtu|pmtu`, `namespace` returned NOTHING; `egress` matched only 4 unrelated
commits (Cubic no_std build, TCP SYN crash, `poll_at`, "Exhaust egress state on
`poll`"). Upstream went other ways after v0.12.0: SLAAC (12 commits, 2026-01-31 to
2026-11-03), route getters, a `netsim` test, an `iface` fuzz target — files the fork
lacks (`examples/slaac.rs`, `src/iface/slaac.rs`, `tests/netsim.rs`,
`fuzz/fuzz_targets/iface.rs`, found with `comm -13` of the two `ls-files` lists).
Upstream's own README still says "Selective acknowledgements are **not** implemented",
"Probing Zero Windows is implemented", "Packetization Layer Path MTU Discovery …
**not** implemented", "Time-wait timeout has a fixed interval of 10 s" [DOC
c1-up-smoltcp/README.md]. Conclusion: upstream does not contain the fork's additions
(message and signature search; bodies were not diffed). Upstream tip manifest:
`version = "0.14.0"`, `edition = "2024"`, `rust-version = "1.91"`, `license = "0BSD"`
[CODE c1-up-smoltcp/Cargo.toml@7de37764 lines 2-14].

**Consumption inside DragonOS (cross-reference, read-only).** The kernel vendors this
fork at its HEAD: `kernel/crates/smoltcp/Cargo.toml:1` "# Vendored from
DragonOS-Community/smoltcp at 51cf0f2a10503dcf5be6438a387b8116d8173b67 (0BSD)." [CODE
repos/dragonos/kernel/crates/smoltcp/Cargo.toml@cf2dd5db].

**Verdict: USE THE UPSTREAM (smoltcp 0.14.0). The fork is REFERENCE ONLY.** Reasons:
(1) the fork is a hard fork of a two-year-old release, 301 commits and three releases
behind, with no upstream merge ever; (2) its +16k lines are shaped by DragonOS's model
in which the kernel owns buffers, routing and transport policy ("integration-owned",
"namespace-owned"), exactly the integration layer a different kernel would have to
redo against its own buffer and scheduling model; (3) upstream is healthy and permissive
(0BSD). Serves need (1). Reference value of the fork for Soliton: a verified list of
what a general-purpose OS ended up adding on top of smoltcp — owned/replaceable socket
buffers and a fallible packet allocator, an alloc-backed TIME-WAIT table outside the
polled socket set, dynamic TCP buffer growth, PMTU handling, listener IP-version/device
binding, ingress hooks, race-free neighbour discovery — to be re-implemented on 0.14.0
if and when measurements say they are needed.

### D2 — DragonOS-Community/virtio-drivers

**Identity.** NOT a GitHub fork. The repository page shows no "forked from" line and
describes itself as "VirtIO guest drivers in Rust. (From rcore)" [DOC
https://github.com/DragonOS-Community/virtio-drivers]; the API record says `"fork":
false`, no `parent`, `"created_at": "2023-04-03T10:07:07Z"`, `"pushed_at":
"2026-07-23T05:57:37Z"`, `"stargazers_count": 1`, `"license.spdx_id": "MIT"` [API
https://api.github.com/repos/DragonOS-Community/virtio-drivers]. The upstream named by
the crate manifest is rcore-os: `name = "virtio-drivers"`, `version = "0.7.2"`,
`repository = "https://github.com/rcore-os/virtio-drivers"` [CODE
c1-virtio-drivers/Cargo.toml@82d783c9 lines 2-13]. [INFERRED] It is a re-push of the
upstream history: its oldest commit is the same object as upstream's (`3c9b826`,
2020-03-12). The README is unchanged since the merge-base (not in K9's file list), has
no DragonOS statement, and its links still point at rcore-os [DOC
c1-virtio-drivers/README.md]. Not published on crates.io under its own name: the
`virtio-drivers` crate is upstream's (18 versions, latest `"0.13.0"` 2026-03-03, then
0.12.0 2025-09-19, 0.11.0 2025-05-12, 0.10.0 2025-04-08, 0.9.0 2025-01-31, 0.8.0
2024-11-22, 0.7.5 2024-07-30, 0.7.4 2024-07-08) [API
https://crates.io/api/v1/crates/virtio-drivers]. The fork carries no tag (K11: 0).

**Licence.** `license = "MIT"` in the library manifest [CODE Cargo.toml line 4]; the
four example crates (`examples/aarch64`, `examples/riscv`, `examples/vsock_server`,
`examples/x86_64`) declare none [CODE]. `LICENSE` is the MIT text, "Copyright (c)
2019-2020 rCore Developers", byte-identical to upstream's (`cmp`) [CODE]. No `.rs`
file carries its own copyright, licence or SPDX line (rg over tracked `.rs` → 0 files).
Compatible with `MIT OR Apache-2.0`.

**Size.** 10,359 lines of Rust in 44 files (K5; 8,513 under `src/`); upstream tip:
17,091 lines in 61 files (14,162 under `src/`). 1 library crate + 4 example crates (5
`[package]` blocks, K6).

**Activity.** Fork: 340 commits (K1; 295 non-merge, 45 merges), first 2020-03-12, last
2026-07-23 (K2); 5 commits in the last 12 months (K3); 19 authors in all history (K4),
1 in the last 12 months. Fork-only authors: `LoGin <longjin@DragonOS.org>` 9, `longjin
<longjin@DragonOS.org>` 1. No release, no tag. Upstream: 724 commits, 48 authors, last
commit 2026-11-19, 113 commits in the last 12 months (91 non-merge) by 18 authors
(K1-K4 on `upstream/master`); last release 0.13.0 (2026-03-03, tag and crates.io); the
GitHub releases page says "There aren't any releases here" (tags only) [DOC
https://github.com/rcore-os/virtio-drivers/releases].

**Divergence from upstream.** K7 → `394 10`: 394 behind, 10 ahead, exact. Merge-base
`2f12110205f0a53a7854bcc437d35e70dbdee55c`, 2024-04-23, "Prepare for 0.7.2 release.
(#129)" (K8). History: the copy starts from upstream `61ece50` (2023-12-23); the first
own commit `448a781` (2024-04-23) sits on it; on 2024-04-29 the fork merged upstream
master of that day — merge `3a21116` "Merge remote-tracking branch 'rcore/master'",
whose second parent is exactly the v0.7.2 commit (graph read with `git log --graph
2f121102~1..3a21116`). So the fork HAS merged upstream, once, and never again in the
31 months since.

**What the fork changes.** 9 non-merge commits by one author [CODE
`git log --reverse … upstream/master..HEAD`]: "Use atomic reads and writes for
available and used ring" (#2, 2024-04-23); "Fix enable_interrupts method in VirtIONet"
(#3); "feat(virtio-blk): add interrupt enable and disable function" (#4);
"feat(device/console): add enable/disable interrupt methods" (#5, 2025-03-14);
"feat(transport): add FileSystem device type and expose queue module" (#7, 2026-02-28);
"feat(blk): add non-blocking flush support" (#8, 2026-05-04); "feat(transport): add
Pmem device type (ID 27)" (#9, 2026-06-04); "feat(queue): add new_boxed constructor and
detach_unused method" (#10, 2026-07-10); "fix(queue): close virtqueue notification
races" (#11, 2026-07-23). K9: `8 files changed, 457 insertions(+), 12 deletions(-)`:
`src/queue.rs` +304/−7, `src/device/net/dev_raw.rs` +74/−2, `src/device/blk.rs` +61/−0,
`src/device/console.rs` +10/−0, `src/transport/mod.rs` +4/−0, `src/lib.rs` +2/−1,
`src/device/net/dev.rs` +1/−1, `src/transport/pci/bus.rs` +1/−1 (`git diff --numstat`). Substance [CODE, `git
diff <merge-base> HEAD -- <path>`]: in `queue.rs` a `dev_notify` flag so that
`pop_used` does not advance `used_event` while notifications are suppressed ("NAPI's
notification suppression"), `new_boxed` ("Creates a new VirtQueue directly on the
heap… avoids placing the full `VirtQueue` value on the caller's stack"),
`enable_dev_notify_prepare` + `dev_notify_pending` (race-closing enable, modelled on
the virtqueue enable/poll protocol), `peek_used_id` (keep the device-provided `u32`
before narrowing), `unsafe detach_unused` (recycle chains that will never reach the
used ring, for teardown), validation of out-of-range device ids in `pop_used`, plus 4
unit tests; in `net/dev_raw.rs` `InterruptState`, `enable_interrupts_prepare`,
`interrupt_pending`, `poll_transmit_checked`, `poll_receive_checked`; in `blk.rs`
`supports_flush`, `unsafe flush_nb`, `unsafe complete_flush`; in `console.rs`
`enable_interrupts`/`disable_interrupts`; `DeviceType::FileSystem = 26` and
`DeviceType::Pmem = 27`; `pub mod queue`; a lifetime elision fix
(`CapabilityIterator<'_>`); and the one-line bug fix `enable_interrupts` calling
`enable_interrupts` instead of `disable_interrupts`.

**Upstream state and whether it already has the fork's changes.** Upstream is very
active (above) and already took two of the fork's early fixes as upstream PRs from the
same author: `191d9b8` 2024-04-29 "Fix enable_interrupts method in VirtIONet (#131)"
and `442c6e0` 2024-05-02 "feat(virtio-blk): add interrupt enable and disable function
for virtio-blk (#133)" [CODE upstream log]. `pub mod queue` and blk/net
`enable_interrupts`/`disable_interrupts` exist upstream; upstream has its own token
validation (`74a48b0` 2026-05-18 "queue/owning: validate the token before indexing
buffer table") and a private `unsafe fn recycle_descriptors` (`src/queue.rs:432`). NOT
in upstream (K10 over the 394 upstream-only commits returned nothing for `boxed`,
`NAPI|suppress`, `pmem`, `file ?system|fs device|virtiofs|9p` apart from 9P commits,
and `rg` on the upstream tree finds none of `new_boxed`, `detach_unused`,
`enable_dev_notify_prepare`, `dev_notify_pending`, `peek_used_id`, `interrupt_pending`,
`enable_interrupts_prepare`, `poll_*_checked`, `flush_nb`, `FileSystem`, `Pmem`, and no
console interrupt control). What the fork lacks from upstream is larger. Present at
the 0.13.0 tag (2026-03-03) [CODE `git ls-tree -r --name-only 0.13.0` and
`git show 0.13.0:README.md` in c1-up-virtio-drivers]: drivers for RNG
(`src/device/rng.rs`), Sound, 9P (`src/device/virtio_9p.rs`), an x86_64 transport with
port-I/O CAM (`src/transport/x86_64/` incl. `cam.rs`, `hypercalls.rs`), `OwningQueue`
(`src/queue/owning.rs`: "A wrapper around [`VirtQueue`] that owns all the buffers that
are passed to the queue"), edition 2024. Present only on master, in the 74 commits
after the tag (`git rev-list --count 0.13.0..master`): an RTC driver (`d9e9bee`,
2026-05-30), `VIRTIO_F_ACCESS_PLATFORM` support (README says ❌ at the tag, ✅ on
master), virgl 3D/blob GPU support (`f1f215f`, 2026-08-11), `safe-mmio`, `thiserror`
with `default-features = false` [CODE c1-up-virtio-drivers@4d3200f]. The fork's README
lists only Block, Net, GPU, Input, Console, Socket and marks `VIRTIO_F_ACCESS_PLATFORM`
unsupported [DOC c1-virtio-drivers/README.md]. Both sides pin `channel = "stable"`
[CODE rust-toolchain.toml].

**Consumption inside DragonOS (cross-reference, read-only).** `kernel/crates/
virtio-drivers/Cargo.toml:1` "# Vendored from DragonOS-Community/virtio-drivers at
82d783c935084a67c2e0a3bead0266a66aed80fd (MIT). Local extensions: fallible coherent
DMA; avoid inflated modern ring orders." [CODE repos/dragonos@cf2dd5db] — the kernel
runs a copy with further local changes that are in neither repository.

**Verdict: USE THE UPSTREAM (virtio-drivers 0.13.0, or master where a master-only
feature matters).** The fork is a 0.7.2 base from April 2024, 394 commits behind,
missing the RNG driver and the x86 port-I/O transport that Soliton's x86-64 VM target
needs (both in the 0.13.0 release); `VIRTIO_F_ACCESS_PLATFORM` — relevant to "registered
buffers" under a restricted-device transport — exists only on master; its one upstream
merge is 31 months old. Worth re-implementing on top of 0.13.0, as ideas (about 300
lines incl. tests in the fork): the heap-allocated queue constructor (descriptor shadow
arrays are sized by the queue size), the race-closing "prepare / pending" pair for
re-enabling notifications, checking the device-provided descriptor id before narrowing,
and a teardown path for chains that will never complete. Serves need (2).

### D3 — DragonOS-Community/acpi-rs

**Identity.** GitHub fork: page says "forked from rust-osdev/acpi" [DOC
https://github.com/DragonOS-Community/acpi-rs]. The three published crates' manifests
name the upstream repository: `acpi` 5.0.0, `aml` 0.16.4, `acpi-dumper` 0.0.0 and
`rsdp` 2.0.1 all carry `repository = "https://github.com/rust-osdev/acpi"` [CODE
c1-acpi-rs/{acpi,aml,rsdp,acpi-dumper}/Cargo.toml@1bbdc97]. Not published under its own
name: crates.io `acpi` (33 versions, `"repository": "https://github.com/rust-osdev/acpi"`,
latest stable `"6.1.1"` 2026-03-08, pre-releases `"7.0.0-pre2"` 2026-11-15 and
`"7.0.0-pre1"` 2026-10-23, before that 6.1.0 2026-02-10, 6.0.1 2025-08-25, 5.2.0
2025-03-07), `aml` (last release `"0.16.4"` 2023-06-13), `rsdp` (last release
`"2.0.1"` 2023-09-13) [API https://crates.io/api/v1/crates/acpi, …/aml, …/rsdp]. The
fork has no tag and no release.

**Self-description vs verified.** The README is unchanged since the merge-base and
does not mention DragonOS [DOC c1-acpi-rs/README.md]. It still describes the old
layout ("The library is split into three crates… `aml` parses the AML tables (can be
useful, far from feature-complete)").

**Licence.** `license = "MIT/Apache-2.0"` in `acpi`, `aml`, `rsdp`, `acpi-dumper`
[CODE]; `aml_tester` (0.1.0) and `aml/fuzz` (`aml-fuzz` 0.0.0) declare none. Files
`LICENCE-MIT` ("Copyright (c) 2018 Isaac Woods", 21 lines) and `LICENCE-APACHE` (201
lines) are byte-identical to upstream's (`cmp`) [CODE]. No `.rs` file carries its own
copyright, licence or SPDX line. Compatible with `MIT OR Apache-2.0`.

**Size.** 11,745 lines of Rust in 34 files (K5); upstream tip: 16,525 lines in 63
files. 6 `[package]` blocks (K6): workspace members `rsdp`, `acpi`, `aml`,
`acpi-dumper`, `aml_tester` plus the fuzz crate.

**Activity.** Fork: 618 commits (K1; 567 non-merge, 51 merges), first 2018-05-03
(`553b57b`, "Initial commit", Isaac Woods), last 2026-07-18 (K2); 1 commit in the last
12 months (K3); 34 authors in all history (K4). Fork-only authors: `LoGin` 4,
`DonjuanPlatinum` 1. Upstream: 906 commits, 54 authors, last commit 2026-11-26, 139
commits in the last 12 months (126 non-merge) by 12 authors (K1-K4 on `upstream/main`).
Last release: upstream `acpi` 6.1.1 stable / 7.0.0-pre2 pre-release (above).

**Divergence from upstream.** K7 → `293 5`: 293 behind, 5 ahead, exact. Merge-base
`baf55fe8a0530f8c84f9040d1f940ae3a0a7d993`, 2023-10-18, "Compile for aarch64 and i686
targets on CI in addition to x86_64" (K8); the first fork commit `77fed54` has it as
parent. No merge commit exists in the fork-only set, BUT commit `bb8cd15` (2024-09-04,
"Rebase on fb69243 (#3)") is a squash that re-applies upstream work by content without
git ancestry: its body lists upstream subjects — "Create `OpRegion` type…", "Invoke
`_SEG`, `_BBN`, and `_ADR` as methods for PCI region accesses", "AML: implement boolean
field (#211)", "AML: Allow Field in ToInteger (rebased) (#213)", "acpi: add support for
SPCR table (#216)" — with upstream authors' sign-offs [CODE `git show --format=%B`].
So the ancestry count understates how much upstream code the fork carries.

**What the fork changes.** K9: `20 files changed, 1076 insertions(+), 403
deletions(-)`. Files added: `acpi/src/spcr.rs` (286), `aml/src/opregion.rs` (270),
`tests/inc.asl` (9). By commit (`git log --numstat baf55fe..HEAD`): `77fed54` "Add
`SdtHeaderIterator` to get all headers. (#1)" (+39 `acpi/src/lib.rs`); `fb69243` "Add a
function to find and maps the entire table. (#2)" (+13; adds `pub fn
find_entire_table<T: AcpiTable>`); `bb8cd15` the upstream squash (SPCR, OpRegion,
boolean fields, `_SEG`/`_BBN`/`_ADR`, edition 2021, …); `282df2a` "make rsdp members
public (#4)" (9/9 `acpi/src/rsdp.rs`); `1bbdc97` (2026-07-18, DonjuanPlatinum) "fix
rsdp revision and rsdp checksum to fit linux kernel impl (#5)" (+201/−23
`rsdp/src/lib.rs`, +106/−14 `acpi/src/lib.rs`): revision below 2 treated as legacy,
extended checksum over 36 bytes only for revision ≥ 2 ("mirrors Linux
ACPI_RSDP_XCHECKSUM_LENGTH"), XSDT when non-zero else RSDT, unit tests for rev-1
panics and "last aligned RSDP in BIOS area".

**Upstream state and whether it already has the fork's changes.** Upstream is active
(above) and was restructured: a single crate `acpi` `"7.0.0-pre2"`, `edition = "2024"`,
`license = "MIT/Apache-2.0"` at the repository root with AML merged in (`src/aml/`
7,095 lines by K5 over `src/aml/*`: `mod.rs` 3,750, `resource.rs` 1,153, `object.rs` 1,008, `namespace.rs`
693, `pci_routing.rs` 243, `op_region.rs` 78), tables under `src/sdt/` (bgrt, dmar,
facs, fadt, hpet, madt, mcfg, slit, spcr, srat), 44 files under `tests/`; the old
`rsdp` crate was removed on 2024-09-07 (`691252b`) and `rust-toolchain.toml` pins
`channel = "nightly"` [CODE c1-up-acpi@65c203d2]. Every fork change is already
upstream by message [CODE upstream log]: `SdtHeaderIterator` → `f5f6c96` 2024-03-13
longjin "Add `SdtHeaderIterator` to get all headers." (the same author upstreamed it;
upstream tip exposes `table_headers()` and `find_tables()`, `src/lib.rs:205,219`); the
squashed work → `b178f51`, `209d8e0`, `35f9fba`, `4390f04`, `20486f8`, `ca360cb`
(2024); public RSDP fields → `src/rsdp.rs` has `pub revision`, `pub rsdt_address`, `pub
xsdt_address`; the RSDP revision/checksum fix → `a4fbf7f` 2026-07-16 "Fix handling of
RSDP revisions and introduce `AcpiQuirks` to alter behaviour" and `415e577` 2026-07-16
"Match Linux's behaviour when validating XSDP checksums", both carrying
"Co-authored-by: Donjuanplatinum <donplat@barrensea.org>" — the author of the fork's
#5 two days later. Upstream's README no longer calls the interpreter "far from
feature-complete": it says the crate provides "a dynamic interpreter for AML" [DOC
c1-up-acpi/README.md]; the completeness of that interpreter was not measured here.

**Consumption inside DragonOS (cross-reference, read-only).** `kernel/Cargo.toml:48-49`
pins `acpi` and `aml` to `git = "https://git.mirrors.dragonos.org.cn/DragonOS-Community/acpi-rs.git",
rev = "1bbdc9767ac72725fa7bdbc53260b5b6baa2bce1"` [CODE repos/dragonos@cf2dd5db].

**Verdict: USE THE UPSTREAM (rust-osdev/acpi: `acpi` 7.0.0-pre2, or 6.1.1 with one
back-port).** The fork is a 2023-10 snapshot of the old three-crate layout that is 293
commits behind; each of its changes is in upstream in equivalent or better form. The
release choice needs care [MEASURED `git merge-base --is-ancestor` against the publish
commits in c1-acpi-rs]: the RSDP revision/checksum fix (`a4fbf7f`, `415e577`) is NOT in
stable 6.1.1 ("Publish `acpi v6.1.1`" = `4deb78d`, 2026-03-08) and IS in 7.0.0-pre1
(`ad7fb09`, 2026-10-23) and pre2 (`fe99341`, 2026-11-15); 123 commits separate the two
publish commits. 6.1.1 already has the single-crate layout, `edition = "2024"` and
`license = "MIT/Apache-2.0"`. So: take 7.0.0-pre2 (or master) if a pre-release with
breaking API changes ("will require a major version bump", `a4fbf7f` message) and
upstream's pinned nightly toolchain are acceptable — it is the only release with the
Linux-aligned RSDP handling, which decides whether the XSDT or the RSDT is trusted on
real firmware; otherwise take 6.1.1 and back-port those two commits (60+21 and 12+15 lines by their
`git show --stat`: `src/lib.rs` and `src/rsdp.rs`). Serves need (3).

### D4 — DragonOS-Community/xarray

**Identity.** GitHub fork: page says "forked from asterinas/xarray", About "An XArray
struct implemented by Rust." [DOC https://github.com/DragonOS-Community/xarray]. The
fork's manifest has no `repository` field: `name = "xarray"`, `version = "0.1.0"` [CODE
c1-xarray/Cargo.toml@5113ad0]. The published crate `xarray` belongs to the upstream:
`"repository": "https://github.com/asterinas/xarray"`, 2 versions, `"0.1.1"`
2024-07-08 and `"0.1.0"` 2024-06-03, `"license": "MPL-2.0"` in the version record [API
https://crates.io/api/v1/crates/xarray and …/xarray/0.1.1]. The fork is not published.
No tags. The README never mentions DragonOS and still says `xarray = "0.1.0"`. The
upstream page is not marked as a fork itself (18 commits, 6 stars) [DOC
https://github.com/asterinas/xarray]; its first commits are by "Chen Chengjun
<cchen…@antgroup.com>" and "Ruihan Li", so asterinas/xarray appears to be the origin
of this code rather than a fork of a third repository [INFERRED from authorship; no
older repository was found].

**Self-description vs verified.** README: "`XArray` is an abstract data type functioning
like an expansive array of items where each item must be an 8-byte object, such as
`Arc<T>` or `Box<T>`… supporting multiple concurrent reads and exclusively allowing one
write operation at a time", with cursors, marking, generics and "Copy-on-Write (COW):
Efficient cloning of XArrays with shared structure until mutation"; "This crate is
developed in `no_std` environment" [DOC c1-xarray/README.md]. Verified in code: `pub
struct XArray<I, M = NoneMark>` (`src/xarray.rs:63`), `BITS_PER_LAYER = 6`,
`SLOT_SIZE = 64`, `MAX_HEIGHT = 64 / 6 + 1` (`src/xarray.rs:10-13`), `#![no_std]`
(`src/lib.rs:1`). [INFERRED] It is an idiomatic-Rust reimplementation of Linux's XArray
design (radix tree with marks and multi-index entries), not a line-by-line port of
`lib/xarray.c`; no Linux copyright or GPL notice appears anywhere in the tree.

**Licence.** NEITHER the fork NOR the upstream repository contains a licence: no
LICENCE/COPYING file (`git ls-files` lists 13 files in each), no `license` key in either
`Cargo.toml`, and the README's "## License" section is an empty heading [CODE both
trees]. The only licence statement anywhere is the crates.io metadata `"license":
"MPL-2.0"` of version 0.1.1 [API]. GitHub's sidebar shows no licence for either page
[DOC]. Consequence: for the git trees there is no licence grant to rely on; the
MPL-2.0 grant is evidenced only for the published crate. MPL-2.0 is file-level
copyleft: usable inside a `MIT OR Apache-2.0` project only if these files stay under
MPL-2.0 and recipients are told how to get their source. An owner decision is needed.

**Size.** Fork: 2,519 lines of Rust in 9 files (K5), 1 crate; `src/test.rs` alone is
593 lines. Upstream: 2,437 lines in 9 files.

**Activity.** Fork: 20 commits (K1), first 2024-01-01, last 2026-02-24 (K2); 1 commit in
the last 12 months (K3); 4 author identities (K4): Chen Chengjun 10 (plus 2 commits as
GitHub identity `cchanging`), Ruihan Li 6, LoGin 2. Upstream asterinas/xarray: 18
commits, first 2024-01-01, LAST 2024-07-01 (K2); 0 commits in the last 12 months (K3);
3 identities (K4). Release: crates.io 0.1.1 (2024-07-08).

**Divergence from upstream.** K7 → `0 2`: 0 behind, 2 ahead. Merge-base
`1dad5d9b74aac30193bd242a97077b4c54933830` (2024-07-01, "Add the default mark type for
the public struct in this crate") IS the upstream HEAD, so no upstream merge was ever
possible or needed.

**What the fork changes.** K9 (upstream/main → HEAD): `4 files changed, 92
insertions(+), 8 deletions(-)`. `de93b57` 2024-09-25 "feat: Make XNode field `slots`
slab-friendly and cacheline-aligned (#1)" and `5113ad0` 2026-02-24 "refactor(entry):
simplify ty() method and remove unused import (#2)" [CODE `git diff upstream/main HEAD`]:
- `Cargo.toml`: `smallvec = "*"` → `"1.13.1"`; new optional feature `slab-friendly`
  (comment: "内存排布对slab分配器更友好，内存用量更低" — layout friendlier to a slab
  allocator, lower memory use). With it, `XNode::slots` becomes
  `alloc::boxed::Box<[XEntry<I>; SLOT_SIZE]>` built by `empty_slots()` instead of an
  inline array; i.e. the 64 × 8-byte slot array leaves the node struct. [INFERRED] The
  commit title's "cacheline-aligned" is not backed by any `#[repr(align)]` or
  `align` attribute in the diff.
- `src/entry.rs`: `XEntry::ty()` rewritten from `Option::then` + `unwrap` to a `match`
  that `panic!`s with the tag and raw value; two `type Ref<'a> = … where` lines
  reformatted.
- `src/test.rs`: 2 tests gated on `slab-friendly` (store/overwrite/remove over indices
  1..256; COW clone then overwrite).
- README not updated (the feature is undocumented).

**Upstream state and whether it already has the fork's changes.** Upstream is dormant
since 2024-07-01; it does not contain the fork's two commits (they post-date its HEAD).
Where the code lives on: Asterinas carries it in-tree as a workspace member
(`kernel/libs/xarray`, `xarray = { path = "kernel/libs/xarray" }` in the root
manifest; used by `kernel/core/src/vm/page_cache/vmo/`), with a dependency on `ostd`
and no `#![feature(…)]` lines left in its `lib.rs` [CODE repos/asterinas@8c3943b21,
read-only cross-reference] — i.e. the live copy is the one inside Asterinas, not the
dormant `asterinas/xarray` repository.

**Consumption inside DragonOS (cross-reference, read-only).** `kernel/crates/kdepends/Cargo.toml:13`:
`xarray = { git = "https://git.mirrors.dragonos.org.cn/DragonOS-Community/xarray", rev =
"5113ad0ea0", features = ["slab-friendly"] }` [CODE repos/dragonos@cf2dd5db].

**Verdict: USE THE UPSTREAM — never the fork — and only conditionally.** The fork adds
one small optional feature to a crate whose upstream has not moved since 2024-07; that
idea (heap-allocate the 512-byte slot array when node size matters) is ~20 lines to
re-create. The upstream candidates are crates.io `xarray` 0.1.1 (the only artefact with
an evidenced licence, MPL-2.0) or Asterinas' in-tree copy (maintained, but tied to
`ostd`). Conditions the owner must settle first: (a) MPL-2.0 file-level copyleft and
the absence of licence text in both git trees; (b) the published crate compiles only on
nightly — `#![feature(specialization)]`, `#![feature(strict_provenance)]`,
`#![feature(test)]` in `src/lib.rs` of both trees [CODE]; (c) dormancy: 2.4k lines,
last change 2024-07. If (a) or (b) is unacceptable, the verdict degrades to REFERENCE
ONLY for a small in-house implementation. Serves need (4).

### D5 — DragonOS-Community/libfuse

**Identity.** GitHub fork of the C project: page says "forked from libfuse/libfuse",
About "The reference implementation of the Linux FUSE (Filesystem in Userspace)
interface", 2,332 commits, 0 stars [DOC https://github.com/DragonOS-Community/libfuse].
It is NOT a Rust crate: no `Cargo.toml` in the tree (K6 = 0), build system is Meson
(`meson.build`, `meson_options.txt`), 152 tracked files. Upstream record: `"fork":
false`, `"created_at": "2015-12-19T20:27:34Z"`, `"pushed_at": "2026-11-27T12:54:36Z"`,
`"stargazers_count": 6189`, `"license": {"spdx_id": "NOASSERTION", "name": "Other"}`
[API https://api.github.com/repos/libfuse/libfuse]. Nothing is published on crates.io
from this repository (it is not Rust).

**Self-description vs verified.** README: "libfuse provides the reference implementation
for communicating with the FUSE kernel module… libfuse does not have any active,
regular contributors. The current maintainer continues to apply pull requests and makes
regular releases" [DOC c1-libfuse/README.md]. Verified: no tracked file mentions
DragonOS (`rg -i -l 'dragonos'` over the tree → 0 files); `meson.build` `version:
'3.19.0-rc0'` at the fork HEAD [CODE].

**Licence.** `LICENSE` file: "The following files may be used under the terms of the
GNU Lesser General Public License, version 2.1 ("LGPL"): All files in the include/
directory. All files in the lib/ directory. meson.build… All other files may be used
only under the terms of the GNU General Public License, version 2 ("GPL")." [CODE
c1-libfuse/LICENSE]. Files that differ from the rest [CODE]: `include/fuse_kernel.h`
line 1 `/* SPDX-License-Identifier: ((GPL-2.0 WITH Linux-syscall-note) OR BSD-2-Clause)
*/` — "This file defines the kernel interface of FUSE… This -- and only this -- header
file may also be distributed under the terms of the BSD Licence" (this is the wire
protocol definition); `lib/usdt.h` `// SPDX-License-Identifier: BSD-2-Clause`
("Copied from https://github.com/libbpf/usdt/"); `lib/util.c`, `lib/util.h` carry no
licence line (covered by the repository rule → LGPL-2.1). GPL-2.0 and LGPL-2.1 are
not compatible with `MIT OR Apache-2.0` for code reuse; the BSD-2-Clause option on
`fuse_kernel.h` is.

**Size.** 0 lines of Rust. 30,342 lines of `.c` + 8,071 lines of `.h` (K12), 17,460 of
them under `lib/`. Upstream tip (depth-500 tree): 43,797 `.c` + 9,890 `.h` in 349
files.

**Activity.** Fork: 2,332 commits (K1), first 2001-10-23 (`bc22e7be`, "Imported
sources", Miklos Szeredi), last 2026-02-11 (`ecfb2041`, a dependabot commit
"build(deps): bump github/codeql-action from 4.32.1 to 4.32.2"); 41 commits in the last
12 months (K3), 255 author identities (K4) — every one of them an upstream commit
(0 authored by a dragonos.org address). Upstream: 2,898 commits, 281 authors, last
commit 2026-11-27, 607 commits in the last 12 months (602 non-merge) by 50 authors
(K1-K4 on `upstream/master`). Releases [DOC https://github.com/libfuse/libfuse/releases]:
"fuse-3.18.3" marked Latest ("08 Sep"), "fuse-3.18.2" ("18 Mar"), "fuse-3.18.1" ("20
Dec"), "fuse-3.18.0" ("19 Dec"), "fuse-3.17.4" ("19 Aug") — the page shows no years;
[INFERRED] 3.18.3 = 2026-09-08 and 3.18.2 = 2026-03-18 from ordering and the research
date. Tags fetched into the clone stop at `fuse-3.16.2` (2023-10-10) because tags were
only fetched at the initial depth (K11) — not re-fetched.

**Divergence from upstream.** At depth 500 NO merge-base was reachable (both sides cut;
K7 gave `545 536`, i.e. the whole fork history counted as "ahead"). After deepening the
upstream fetch (1500, then 4000) K7 → `566 0`: 0 ahead, 566 behind, exact; the
merge-base is the fork's own HEAD `ecfb2041…` and `git merge-base --is-ancestor HEAD
upstream/master` → yes. The fork is an unmodified snapshot of upstream master as of
2026-02-11. It has never "merged" upstream because it has nothing of its own to merge
into.

**What the fork changes.** Nothing: 0 own commits, 0 own authors, no DragonOS text in
the tree.

**Upstream state.** Active by the numbers (607 commits in 12 months, release 3.18.3,
master at 3.19.0-rc0 with `lib/fuse_uring.c` in the tree), maintenance-driven by its own
account [DOC README "Development Status"]. Everything the fork has is upstream.

**Consumption inside DragonOS (cross-reference, read-only).** `user/apps/fuse3_demo/Makefile:16-18`:
`LIBFUSE_VERSION ?= 3.18.1`, `LIBFUSE_URL ?= https://cnb.cool/DragonOS-Community/libfuse/-/git/archive/$(LIBFUSE_NAME).tar.gz`
— the mirror exists to serve release tarballs from a China-hosted mirror (cnb.cool) and
DragonOS builds libfuse statically with a `x86_64-linux-musl-` toolchain for its
user-space demo [CODE repos/dragonos@cf2dd5db]. DragonOS's actual FUSE work is in the
kernel repository, not here: `kernel/src/filesystem/fuse/` (25 files, 22,262 lines of
Rust by K5 over `kernel/src/filesystem/fuse/*`; `FUSE_KERNEL_VERSION = 7`,
`FUSE_KERNEL_MINOR_VERSION = 39` in `protocol.rs:9-10`; a `virtiofs/` subdirectory with
`dax.rs`), documented as "Align with Linux FUSE semantics (referencing Linux 6.6
semantics)" [DOC repos/dragonos/docs/kernel/filesystem/fuse.md]. That repository's
top-level LICENSE is GNU GPL version 2 [CODE repos/dragonos/LICENSE] — reference only.

**Verdict: SKIP.** The fork is a byte-for-byte snapshot of a C library that Soliton
cannot take (wrong language, LGPL-2.1/GPL-2.0) and that adds nothing. It serves none of
the six needs. For need (5) the useful artefacts are elsewhere and were only located,
not assessed: upstream `include/fuse_kernel.h` as the protocol definition (BSD-2-Clause
option); DragonOS's kernel-side FUSE as evidence that a non-Linux kernel can serve the
Linux FUSE protocol from Rust (GPL-2.0 → reading reference); and Rust implementations on
crates.io — `fuser` ("0.19.0", 2026-11-20, repository `https://github.com/cberner/fuser`,
20 versions) [API https://crates.io/api/v1/crates/fuser] — which is the kind of
"FUSE-compatible protocol library" the Soliton plan mentions, but outside this
assignment.

### D6 — DragonOS-Community/DADK

**Identity.** Original DragonOS project, not a fork: the page shows no "forked from"
line, "Public", About "DragonOS Application Development Kit" [DOC
https://github.com/DragonOS-Community/DADK]. Crate manifests name it: `dadk` 0.6.1,
`repository = "https://github.com/DragonOS-Community/DADK.git"` [CODE
c1-dadk/dadk/Cargo.toml]. Published on crates.io as `dadk` but stale: latest published
`0.4.0` (2025-05-11), then 0.3.0 2025-04-11, 0.2.0 2024-11-26; 16 versions; 21,048
downloads [API https://crates.io/api/v1/crates/dadk] — versions 0.5.0, 0.5.1, 0.6.0,
0.6.1 exist as tags/releases but were not published. The README says to install from
git: `cargo install --git https://github.com/DragonOS-Community/DADK.git` [DOC].

**Self-description vs verified.** README (Chinese): "DADK是一个用于开发DragonOS应用的工具包" with
four listed jobs — manage compile and install of DragonOS applications, manage the
DragonOS rootfs image ("支持 ext4、Docker base 导入、base 变更自动重建"), profile the
DragonOS kernel, manage image builds and VM runs [DOC c1-dadk/README.md]. The docs
make the model concrete: an application is a C file plus a Makefile cross-compiled
with `CROSS_COMPILE=x86_64-linux-musl-` (`-static`), the build command is `make
install`, the result goes to `in-dragonos-path = "/bin"`, and DADK "解析配置文件，生成DADK任务列表 →
拓扑排序 → 收集环境变量 → 执行任务 → 拷贝到`bin/sysroot`目录下" [DOC
c1-dadk/docs/user-manual/quickstart.md, …/user-prog-build.md]. Verified: the
workspace is four host-side crates with `anyhow`, `clap`, `rayon`, `inferno`,
`reqwest`, `zip`; `docker` is on 32 lines of `dadk/src`, `qemu` on 91 lines of
`dadk-config/src` (`rg -c -i --no-filename <word> | awk '{s+=$1} END {print s}'`); `rust-toolchain.toml` pins `nightly-2025-08-10` [CODE]. So "ADK"
here means a build orchestrator and image/VM tool, not a library SDK.

**Licence.** `LICENSE` is the GNU GPL version 2 text (339 lines) [CODE]; every package
declares `license = "GPL-2.0-only"` (`dadk`, `dadk-config`, `dadk-user`, `test_base`)
[CODE]; README: "DADK is licensed under the GPLv2 License"; GitHub sidebar "GPL-2.0
license" [DOC]. Files that differ from the rest [CODE]: `dadk-config/src/utils.rs:1`
`// SPDX-License-Identifier: MPL-2.0`; `dadk-config/src/boot/hypervisor/qemu.rs:3`
"The file is partitially taken from asterinas osdk, and is Licensed under both GPL-2.0
and MPL-2.0."; `dadk-user/src/utils/lazy_init.rs` carries a GPLv2 "or (at your option)
any later version" notice while the manifest says GPL-2.0-only. Not compatible with
`MIT OR Apache-2.0`.

**Size.** 10,038 lines of Rust in 65 files (K5): `dadk-user` 4,483, `dadk-config`
3,056, `dadk` 2,285, `test_base` 213 (K5 restricted per crate). 4 crates (K6).

**Activity.** 93 commits (K1; 90 non-merge, 3 merges), first 2023-04-19, last 2026-02-10
(K2); 2 commits in the last 12 months, both on 2026-02-10 (`36d6208` "feat(rootfs):
支持 ext4 文件系统及 Docker 基础镜像导入 (#122)", `3c2246f` "Fix task log parsing error
handling and bump to v0.6.1 (#123)") (K3); 11 author identities by e-mail (K4) —
[INFERRED] six people (the maintainer under three addresses, Jomo under two, Chiichen
under three, 裕依, sun5etop, linfeng) plus dependabot. Last release v0.6.1, tag and
GitHub release 2026-02-10, marked Latest; 18 tags (K11) [DOC
https://github.com/DragonOS-Community/DADK/releases]. A second copy lives inside the
kernel repository as `tools/dadk` (same workspace layout) [CODE repos/dragonos].

**Divergence / what it changes.** Not applicable: no upstream.

**Verdict: SKIP (REFERENCE ONLY at most).** Need (6) applies only to a kit that does not
presuppose a Linux ABI; DADK presumes one at every layer — musl-cross-compiled static
binaries, a `/bin` sysroot, ext4/Docker base images, QEMU, a Linux host — and it is a
GPL-2.0-only host tool rather than a library. Nothing in it is takeable for Soliton.
The one transferable idea is small and generic: a declarative per-app manifest
(`name`, `version`, `target-arch`, `[task-source]`, `[build]`, `[install]`) plus
topological ordering of build tasks — worth a look as a design, not as code.

## 3. Cross-cutting observations

1. **No fork carries a change that Soliton should take as code and upstream lacks.**
   D3: all four fork ideas are upstream in equivalent form (one was upstreamed by the
   same author; the last fix landed upstream two days earlier with the same
   co-author). D4: one optional 20-line feature. D5: nothing. D1 and D2 do have real
   unique work, but it sits on bases that are 301 and 394 commits old respectively, and
   it is written for DragonOS's integration model. [INFERRED from the diffs in §2]
2. **The two forks with substance differ in portability.** D2's unique queue work is
   small (~300 lines with tests), self-contained and named after well-known virtqueue
   protocols → cheap to re-implement on 0.13.0. D1's is +16,084/−782 lines across 65
   files that invert ownership (buffers owned by the integration, dispatch by explicit
   next hop, hooks) → a redesign to port, not a cherry-pick; 6,087 of the 16,084 added
   lines (37.8%) are test files (ipv4 tests +2,627, ipv6 tests +1,390, owned_buffers
   +523, tcp_listener +555, tcp_transport +425, sixlowpan tests +313, tests/mod +254)
   [MEASURED `git diff --numstat`].
3. **The forks do not track upstream.** D1 never merged upstream; D2 merged once, 6 days
   after its first own commit (2024-04-23 → 2024-04-29), and never in the 31 months since; D3 never merged, and absorbed
   upstream work once by squash without ancestry (so ancestry counts understate shared
   content). All own commits across D1-D4 come from one DragonOS maintainer (D1: 63/63,
   D2: 10/10, D3: 5/5, D4: 2/2; D3 has one second contributor), many on branches named
   `codex/issue-2233-…` [CODE]. Upstreams moved on without them: smoltcp 0.14.0,
   virtio-drivers 0.13.0, acpi 7.0.0-pre2.
4. **The companions are not the whole story of what DragonOS runs.** The kernel vendors
   smoltcp and virtio-drivers in-tree at the fork HEADs, and says so in the first lines
   of the vendored manifests; the vendored virtio-drivers carries "Local extensions:
   fallible coherent DMA; avoid inflated modern ring orders" that are in neither the
   companion repository nor upstream [CODE repos/dragonos]. Anyone using DragonOS as a
   reference must read the kernel tree, not only these repositories.
5. **None of the forks is published on crates.io.** All keep the upstream crate names and
   `repository` fields and stale version numbers (`smoltcp` 0.12.0, `virtio-drivers`
   0.7.2, `acpi` 5.0.0, `xarray` 0.1.0) and are consumed by git `rev` pins or
   vendoring. The only DragonOS-published crate among the six is `dadk`, and crates.io
   is four releases behind the repository.
6. **Licences versus `MIT OR Apache-2.0`.** D1 0BSD, D2 MIT, D3 MIT/Apache-2.0:
   compatible, with licence files byte-identical to upstream and no divergent
   per-file licence in any `.rs` file. D4: no licence text in either git tree; MPL-2.0
   only in crates.io metadata → file-level copyleft plus an evidentiary gap. D5:
   LGPL-2.1/GPL-2.0 C code, except `fuse_kernel.h` (BSD-2-Clause OR
   GPL-2.0-with-syscall-note) and `lib/usdt.h` (BSD-2-Clause). D6: GPL-2.0-only with
   one MPL-2.0 SPDX line and one "or later" notice.
7. **What is missing on the fork side is what Soliton needs.** For need (2), the
   virtio-drivers 0.13.0 release has the RNG, Sound and 9P drivers, the x86_64
   port-I/O transport and `OwningQueue`; RTC, `VIRTIO_F_ACCESS_PLATFORM` and virgl GPU
   support are on master only (74 commits past the tag); the fork has none of them
   [MEASURED at the tag: `git ls-tree -r --name-only 0.13.0`, `git show
   0.13.0:README.md`]. For need (1), the smoltcp 0.14.0 release has SLAAC
   (`src/iface/slaac.rs`), the `netsim` tests and an `iface` fuzz target; the fork has
   none [MEASURED `git ls-tree -r --name-only v0.14.0`]. For need (3), the RSDP
   revision fix is only in the 7.0.0 pre-releases, not in stable 6.1.1.
8. **Toolchain floor of the recommended upstreams.** smoltcp 0.14.0: edition 2024,
   `rust-version = "1.91"`. virtio-drivers 0.13.0: edition 2024, toolchain `stable`.
   rust-osdev/acpi: edition 2024, toolchain `nightly` pinned. `xarray`: nightly only
   (`specialization`, `strict_provenance`, `test` features). [CODE manifests and
   `rust-toolchain.toml`]

## 4. Not verified

- Whether the D1 or D2 fork changes were ever offered upstream as pull requests (no
  issue/PR search: the API budget was spent on repository metadata). "Not in upstream"
  rests on commit-message search (K10) and public-item name comparison, not on a
  diff of commit bodies: an upstream feature with a different name would be missed.
- Build or test status of any repository, and whether the forks compile: nothing was
  built or run, by rule. The claimed semantics of the D1 and D2 additions are taken
  from their doc comments and messages, not from behaviour.
- D4: whether the crates.io `xarray` 0.1.1 package differs from `asterinas/xarray` HEAD
  (the git manifest says 0.1.0, the published version is 0.1.1) and whether the package
  ships a licence file; whether a licence text exists anywhere for the git trees
  (none found); whether the Asterinas in-tree copy builds on stable (only the absence of
  `#![feature]` lines in its `lib.rs` was checked); the origin of the code before
  asterinas/xarray.
- D5: the years of the libfuse release dates (the releases page shows none) and the
  date of fuse-3.18.3 beyond inference; tags newer than fuse-3.16.2 were not fetched.
  The DragonOS kernel-side FUSE code was located and counted, not reviewed. `fuser` was
  located on crates.io, not assessed.
- D3: the completeness of upstream's AML interpreter (Soliton's known gap) was not
  measured; only its size and test-file count are reported. Whether `rust-toolchain.toml`
  already pinned nightly at the 6.1.1 publish commit was not read (checked at master
  HEAD only). Upstream tags: the acpi clone holds no tags (release points were located
  by "Publish" commit messages instead).
- D2: whether `DragonOS-Community/virtio-drivers` began as a GitHub fork that was later
  detached or as a fresh push of the upstream history (the API says `fork: false`;
  shared commit objects say the history is upstream's).
- D6: the identity of the person behind each e-mail alias is inferred from names.
- Total counts of PRs and issues, CI configuration health, and stars beyond the pages
  quoted. Repository "created_at" dates are GitHub metadata, not first-commit dates
  (first-commit dates come from the clones).

## 5. Sources

Clones (all under /var/tmp/os-research/repos/, read-only):
- `c1-smoltcp` @ `51cf0f2a10503dcf5be6438a387b8116d8173b67` (fork) and `upstream/main` @
  `7de37764f793ad70c44096d746f9f8715496709b`; merge-base `d2d647090d544b1e7c142571da9d55f7280f664b`;
  fork-only commits `861e605`…`51cf0f2`; `c1-up-smoltcp` @ `7de37764`.
- `c1-virtio-drivers` @ `82d783c935084a67c2e0a3bead0266a66aed80fd` (fork) and
  `upstream/master` @ `4d3200fd073b11591b27cfcf92fcfc1ab4824d5d`; merge-base
  `2f12110205f0a53a7854bcc437d35e70dbdee55c`; fork-only `448a781`, `3a21116`, `85be8db`,
  `f91c807`, `415ab38`, `755e305`, `6dbe8d3`, `3ac8163`, `89f6a40`, `82d783c`; upstream
  `191d9b8`, `442c6e0`, `74a48b0`, `f1f215f`; `c1-up-virtio-drivers` @ `4d3200f`.
- `c1-acpi-rs` @ `1bbdc9767ac72725fa7bdbc53260b5b6baa2bce1` (fork) and `upstream/main` @
  `65c203d2557625b3d940368f9909190dad1917c6`; merge-base `baf55fe8a0530f8c84f9040d1f940ae3a0a7d993`;
  fork-only `77fed54`, `fb69243`, `bb8cd15`, `282df2a`, `1bbdc97`; upstream `f5f6c96`,
  `b178f51`, `209d8e0`, `35f9fba`, `4390f04`, `20486f8`, `ca360cb`, `691252b`, `a4fbf7f`,
  `415e577`; `c1-up-acpi` @ `65c203d2`.
- `c1-xarray` @ `5113ad0ea01e92a24e4017d4abe3ac10e9262afb` (fork; own commits `de93b57`,
  `5113ad0`) and `upstream/main` = merge-base `1dad5d9b74aac30193bd242a97077b4c54933830`;
  `c1-up-xarray` @ `1dad5d9b`.
- `c1-libfuse` @ `ecfb20412081b54814bf8f0fb059ec5c24633c17` (fork) and `upstream/master` @
  `a007dfb1f8b1545b2b6501e59e39fd30889f1cba`; merge-base = fork HEAD; `c1-up-libfuse` @ `a007dfb1`.
- `c1-dadk` @ `3c2246f2bb91ba9585652db99b11b8df74e07d8d`.
- Cross-references (other researchers' clones, read-only): `/var/tmp/os-research/repos/dragonos`
  @ `cf2dd5db` — `kernel/crates/smoltcp/Cargo.toml`, `kernel/crates/virtio-drivers/Cargo.toml`,
  `kernel/Cargo.toml`, `kernel/crates/kdepends/Cargo.toml`, `user/apps/fuse3_demo/Makefile`,
  `kernel/src/filesystem/fuse/protocol.rs`, `docs/kernel/filesystem/fuse.md`, `tools/dadk`,
  `LICENSE`; `/var/tmp/os-research/repos/asterinas` @ `8c3943b21` — `Cargo.toml`,
  `kernel/libs/xarray/`, `kernel/core/Cargo.toml`.

Repository pages:
- https://github.com/DragonOS-Community/smoltcp
- https://github.com/DragonOS-Community/virtio-drivers
- https://github.com/DragonOS-Community/acpi-rs
- https://github.com/DragonOS-Community/xarray
- https://github.com/DragonOS-Community/libfuse
- https://github.com/DragonOS-Community/DADK and https://github.com/DragonOS-Community/DADK/releases
- https://github.com/asterinas/xarray
- https://github.com/smoltcp-rs/smoltcp/releases
- https://github.com/rcore-os/virtio-drivers/releases
- https://github.com/libfuse/libfuse/releases

GitHub REST API (4 calls, the whole budget):
- https://api.github.com/repos/smoltcp-rs/smoltcp
- https://api.github.com/repos/DragonOS-Community/smoltcp
- https://api.github.com/repos/DragonOS-Community/virtio-drivers
- https://api.github.com/repos/libfuse/libfuse

crates.io API:
- https://crates.io/api/v1/crates/smoltcp
- https://crates.io/api/v1/crates/virtio-drivers
- https://crates.io/api/v1/crates/acpi
- https://crates.io/api/v1/crates/aml
- https://crates.io/api/v1/crates/rsdp
- https://crates.io/api/v1/crates/xarray and https://crates.io/api/v1/crates/xarray/0.1.1
- https://crates.io/api/v1/crates/dadk
- https://crates.io/api/v1/crates/fuser
