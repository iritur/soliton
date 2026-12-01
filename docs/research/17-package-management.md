# 17 — Package management: Redox `pkgar` versus AerynOS `moss`/`boulder`, and what best-in-class means

| | |
|---|---|
| Status | v1 (2026-12-01); decision in [`../plan/18-decisions.md`](../plan/18-decisions.md) ADR-023 |
| Question | the owner asked (2026-12-01): "Analyze package management system like `pkgar` from Redox or `moss and boulder` from Aeryn OS. Take the best solutions and make the best-in-class." |
| Method | primary-source code audit of both candidates at pinned commits, plus reference systems (`apk-tools` v3, `resolvo`, `pubgrub`, `libsolv`, OSTree/`composefs`, Nix, F's generations); nothing was built or run; static analysis only |
| Sources | full notes with per-claim citations: [`17-notes-package-management.md`](17-notes-package-management.md); repositories shallow-cloned 2026-12-01 under `/var/tmp/os-research/repos/` |

---

## 1. The verdict in one paragraph

Neither candidate is reusable as code; both are reusable as a set of lessons, and each fails
in a way the other does not. **Redox `pkgar` (MIT)** has the right trust primitives — Ed25519
over a compact header that commits to a BLAKE3 entry table, a split `.pkgar_head`/`.pkgar_data`
layout that enables HTTP-Range deltas — but its surrounding system is not shippable: fixed
255-byte paths, `FILE`/`SYMLINK`-only entries, LZMA2-only compression, a commit that renames
files one by one with zero `fsync`, unsigned repository metadata, an unversioned dependency
loop that panics on cycles, and no store, GC or triggers. **AerynOS `moss`/`boulder`/`stone`
(MPL-2.0)** has the right architecture — separated typed payloads, an in-memory VFS that
resolves conflicts before touching disk, two-scope declarative triggers, a clean 680-line
rootless build container — but `.stone` v1 carries **no cryptographic signature anywhere**,
keys its content-addressed store with **non-cryptographic `xxh3_128`**, has no version
constraints in its dependency model, and its own published benchmark shows the
hardlink-blit activation model costs **5.6–8.3 s hot-cache / 11.9–74.0 s cold-cache** to
install one tiny package (`nano`, 231,613–231,707 entries re-blitted), while RedoxFS — the
file system Soliton actually ships — has neither `FICLONE` nor `RENAME_EXCHANGE` to even run
that design. The best-in-class answer takes the *verification-first split format* from
`pkgar`, the *typed payload separation and trigger scoping* from `stone`, the *signed
binary index and virtual-provides model* from Alpine's ADB, the *zero-blit immutable
generation view* from `composefs`, and F's closed generation trees — and builds the
`~5–8k` lines that bind them (`sol-pkg` + `sol-forge`, ADR-023).

---

## 2. What was examined

All repositories verified from source at pinned commits (full hashes and dates in the notes):

| Subject | Upstream | Commit | Date | Licence | Size |
|---|---|---|---|---|---|
| AerynOS tooling | `AerynOS/os-tools` (`stone`, `moss`, `boulder`) | `6f8b44618c` | 2026-11-26 | MPL-2.0 | 35,014 lines Rust |
| Redox packaging (unified) | `redox-os/pkgutils` (`pkg`, `pkgar` 0.3.3) | `1d2e4b6985` | 2026-11-27 | MIT | 9,100 lines Rust |
| Redox packaging (standalone) | `redox-os/pkgar` | `8d06c088b5` | 2026-11-17 | MIT | 4,114 lines Rust |
| Redox build system | `redox-os/cookbook` | `8893281191` | 2025-11-20 | MIT | 5,157 lines Rust |
| Solvers | `prefix-dev/resolvo` 0.12.2; `pubgrub-rs/pubgrub` 0.4.0 | `f8a5147b1d`, `65355b4a11` | 2026-10 | BSD-3-Clause; MPL-2.0 | 11,304; 5,484 lines Rust |
| Alpine | `apk-tools` 3.0.10 | `c75b22c4de` | 2026-11-28 | **GPL-2.0-only** | 28,909 lines C |
| Soliton's root FS | `redox-os/redoxfs` | `c2d3d048a3` | 2026-11-28 | MIT | 12,454 lines Rust |
| Generations | F (`iritur/f`) `generation` + `blob` | `773b4f4ef1` | 2026-10-04 | Apache-2.0 OR MIT | 1,578 + 4,251 lines Rust |

Nothing was compiled or benchmarked; every claim below is code-read or quoted from the
projects' own documents.

---

## 3. Redox `pkgar` / `pkgutils` / `cookbook`

**The format core is sound and worth keeping as a design reference.** A 136-byte
`#[repr(packed, C)]` header — 64-byte Ed25519 signature, 32-byte public key, 32-byte BLAKE3
over the entry table, count, flags — verified first, before any data is touched; the entry
table is 308-byte fixed records (`blake3`, `offset`, `size`, `mode`, path). The split into
`<pkg>.pkgar_head` (header + entries) and `.pkgar_data` lets an installer verify everything
about *what* will be installed before fetching *any* of it, and `pkgar-repo` implements
HTTP `Range` fetching of individual entries `[CODE pkg-redox-pkgutils:pkgar-core/src/header.rs; entry.rs; pkgar-repo/src/reader.rs]`.

**The system around it fails Soliton's requirements** (each confirmed in source):

1. **No solver.** `Package.depends` is `Vec<PackageName>` — bare names, no version ranges,
   no provides, no conflicts. Resolution is a loop capped at `recursion = 100` that calls
   `panic!("Dependencies recursion exhausted")` on cycles
   `[CODE pkg-redox-pkgutils:pkg-lib/src/package_state.rs:113–194]`.
2. **Non-atomic commit.** `Transaction::commit()` writes temp files beside live ones and
   renames/removes them one by one — no generation, no `fsync`, and `packages.toml` is
   rewritten non-atomically *after* the renames; the file-lock TODO is still open
   `[CODE pkg-redox-pkgutils:pkgar/src/transaction.rs:51–61, 556–580; pkg-lib/src/backend/pkgar_backend/mod.rs:47]`. A power cut mid-commit tears the live system — a direct
   violation of `R-STOR-2`.
3. **Unsigned repository metadata.** `repo.toml` and per-package `<pkg>.toml` — which carry
   `depends` and `blake3` — are plain unsigned TOML, so a compromised mirror can strip
   dependencies or serve stale signed archives without breaking any signature
   `[CODE pkg-redox-pkgutils:pkg-lib/src/package.rs:24–87]`.
4. **Deltas exist at the format level but not the client.** `diff_package()` skips unchanged
   BLAKE3 entries, but `PkgarBackend::upgrade()` downloads the **entire** `.pkgar` before
   diffing locally `[CODE pkg-redox-pkgutils:pkg-lib/src/backend/pkgar_backend/mod.rs:327–347]`.
5. **Weak entry model.** 255-byte fixed paths, `FILE`/`SYMLINK` only (no directories, uid/gid,
   xattrs, hardlinks), and LZMA2-only compression (per-entry decompression works, but LZMA2
   decodes several times slower than Zstd and loses cross-file dictionaries)
   `[CODE pkg-redox-pkgutils:pkgar-core/src/flags.rs; pkgar/src/ext.rs]`.
6. **No store, no GC, no triggers.** Files unpack straight into `/`; nothing is
   content-addressed across packages.
7. **`cookbook` builds unisolated.** Recipes are TOML (good), but builds run `bash -e`
   directly on the host with mtime-based cache invalidation and an explicit
   `//TODO: rebuild on recipe changes`
   `[CODE pkg-redox-cookbook:src/cook/cook_build.rs:206–267, 330–370]`.

The earlier `20-reuse-map.md` entry ("`pkgar` … signed, delta-updatable packages … needs a
repository format") understated this; ADR-023 records the correction — keep the
verification-first split design, drop the code.

---

## 4. AerynOS `stone` / `moss` / `boulder`

**The architecture is the strongest of the two candidates.** `.stone` separates typed
payloads — `Meta` (TLV records: name, version, SPDX licence, typed `Depends`/`Provides`/
`Conflicts`), `Content` (one Zstd-compressed megablob of all unique files), `Index` (jump
table from CAS hash to byte range), `Layout` (filesystem topology decoupled from content:
full uid/gid/mode, dirs, symlinks, device nodes, arbitrary UTF-8 paths) — and `crates/vfs`
composes all layouts in memory first, resolving symlink-to-directory redirects and detecting
cross-package path conflicts before disk is touched. Triggers are declarative and
**two-scoped**: `tx.d` triggers run *before* activation inside a network-isolated container
with read-only `/etc`, `sys.d` triggers run after
`[CODE pkg-aerynos-os-tools:crates/stone/src/payload.rs; crates/vfs/src/tree/builder.rs; moss/src/client/postblit.rs]`.
`crates/container` (680 lines) is a clean rootless Linux-namespace sandbox
(`CLONE_NEWUSER|NEWNS|NEWPID|NEWIPC|NEWUTS` + `CLONE_NEWNET` when networking is off +
`pivot_root`) that `boulder` uses to give builds an ephemeral rootfs populated from the
local CAS `[CODE pkg-aerynos-os-tools:crates/container/src/lib.rs:124–145; boulder/src/build/root.rs]`.

**Four findings disqualify it as the base for Soliton:**

1. **No signatures, non-cryptographic store keys.** There is no Ed25519/RSA/ECDSA/minisign
   path anywhere in `stone` or `moss` — trust rests on HTTPS plus a SHA-256 check against a
   `PackageHash` recorded in an *unsigned* `stone.index`. The CAS asset keys, payload
   checksums, and `Index`/`Layout` digests are `xxh3_128`/`xxh3_64` — excellent hashes for
   speed, but not collision-resistant, so a malicious package could craft colliding store
   assets `[CODE pkg-aerynos-os-tools:crates/stone/src/payload/index.rs:23; read/digest.rs:6; moss/src/client/verify.rs:83]`. This is incompatible with `R-SEC-1`.
2. **Activation is a 230k-entry blit.** `moss` materializes the whole `/usr` (reflink →
   hardlink → copy per entry), runs triggers, then swaps with Linux
   `renameat2(RENAME_EXCHANGE)`. The project's own benchmark (i7-6700K, SATA SSD): installing
   the single cached package `nano 8.3-33` costs **5.58–8.27 s** hot cache and **11.85–12.01 s
   (XFS), 62.60–63.34 s (ext4), 73.20–73.98 s (F2FS)** cold, re-blitting ~231,700 entries each
   time `[DOC pkg-aerynos-os-tools:moss-filesystem-performance.md]`. Activation cost is
   O(|all files|) when it should be O(|changed packages|).
3. **No version constraints.** `moss/src/dependency.rs` states it outright: the dependency
   format "does not allow expressing relationship constraints … more expressive dependency
   types will be introduced in the next major stone format"; resolution is a greedy BFS
   picking the first candidate `[CODE pkg-aerynos-os-tools:moss/src/dependency.rs:18–21; moss/src/registry/transaction.rs:89–192]`. This cannot express `R-MOD-4`'s
   versioned interfaces.
4. **Linux-only primitives and YAML recipes.** `FICLONE` + `RENAME_EXCHANGE` do not exist in
   RedoxFS (`src/clone.rs` is a whole-disk copier; `rename_node` overwrites rather than
   exchanges `[CODE b1-redoxfs:src/clone.rs; src/transaction.rs:1452–1489]`), and `boulder`'s
   recipes are YAML — forbidden by ADR-022.

`boulder`'s reproducibility posture is genuinely good (git tags resolved to pinned commits,
`SOURCE_DATE_EPOCH`, mtime restoration after ELF stripping) but concedes non-bit-exact
manifests and relies on writable shared build caches — clean-room, not hermetic
`[CODE pkg-aerynos-os-tools:boulder/src/package/emit.rs:161–183; INFERRED]`.

---

## 5. The reference systems, in one table each

**Activation models** — the decisive architectural choice:

| Model | Systems | Activation cost | Verdict for Soliton |
|---|---|---|---|
| in-place mutation | `pkgar`/`pkg`, `apk` (classic), dpkg/rpm | fast per package; torn tree on power cut | fails `R-STOR-2` |
| CAS + full-tree blit | `moss`, classic OSTree | O(all files): measured 6–74 s per transaction | rejected — measured, not asserted (P1) |
| **CAS + immutable generation view** | `composefs` (+fs-verity), F `A34`–`A36` | O(1) pointer flip + O(Δ components) restarts | **chosen** — and natural on Soliton, where the storage domain *is* the tree server |

**Solvers:**

| Solver | Licence | Virtual provides / unions | Conditional deps | Verdict |
|---|---|---|---|---|
| `resolvo` 0.12.2 | BSD-3-Clause | first-class (`Requirement::Union`) | first-class (`with_condition`) | **take** |
| `pubgrub` 0.4.0 | MPL-2.0 | emulated via synthetic packages | none native | fallback |
| `libsolv` | BSD-3-Clause | full | full | reject (C, ~50k lines) |
| `apk` v3 solver | **GPL-2.0-only** | full, with `provider_priority` | `install_if` | reject code; adopt concepts |
| `moss` BFS | MPL-2.0 | none | none | reject |
| `pkg` loop | MIT | none | none | reject |

**Formats:** `pkgar` (Ed25519 + BLAKE3, split head/data, per-entry LZMA2), `.stone` (typed
payloads, one Zstd megablob, `xxh3` digests, unsigned), ADB (typed zero-copy blocks with a
`SIG` block immediately after the metadata block — signed packages *and* signed indexes in
one framing), Nix (input-closed pure builds, GC roots, experimental content-addressed
derivations), `composefs` (one immutable signed metadata image redirecting to a CAS — O(1)
activation and read-time integrity), F (`A34` swap-not-patch, `A35` closed depth-bounded
tree folding to one root hash, `A36` content-defined chunking, `A38` power-cut-tested
barrier-sequenced publish — 108,280 cuts, zero third states).

### 5.1 Addendum — Elpe (`nest.pijul.com/pmeunier/elpe` & `elpe/elpe`, audited 2026-12-01)

Elpe (Pierre-Marie Meunier, experimental — *"not for production"*) combines Nix-like
immutable stores (`/opt/elpe/<blake3>`) with conventional Debian/Ubuntu binary packages,
pairing an embedded sandboxed OCaml bytecode VM frontend (`eval-vm`, no ambient I/O — only
curated C-stub host callbacks) with a Rust gRPC daemon (`elped`, Linux namespaces/cgroups,
`elfedit`, `elpe-sched`) `[DOC nest.pijul.com/elpe/elpe/tree/README.md; doc/internals/design.md]`.

* **Licence & code verdict — REJECT code:** `pmeunier/elpe`'s Rust workspace `Cargo.toml`
  declares **`license = "AGPL-3.0-or-later"`** `[CODE pmeunier/elpe:Cargo.toml]` (while the
  reorganized `elpe/elpe` root/OCaml tree carries `Apache-2.0` `[CODE elpe/elpe:LICENSE]`).
  `AGPL-3.0-or-later` is incompatible with Soliton's `MIT OR Apache-2.0` tree (`20-reuse-map.md`
  Rule 2). We also reject Elpe's OCaml recipe language (violates ADR-022 TOML + F `A35`
  non-Turing-complete trees), `.deb` wrapping / `elfedit` RPATH patching (unnecessary on a
  greenfield OS with `Pager`-projected generation views), and cross-language gRPC
  (Elpe's own README notes error-translation edge cases across OCaml/Rust).
* **Five best-in-class design patterns adopted into Soliton (`sol-pkg` / `sol-forge`, ADR-023 refinement):**
  1. **Dual input-hash → output-hash Merkle lock (`outputs.lock`)**: pins both input closure
     hash and output hash (`blake3sums`), giving both early cutoff (skip downstream rebuilds
     on identical output) and immediate CI detection of non-deterministic builds
     `[DOC elpe/elpe:README.md; design.org]`.
  2. **Zero-drift CycloneDX SBOM + ISO/IEC 18670 SWHID archival fallback**: derive SBOMs
     directly from `Cargo.lock`/`recipe.toml` and allow optional `swhid` (`swh:1:dir:...`)
     source-tree verification so builds survive dead upstream URLs via Software Heritage
     `[DOC elpe/elpe:doc/operations/software-heritage.md]`.
  3. **Zero maintainer scripts — offline declarative state synthesis**: users/groups, service
     records and `/var` skeletons are pure build-output data, never arbitrary install scripts
     `[DOC elpe/elpe:doc/internals/design.md]` (reinforces ADR-025 zero-`.sh` & ADR-023
     sandboxed hooks).
  4. **Ephemeral zero-install shells (`sol pkg shell <pkgs...>`)**: trivial and zero-blit on
     Soliton — `sol-pkg` projects a temporary in-memory `.solgen` overlay over `/sol/store/chunks/`
     for the shell's lifetime without mutating `refs/active` or needing privilege.
  5. **Stage-0 QEMU double-build bootstrap & `elpe-sched` disjoint CPU placement**: boot a
     read-only seed VM (`-snapshot`), rebuild the builder twice, assert bit-for-bit identity
     (M3/M5 gate); pin parallel `sol-forge` jobs to disjoint L3/NUMA cores via cgroup-v2 on
     Linux dev hosts `[DOC elpe/elpe:README.md; doc/operations/farm.md]`.

---

## 6. Best-in-class: what Soliton builds (ADR-023)

One shared format crate, two tools — everything `MIT OR Apache-2.0`:

**`sol-pkg-format`** (the wire: `.solpkg` packages, `.solidx` repository indexes, `.solgen`
generation trees adapted from F's `generation`):

1. 64-byte header → **Head section** (Zstd-compressed typed records: metadata, `R-MOD-4`
   interfaces, the *compiled* `#[repr(C)]` capability `Record` of F `A26`, layout with full
   UTF-8 paths, and a chunk index) — splittable as `.solhead`; → **Ed25519 signature block**
   (after ADB's framing: verify a few KiB before fetching any data; multiple signatures for
   key rotation); → **data section** of deduplicated **FastCDC chunks** (min 16 KiB, avg 64,
   max 256 — `fastcdc` 5.0, MIT, zero-dep) packed into **Seekable-Zstd** frames (standard
   skippable-frame seek table, `0x8F92EAB1`). BLAKE3 everywhere cryptographic: chunk IDs,
   head hash, generation root. Streaming verification: signature → head → per-chunk BLAKE3
   on arrival into the store. Deltas are coalesced HTTP-Range fetches of missing frames.
2. Repository index: a compact **binary** index (per ADR-022's refinement — bulk machine
   data is not parsed from TOML/JSON at query time) inside a TUF-style signed envelope
   (root → snapshot with expiry → index) so freeze, rollback and mix-and-match attacks fail
   on device.

**`sol-pkg`** (the manager, `system/services/pkg`, M4):

* **Solve** with `resolvo` (BSD-3-Clause) over the binary index; `R-MOD-4` interfaces
  (`sol.display`, floor/ceiling/features) become version-set unions — incompatible upgrades
  are refused at solve time, before download; `install_if`-style conditional requirements
  model hardware-triggered driver companions.
* **Store** verified chunks under `/sol/store/chunks/`, compiled manifests under
  `/sol/store/manifests/`, AOT artefacts under `/sol/store/aot/<cpu-sig>/` — all on RedoxFS
  with the pre-header flush barrier of ADR-013.
* **Activate with zero blitting.** The storage domain serves the active generation's
  `tree.solgen` directly as the read-only system tree (composefs semantics, natively, in
  user space): activation is a barrier-sequenced atomic flip of one signed pointer
  (`refs/active`), not 230,000 links. `generation::diff(old, new)` names the changed
  components; non-kernel changes restart exactly those places live (`R-MOD-2`, F `A25`);
  a kernel change stages a signed boot slot and flags reboot-pending (`R-MOD-6`, `R-SEC-1`).
* **Transactional hooks, sandboxed, no network** (the `tx.d` idea, made Soliton's): verify
  signatures; compile/check the capability `Record`; enforce the licence-isolation rule
  (GPL never in `frame`/`fused` — F `A33`) and the IOMMU rule (`R-SEC-2`: PCI/DMA drivers
  must be `isolated` with `iommu = "required"`); check device-binding uniqueness (F `A41`);
  AOT-compile `.wasm` components with `wasmtime` per ADR-015 into the store.
* **Tested like F tests publishes**: power cut at every write barrier of the commit path
  (F `A38`'s 108,280-cut method), satisfying `R-STOR-2`'s interrupted-update criterion.
* **GC**: mark-and-sweep from roots — active, boot-default, pinned, last K generations, plus
  the live component hashes reported by the supervisor, so a running process's chunks are
  never collected under it.

**`sol-forge`** (the builder, `tools/forge`, from M2; hermetic self-hosting at M5):

* Declarative **TOML** recipes (ADR-022; `boulder`'s YAML rejected), explicit
  `host_deps`/`target_deps` split so the same recipe cross-compiles on Linux (M0–M4) and
  builds natively in a Soliton capability sandbox (M5, `R-APP-3`).
* Isolation: `crates/container` (680 lines, MPL-2.0) adapted for rootless Linux-namespace
  builds with `networking = false` — MPL-2.0 stays inside the host tool, never linked into
  the OS (rule 2 of the reuse map).
* Reproducibility: pinned input hashes, `SOURCE_DATE_EPOCH`, `--remap-path-prefix`, canonical
  encodings, and the double-build byte-identical gate of `16` §6 (activated at M3).
* Auto-analysis: interface provides/requires from compiled manifests, WIT imports/exports
  from `.wasm` (wasmparser), ELF `DT_NEEDED`/`SONAME` for C/C++ packages.

**Estimated new code**: ~5–8k lines for `sol-pkg` + format + forge glue — smaller than either
candidate, because four of its hardest parts (solve, chunk, tree, sandbox) are taken.

---

## 7. Criteria scores (ADR-023 options)

| Option | C1 | C2 | C3 | C4 | C5 | C6 | C7 | Weighted |
|---|---|---|---|---|---|---|---|---|
| A. Adopt `pkgar` + repository format work | 3 | 3 | 4 | 2 | 3 | 3 | 3 | 2.90 |
| B. Adopt `stone`/`moss`/`boulder` | 2 | 2 | 4 | 2 | 3 | 2 | 3 | 2.35 |
| **C. Build `sol-pkg` on `resolvo` + FastCDC/Seekable-Zstd + F generations + composefs semantics** | 4 | 3 | 5 | 4 | 5 | 4 | 4 | **4.15** |

---

## 8. Not verified

* No live throughput numbers for `fastcdc`, Seekable-Zstd, `wasmtime` AOT, or
  `resolvo`-versus-`pubgrub`; `resolvo`'s "faster than libsolv" is its own README claim.
* AerynOS's planned `stone` v2 / "Ion" format exists only as comments at the studied commit.
* `composefs` publishes no benchmark numbers in its README; OSTree's exact licence text was
  not fetched (rate-limited queries).
* `wasmtime` AOT compile time and memory cost on desktop-sized components must be measured
  at M4 before the transaction trigger's resource caps are fixed.
* Whether Redox plans to wire `pkgar-repo`'s HTTP Range reader into `pkg upgrade` was not
  checked against their tracker.

## 9. Sources

* Full notes with per-claim citations: [`17-notes-package-management.md`](17-notes-package-management.md).
* Clones under `/var/tmp/os-research/repos/` (2026-12-01), commits in §2.
* Format specs: the zstd seekable-format specification; `composefs` and OSTree atomic-upgrade
  documentation; the Nix 2.36 manual (store, experimental features).
