# Study 17 — Package Management & Build/Image Systems for Soliton OS

| | |
|---|---|
| Study | 17 — Package Management, Archive Formats, Content-Addressed Stores, Solvers & Build Systems |
| Research date | 2026-12-01 (repos cloned shallowly `--depth 1` into `/var/tmp/os-research/repos/` on 2026-12-01, except `b1-redoxfs` and `iritur-f` cloned 2026-11-30) |
| Scope | Primary-source code & doc analysis of Redox `pkgar`/`pkgutils`/`cookbook`, AerynOS (formerly Serpent OS) `os-tools` (`stone`/`moss`/`boulder`), reference systems (`apk-tools` v3, `resolvo`, `pubgrub`, `libsolv`, OSTree/composefs, Nix, F's generations), RedoxFS primitive audit, and Soliton architectural synthesis |
| Evidence tags | `[CODE repo:path:symbol]` · `[DOC url_or_path]` · `[PAPER citation]` · `[CLAIM url_or_path]` · `[INFERRED]` |
| Soliton requirements targeted | `R-STOR-1`, `R-STOR-2`, `R-ABI-1`, `R-ABI-2` (ADR-015 Wasm AOT), `R-SEC-1`, `R-MOD-1`..`R-MOD-6`, `R-APP-3`, `ADR-013`, `ADR-022`, `F A26/A33/A34–A36/A38`, `P1`, `P10`, `P14` `[DOC /home/dimmus/soliton/docs/plan/16-principles-and-requirements.md; 18-decisions.md]` |

---

## 0. Repository Provenance & Inventory Table

All primary repositories inspected locally under `/var/tmp/os-research/repos/` (never built or executed; code-verified only):

| Local Dir | Upstream URL | Commit Hash | Commit Date | Licence (verified in tree) | Language & LOC | Role |
|---|---|---|---|---|---|---|
| `pkg-aerynos-os-tools` | `https://github.com/AerynOS/os-tools.git` | `6f8b44618c46fff2adfd8962c049cad3285dab8a` | 2026-11-26 | **MPL-2.0** `[CODE pkg-aerynos-os-tools:LICENSE.txt]` | Rust (ed. 2024, MSRV 1.94): **35,014** total (`moss` 15,308; `boulder` 9,506; `crates/stone` 2,194; `stone_script` 1,292; `stone_recipe` 1,207; `libstone` 827; `container` 680; `vfs` 637; `version_parse` 454; `dag` 413; `gitwrap` 413; `config` 406; `fnmatch` 331; `yaml` 298; `tools_buildinfo` 284; `triggers` 270; `yaml` 298; `astr` 189; `tui` 166; `tracing_common` 139) | AerynOS package format (`stone`), atomic package manager (`moss`), rootless builder (`boulder`) |
| `pkg-redox-pkgutils` | `https://gitlab.redox-os.org/redox-os/pkgutils.git` | `1d2e4b6985f7b42bdb2e7de389fe31698fbedfb0` | 2026-11-27 | **MIT** `[CODE pkg-redox-pkgutils:LICENSE]` | Rust (ed. 2024): **9,100** total (`pkg-lib`, `pkg-cli`, `pkgar`, `pkgar-core`, `pkgar-keys`, `pkgar-repo`) | Redox canonical unified workspace (`pkg` + `pkgar` v0.3.3) |
| `pkg-redox-pkgar` | `https://gitlab.redox-os.org/redox-os/pkgar.git` | `8d06c088b5a300b3875a8c970047147d8771b42d` | 2026-11-17 | **MIT** `[CODE pkg-redox-pkgar:LICENSE]` | Rust: **4,114** total (`pkgar`, `pkgar-core`, `pkgar-keys`, `pkgar-repo`) | Standalone `pkgar` archive repo (older than unified `pkgutils`) |
| `pkg-redox-cookbook` | `https://gitlab.redox-os.org/redox-os/cookbook.git` | `88932811917ca94e5256376bbd70b3a61ebb83a` | 2025-11-20 | **MIT** `[CODE pkg-redox-cookbook:LICENSE]` | Rust: **5,157** total (excl. recipes) | Redox build recipes & `cook`/`repo_builder` tooling |
| `pkg-resolvo` | `https://github.com/prefix-dev/resolvo.git` | `f8a5147b1d25399bda9a5b15efd8aa9c48d512b9` | 2026-10-08 | **BSD-3-Clause** `[CODE pkg-resolvo:Cargo.toml]` | Rust (ed. 2024, MSRV 1.85.1): **11,304** (`src/`) | CDCL SAT dependency solver (`resolvo` v0.12.2) |
| `pkg-pubgrub` | `https://github.com/pubgrub-rs/pubgrub.git` | `65355b4a1192c5a0fadb81f301e6dea713ae78d8` | 2026-10-28 | **MPL-2.0** `[CODE pkg-pubgrub:Cargo.toml]` | Rust (ed. 2024, MSRV 1.92): **5,484** (`src/`) | PubGrub CDCL version solver (`pubgrub` v0.4.0) |
| `pkg-apk-tools` | `https://gitlab.alpinelinux.org/alpine/apk-tools.git` | `c75b22c4ded7f96218a502912e8799901d55a460` | 2026-11-28 | **GPL-2.0-only** `[CODE pkg-apk-tools:LICENSE; src/solver.c:7]` | C: **28,909** (`src/*.c,*.h`) | Alpine Package Keeper v3 (`apk` 3.0.10, ADB format + solver) |
| `b1-redoxfs` | `https://github.com/redox-os/redoxfs.git` | `c2d3d048a3dfb873c666f2e22fa0bf2c987b774f` | 2026-11-28 | **MIT** `[DOC /home/dimmus/soliton/docs/plan/20-reuse-map.md]` | Rust: **12,454** total | Soliton's planned root FS (ADR-013) — audited for link/reflink/rename primitives |
| `iritur-f` | Local research snapshot (`06-f-decisions.md`) | `773b4f4ef1aa4e349178d0c1bcac3c7409bd40b4` | 2026-10-04 | **Apache-2.0 OR MIT** `[CODE iritur-f:generation/src/lib.rs:1]` | Rust `no_std` (`generation` 1,578 LOC, `blob` 4,251 LOC) | Content-addressed generation tree & CDC blob store |

External crates/specs inspected via primary upstream manifests/docs (not cloned):
- `openSUSE/libsolv` — **BSD-3-Clause** `[DOC https://raw.githubusercontent.com/openSUSE/libsolv/master/LICENSE.BSD]`. (Note: secondary comparison sites misreport GPL; upstream `LICENSE.BSD` is Novell BSD-3-Clause.)
- `nlfiedler/fastcdc-rs` (`fastcdc` v5.0.0) — **MIT**, zero mandatory dependencies `[DOC https://raw.githubusercontent.com/nlfiedler/fastcdc-rs/master/Cargo.toml]`.
- `facebook/zstd` seekable format spec v0.1.0 `[DOC https://raw.githubusercontent.com/facebook/zstd/dev/contrib/seekable_format/zstd_seekable_compression_format.md]`.
- `containers/composefs` README `[DOC https://github.com/containers/composefs/blob/main/README.md]`.
- `ostreedev/ostree` Atomic Upgrades docs `[DOC https://ostreedev.github.io/ostree/atomic-upgrades/]`.
- Nix 2.36.0 manual (`local-store`, `experimental-features`) `[DOC https://nix.dev/manual/nix/latest/development/experimental-features.html]`.

---

## 1. Deep Analysis: Redox `pkgar`, `pkgutils` (`pkg`), and `cookbook`

### 1.1 `pkgar` Binary Format & Verification

`pkgar-core` (`no_std` + `alloc`, MIT) defines an exceptionally compact fixed-struct binary archive layout `[CODE pkg-redox-pkgutils:pkgar-core/src/header.rs:Header; entry.rs:Entry; flags.rs:HeaderFlags]`:

- **`Header` (136 bytes, `#[repr(packed, C)]`, `bytemuck::Pod`)**:
  - `signature: [u8; 64]` — NaCl Ed25519 signature over the remaining 72 bytes of `Header`, verified via `dryoc::classic::crypto_sign::crypto_sign_open` `[CODE pkg-redox-pkgutils:pkgar-core/src/header.rs:12-49]`.
  - `public_key: [u8; 32]` — embedded Ed25519 public key, explicitly checked for equality against the caller-supplied trusted `PublicKey` `[CODE pkg-redox-pkgutils:pkgar-core/src/header.rs:44-46]`.
  - `blake3: [u8; 32]` — BLAKE3 digest over the entire `Entry` array (`count * 308` bytes), computed in parallel with `blake3::Hasher::update_rayon` `[CODE pkg-redox-pkgutils:pkgar-core/src/header.rs:86-94]`.
  - `count: u32` — number of `Entry` structs immediately following `Header`.
  - `flags: HeaderFlags(u32)` — bit-packed `DataVersion` (`V0 = 0`, byte 0), `Architecture` (`Independent=0`, `X86_64=1`, `X86=2`, `AArch64=3`, `RiscV64=4`, `X86_64v3=17`, `AArch64v8_2=19`, byte 1), and `Packaging` (`Uncompressed=0`, `LZMA2=1`, byte 2) `[CODE pkg-redox-pkgutils:pkgar-core/src/flags.rs:1-79]`.
- **`Entry` (308 bytes, `#[repr(packed, C)]`, `bytemuck::Pod`)**:
  - `blake3: [u8; 32]` — BLAKE3 hash of the **uncompressed** file payload (or symlink target bytes) `[CODE pkg-redox-pkgutils:pkgar-core/src/entry.rs:12-23; pkgar/src/transaction.rs:192-215]`.
  - `offset: u64` — byte offset into the data portion (`header.total_size() + entry.offset`).
  - `size: u64` — byte length in the data portion (compressed size if LZMA2; when `Packaging::LZMA2`, the first 8 bytes at `offset` store `unpacked_size: u64` LE followed by an LZMA2 stream via `lzma-rust2` preset 5) `[CODE pkg-redox-pkgutils:pkgar/src/ext.rs:212-239,294-306]`.
  - `mode: u32` — `Mode::FILE` or `Mode::SYMLINK` plus Unix permission bits ONLY (`pkgar/src/transaction.rs:192-214`). No empty directory entries, no `uid`/`gid`, no xattrs, no hardlink records, no device nodes.
  - `path: [u8; 256]` — NUL-terminated relative path; hard 255-byte path limit (`Error::OverflowPath`) `[CODE pkg-redox-pkgutils:pkgar-core/src/entry.rs:22,41-47]`.
- **Dependencies**: `pkgar-core` pulls only `bitflags`, `blake3` (rayon), `bytemuck`, `dryoc` (pure-Rust NaCl/libsodium) `[CODE pkg-redox-pkgutils:pkgar-core/Cargo.toml]`. `pkgar` adds `lzma-rust2 = "0.20"`, `thiserror`, optional `clap`, and optional `pkgar-repo` (`ureq` 3.4 + `rustls`) `[CODE pkg-redox-pkgutils:pkgar/Cargo.toml; pkg-lib/Cargo.toml]`.

### 1.2 Split `.pkgar_head` + `.pkgar_data` & Delta Updates

- **Split format**: `GenericPackage::split()` / `PackageFile::split_inner()` slices `[0..header.total_size()]` into `<pkg>.pkgar_head` and the remainder into `<pkg>.pkgar_data` `[CODE pkg-redox-pkgutils:pkgar/src/repo.rs:48-61]`. After installing a package, `PkgarBackend::create_head()` saves only `/var/lib/packages/<pkg>.pkgar_head` on disk `[CODE pkg-redox-pkgutils:pkg-lib/src/backend/pkgar_backend/mod.rs:82-124]`.
- **Per-entry delta diff**: `diff_package(old_entries, new_entries)` compares `(path, blake3)` using a `BTreeMap` and splits into `(entries_to_install, entries_to_update, entries_to_remove, skipped_entries_count)` — unchanged files are never rewritten `[CODE pkg-redox-pkgutils:pkgar/src/ext.rs:153-189]`.
- **Remote HTTP Range fetching (`pkgar-repo`)**: `PackageUrlReader::read_at()` issues HTTP `Range: bytes=<start>-<end>` requests (buffered in 128 KiB chunks by `BufCacheReader`), allowing a remote `pkgar` client to download only the header, entry table, and changed entries `[CODE pkg-redox-pkgutils:pkgar-repo/src/reader.rs:21-68; pkgar-repo/src/package.rs:58-63]`. Because compression (`LZMA2`) is **per-entry**, each entry can be fetched and decoded independently — at the cost of losing cross-file dictionary compression and suffering slower LZMA2 decode relative to Zstd.
- **Important reality check in `pkg-lib`**: Although `pkgar-repo` supports HTTP Range deltas, `PkgarBackend::upgrade()` in `pkg-lib` downloads the **entire** `.pkgar` file first via `repo_manager.get_package_pkgar()` before running `replace_diff()` locally `[CODE pkg-redox-pkgutils:pkg-lib/src/backend/pkgar_backend/mod.rs:327-347]`. Thus `pkg upgrade` currently avoids *disk writes* for unchanged files, not *network downloads*!

### 1.3 `pkg` (`pkgutils`) & `cookbook` Build System

- **`pkg-lib` / `pkg-cli`**:
  - Stores local state in `/etc/pkg/packages.toml` (`PackageState`: `protected`, `machine_target`, `pubkeys`, `installed: BTreeMap<PackageName, InstallState>`) and repos in `/etc/pkg.d/*` `[CODE pkg-redox-pkgutils:pkg-lib/src/package_state.rs:16-41; repo_manager.rs:136-165]`.
  - Parallel extraction uses a custom `WorkerPool` where each worker reopens the `.pkgar` FD and builds a thread-local `Transaction` that is later merged `[CODE pkg-redox-pkgutils:pkg-lib/src/backend/pkgar_backend/mod.rs:162-217]`.
  - Supports basic local-modification protection: before replacing or removing a file, it re-hashes the on-disk file with BLAKE3 and skips it (`TransactionIgnoredReason::Modified`) if modified locally `[CODE pkg-redox-pkgutils:pkgar/src/transaction.rs:335-362,441-468]`.
- **`cookbook`**:
  - Recipes are TOML (`recipe.toml`) with `SourceRecipe` (`Git`, `Tar` with optional `blake3`, `Path`, `SameAs`), `BuildKind` (`None`, `Remote`, `Cargo`, `Configure`, `Cmake`, `Meson`, `Custom { script }`), `build.dependencies`, `build.dev-dependencies`, `package.dependencies` `[CODE pkg-redox-cookbook:src/recipe.rs:18-166]`.
  - Automatic dynamic dependency detection (`auto_deps_from_dynamic_linking`): parses staged ELF binaries via `object` crate for `DT_NEEDED` tags and matches against `dep_pkgars` entries under `lib/` and `usr/lib/` `[CODE pkg-redox-cookbook:src/cook/cook_build.rs:24-152]`.
  - Repository generation (`repo_builder.rs`) copies `stage.pkgar` + `stage.toml` into `repo_dir` and emits `repo.toml` `[CODE pkg-redox-cookbook:src/bin/repo_builder.rs:59-140]`.

### 1.4 Verified Limitations of Redox `pkgar`/`pkg`/`cookbook`

Every limitation below is confirmed directly in source:
1. **No dependency solver / no version constraints**: `Package.depends` is `Vec<PackageName>` — bare strings with no version ranges, no virtual provides, no conflicts, no replaces `[CODE pkg-redox-pkgutils:pkg-lib/src/package.rs:56]`. `PackageState::install()` uses a naive iterative loop capped at `recursion = 100` that **panics** (`panic!("Dependencies recursion exhausted")` / `panic!("Some unsatisfied deps are remained")`) on cycles or unresolved graphs `[CODE pkg-redox-pkgutils:pkg-lib/src/package_state.rs:113-194]`.
2. **Non-atomic multi-file transactions & no generations**: `Transaction::commit()` writes tempfiles `.pkgar.<base>.<hash>` in-place next to live files and then loops `fs::rename` / `fs::remove_file` one by one (`commit_one()`) with **zero `fsync`** and no atomic directory/generation swap `[CODE pkg-redox-pkgutils:pkgar/src/transaction.rs:51-61,556-580]`. `packages.toml` is overwritten non-atomically via `std::fs::write()` *after* file renames `[CODE pkg-redox-pkgutils:pkg-lib/src/package_state.rs:99; backend/pkgar_backend/mod.rs:416]`. Power loss mid-commit yields a torn live system violating `R-STOR-2`. Even file locking is unimplemented: `// TODO: Use File::lock. This only checks permission` `[CODE pkg-redox-pkgutils:pkg-lib/src/backend/pkgar_backend/mod.rs:47]`.
3. **Unsigned repository & dependency metadata**: While `.pkgar` headers are Ed25519-signed, `repo.toml` and `<pkg>.toml` (which carry `depends`, `version`, `blake3`, `network_size`) are **unsigned plain TOML** `[CODE pkg-redox-pkgutils:pkg-lib/src/package.rs:24-87; pkg-redox-cookbook:src/bin/repo_builder.rs:71-85]`. An active MITM or compromised mirror can serve stale/downgraded signed `.pkgar` archives (freeze/rollback attack) or strip entries from `depends` in `<pkg>.toml` without invalidating any signature `[INFERRED]`.
4. **No content-addressed store, no deduplication, no GC**: Files unpack directly into `/` (`base_dir`). No CAS, no cross-package/cross-generation deduplication, no orphan/asset GC.
5. **No triggers / install hooks**: Zero mechanism for post-install actions (e.g., Wasm AOT compilation, manifest verification, cache updates).
6. **Weak archive metadata & compression choice**: Fixed 255-byte path limit, no empty dirs/xattrs/uid/gid, and `LZMA2` only (no Zstd — slower decompression than Zstd on desktop CPUs).
7. **No build isolation or hermeticity in `cookbook`**: `cook_build.rs` extracts `dep_pkgars` into `sysroot.tmp` and runs `bash -e` directly on the host (or via `cookbook_redoxer`) with no mount/network/PID/user namespaces; cache invalidation relies on filesystem mtimes (`modified_dir`), with explicit `//TODO: rebuild on recipe changes` `[CODE pkg-redox-cookbook:src/cook/cook_build.rs:206-267,330-370]`.

---

## 2. Deep Analysis: AerynOS (`stone`, `moss`, `boulder`)

### 2.1 `.stone` v1 Binary Package Format

`crates/stone` (2,194 LOC, MPL-2.0) implements a cleanly factored, typed, multi-payload binary container used uniformly for binary packages (`.stone`), delta packages (reserved `Delta = 2`), repository indexes (`stone.index`, `Repository = 3`), and build manifests (`manifest.<arch>.bin`, `BuildManifest = 4`) `[CODE pkg-aerynos-os-tools:crates/stone/src/header.rs; header/v1.rs; DESIGN-NOTES.md:8-48]`:

- **`StoneAgnosticHeader` (32 bytes, big-endian)**:
  - `magic: [u8; 4]` = `b"\0mos"`, `data: [u8; 24]` (v1: `num_payloads: u16` + 21-byte constant `INTEGRITY_CHECK` + `file_type: u8`), `version: [u8; 4]` = BE `1` `[CODE pkg-aerynos-os-tools:crates/stone/src/header.rs:15-41; header/v1.rs:7-76]`.
- **Separated typed payloads** (each prefixed by a 32-byte `StonePayloadHeader`: `stored_size: u64`, `plain_size: u64`, `checksum: [u8; 8]` (**`xxh3_64`**), `num_records: u32`, `version: u16`, `kind: u8`, `compression: u8` = `None | Zstd`) `[CODE pkg-aerynos-os-tools:crates/stone/src/payload.rs:27-111]`:
  1. **`Meta` (kind=1)**: strongly-typed TLV records (`StonePayloadMetaTag`: `Name`, `Architecture`, `Version`, `Summary`, `Description`, `Homepage`, `SourceID`, `Depends`, `Provides`, `Conflicts`, `Release`, `License` SPDX, `BuildRelease`, `PackageURI`, `PackageHash`, `PackageSize`, `BuildDepends`, `SourceURI/Path/Ref`) with typed primitives (`Int8..Uint64`, `String`, `Dependency(kind, target)`, `Provider(kind, target)`) `[CODE pkg-aerynos-os-tools:crates/stone/src/payload/meta.rs:14-140]`.
  2. **`Content` (kind=2)**: all **unique** files concatenated into a single Zstd-compressed "megablob" (compressed with multi-threaded `zstdmt`), maximizing cross-file compression ratio and intra-package deduplication `[CODE pkg-aerynos-os-tools:crates/stone/src/write.rs:49-115; DESIGN-NOTES.md:30-31]`.
  3. **`Index` (kind=4)**: jump table of `StonePayloadIndexRecord { start: u64, end: u64, digest: u128 }` (`xxh3_128` of uncompressed file bytes) mapping byte ranges inside the decompressed `Content` megablob to CAS asset hashes `[CODE pkg-aerynos-os-tools:crates/stone/src/payload/index.rs:14-24]`.
  4. **`Layout` (kind=3)**: `StonePayloadLayoutRecord { uid, gid, mode, tag, file: Regular(u128 xxh3_128, AStr) | Symlink(src, dst) | Directory(dst) | CharDev | BlockDev | Fifo | Socket }` decoupling filesystem topology from blob content `[CODE pkg-aerynos-os-tools:crates/stone/src/payload/layout.rs:41-171]`.
  5. **`Attributes` (kind=5)**: extensible key-value attributes.

**CRITICAL SECURITY FINDING IN `.stone` v1 / `moss` (commit `6f8b44618c`, 2026-11-26)**:
- **Zero cryptographic signatures anywhere in `stone` or `moss`.** Exhaustive grep across `crates/`, `moss/src/`, `boulder/src/` confirms there is no Ed25519, RSA, ECDSA, GPG, minisign, or TUF signature payload or verification path `[CODE pkg-aerynos-os-tools:Cargo.toml; crates/stone/src/; moss/src/]`.
- **Non-cryptographic hashes for CAS & payload integrity**: `StonePayloadHeader.checksum` is 64-bit `xxh3_64`, and CAS asset keys / `Index` / `Layout` digests are 128-bit `xxh3_128` (`xxhash-rust`) `[CODE pkg-aerynos-os-tools:crates/stone/src/read/digest.rs:6-8; payload/index.rs:23; moss/src/client/verify.rs:83,407]`. `xxh3_128` is NOT collision-resistant against an attacker (a malicious package or compromised mirror could craft colliding assets in the shared CAS!). SHA-256 (`sha2`) is used *only* to verify downloaded `.stone` files against `PackageHash` in the unsigned `stone.index` fetched over HTTPS (`reqwest` + `rustls`), and for upstream source tarballs in `boulder` `[CODE pkg-aerynos-os-tools:moss/src/client/cache.rs:102,130; boulder/src/upstream/plain.rs:32]`.
- This is a direct disqualifier for adopting `stone` v1's hashing/trust model verbatim under Soliton's `R-SEC-1` (signed boot & image integrity) and hostile-input posture.

### 2.2 `moss`: CAS Store, Atomic States, VFS Blitting, Triggers, Solver, GC

- **Content-addressed store & SQLite databases**:
  - Unpacking a `.stone` splits the `Content` megablob via `Index` into unique files stored under `/.moss/store/assets/v2/...` keyed by `xxh3_128` hex `[CODE pkg-aerynos-os-tools:DESIGN-NOTES.md:37-38; moss/src/client/verify.rs]`.
  - Metadata, layouts, and generation states live in bundled SQLite (`rusqlite = "0.39.0"`) across three schemas: `meta` (+ `meta_licenses`, `meta_dependencies`, `meta_providers`, `meta_conflicts`), `layout`, and `state` (+ `state_selections(state_id, package_id, explicit, reason)`) `[CODE pkg-aerynos-os-tools:moss/src/db/{meta,layout,state}/schemas/v1_up.sql]`.
  - Exclusive concurrency lockfiles guard `/.moss` and the cache dir `[CODE pkg-aerynos-os-tools:moss/src/installation.rs:90-95]`.
- **In-memory VFS composition & conflict detection (`crates/vfs`, 637 LOC)**:
  - Before touching disk, `moss` loads all `Layout` records for the target `State` into `vfs::tree::TreeBuilder`, resolves implicit parent directories, handles symlink-to-directory redirects (e.g., `/usr/lib64 -> lib`), detects path conflicts across packages up front, and sorts entries by depth for optimal creation order `[CODE pkg-aerynos-os-tools:crates/vfs/src/tree/builder.rs:15-140]`.
- **Blitting & Atomic `/usr` Swap (`moss/src/fstree/native.rs`, `moss/src/client.rs`)**:
  - `fstree/native.rs` probes and selects the fastest blit strategy in priority order: **`reflink` (`ioctl(FICLONE)`) → `hardlink` (`linkat(AT_EMPTY_PATH)`) → `copy`** `[CODE pkg-aerynos-os-tools:moss/src/fstree/native.rs:67-118,394,438,543]`, using `*at` syscalls (`mkdirat`, `linkat`, `symlinkat`) relative to directory FDs.
  - Because AerynOS enforces a stateless merged `/usr` (everything immutable lives in `/usr`; `/etc` and `/var` are separate), `moss` materializes the **entire** new `/usr` tree into `/.moss/root/staging/usr`, runs sandboxed triggers, then calls Linux `renameat2(AT_FDCWD, staging/usr, AT_FDCWD, /usr, RENAME_EXCHANGE)` (`atomic_swap`) to atomically exchange live `/usr` with staging, and moves the displaced old `/usr` into `/.moss/root/<old_state_id>/usr` `[CODE pkg-aerynos-os-tools:moss/src/client.rs:574-617,963-976]`.
  - Boot integration (`moss/src/client/boot.rs`): scans layout records for kernel/initrd paths and delegates bootloader entry synchronization (systemd-boot / BLS) to `blsforme` `[CODE pkg-aerynos-os-tools:moss/src/client/boot.rs:14-97]`.
  - Declarative system model: `etc/moss/system-model.kdl` parsed/updated format-preservingly with `kdl` 6.1.0 (git-patched for serde) `[CODE pkg-aerynos-os-tools:moss/src/system_model.rs; moss/src/installation.rs:105-106; Cargo.toml:108,172]`.
- **Published Blit Performance Benchmark (`moss-filesystem-performance.md`)**:
  - **Methodology**: Recorded in-repo on Intel i7-6700K @ 4.0/4.6 GHz, 24 GB DDR4-2400, Toshiba THNSNH12 SATA-600 SSD, balanced governor (XFS/ext4) and performance governor (F2FS); installing/removing single tiny cached package `nano 8.3-33` (`moss rm nano` / `moss it nano`), which re-blits all **231,613–231,707** entries of `/usr`; cold-cache runs preceded by `sync && echo 3 > /proc/sys/vm/drop_caches` `[DOC pkg-aerynos-os-tools:moss-filesystem-performance.md:6-211]`.
  - **Measured results**:

| Filesystem | Cache state | Operation (`nano` 8.3-33) | Entries blitted | Wall time | Throughput |
|---|---|---|---:|---:|---:|
| XFS | Hot | `moss rm` / `moss it` | 231,613 / 231,707 | **6.06 s / 6.13 s** | 38.2k / 37.8k entries/s |
| XFS | Cold | `moss rm` / `moss it` | 231,613 / 231,707 | **11.85 s / 12.01 s** | 19.5k / 19.3k entries/s |
| ext4 | Hot | `moss rm` / `moss it` | 231,613 / 231,707 | **5.58 s / 5.99 s** | 41.5k / 38.7k entries/s |
| ext4 | Cold | `moss rm` / `moss it` | 231,613 / 231,707 | **63.34 s / 62.60 s** | 3.7k / 3.7k entries/s |
| F2FS | Hot | `moss rm` / `moss it` | 231,613 / 231,707 | **8.27 s / 7.84 s** | 28.0k / 29.5k entries/s |
| F2FS | Cold | `moss rm` / `moss it` | 231,613 / 231,707 | **73.20 s / 73.98 s** | 3.2k / 3.1k entries/s |

  - **Crucial P14 engineering takeaway**: Materializing a full hardlink/reflink forest for every transaction scales as $O(|\text{total files in } /usr|)$, costing **6–74 seconds** just to install `nano`! A tree-level CoW / immutable mount model (like `composefs` or Soliton's storage-domain generation tree) makes activation $O(|\text{changed packages}|)$ or $O(1)$ pointer swap — orders of magnitude faster `[INFERRED]`.
- **Declarative Triggers (`crates/triggers`, `moss/src/client/postblit.rs`)**:
  - Loaded from `/usr/share/moss/triggers/{tx,sys}.d/*.yaml` with glob path matchers (`fnmatch`), ordering (`before`/`after`), `inhibitors`, and `Run`/`Delete` handlers `[CODE pkg-aerynos-os-tools:crates/triggers/src/format.rs:21-120]`.
  - **Two scopes**: `Transaction` triggers (`tx.d`) run **before** `/usr` swap inside a network-isolated Linux namespace `Container` with `/etc` read-only and staging `/usr` read-write; `System` triggers (`sys.d`) run after swap `[CODE pkg-aerynos-os-tools:moss/src/client/postblit.rs:48-180]`. This clean two-stage trigger boundary maps directly onto Soliton's install-time Wasm AOT compilation & manifest verification (transaction-scoped, sandboxed) vs component-manager live reload (system-scoped)!
- **Dependency Solver (`moss/src/registry/transaction.rs`, `moss/src/dependency.rs`)**:
  - **NOT a SAT solver.** `Transaction::add()` runs a greedy BFS over `dag::Dag<package::Id>` (`petgraph`), resolving each `Dependency { kind, name }` (`name`, `soname`, `pkgconfig`, `interpreter`, `cmake`, `python`, `binary`, `sysbinary`, `pkgconfig32`) by picking the first candidate returned by the registry (`.next()`) `[CODE pkg-aerynos-os-tools:moss/src/registry/transaction.rs:89-192]`.
  - **No version constraints**: `moss/src/dependency.rs:18-21` explicitly states: *"We acknowledge the current dependency format, while powerful, does not allow expressing relationship constraints. This was a deliberate decision due to the rolling nature of aerynOS, however more expressive dependency types will be introduced in the next major stone format."* `[CODE pkg-aerynos-os-tools:moss/src/dependency.rs:18-21]`. This is insufficient for Soliton's `R-MOD-4` (explicit versioned interfaces with floor, ceiling, and feature sets).
- **Garbage Collection (`moss/src/client/prune.rs`)**:
  - Computes package refcounts across all retained `State` rows in SQLite, refuses to prune the active state, deletes zero-refcount rows from `state_db`/`install_db`/`layout_db`, then walks download cache and asset store to delete unreferenced hashes `[CODE pkg-aerynos-os-tools:moss/src/client/prune.rs:45-185]`. Clean, simple, deterministic.

### 2.3 `boulder`: Declarative Builder & Rootless Build Isolation

`boulder` (9,506 LOC) + `stone_recipe` (1,207 LOC) + `stone_script` (1,292 LOC) + `container` (680 LOC) `[CODE pkg-aerynos-os-tools:boulder/src/]`:
- **Recipe format**: Declarative `stone.yaml` (`serde_yaml`, which Soliton ADR-022 forbids) supporting phases (`setup`, `build`, `install`, `check`, `workload`, `environment`), sub-packages (`packages:`), build profiles, PGO/CSPGO/SamplePGO/Propeller tuning (`boulder/src/build/pgo.rs`), toolchain selection (`llvm` vs `gnu`), `mold`, `emul32`, and macro expansion (`stone_script`) `[CODE pkg-aerynos-os-tools:crates/stone_recipe/src/lib.rs:31-100]`.
- **Rootless Build Isolation (`crates/container` + `boulder/src/build/root.rs` + `boulder/src/container.rs`)**:
  - Uses Linux namespaces directly via `nix` + `nc` (`CLONE_NEWNS | CLONE_NEWPID | CLONE_NEWIPC | CLONE_NEWUTS`, plus `CLONE_NEWUSER` with `/etc/subuid`/`subgid` ID mapping when rootless, plus `CLONE_NEWNET` when `networking == false`) and `pivot_root` `[CODE pkg-aerynos-os-tools:crates/container/src/lib.rs:124-145]`.
  - Populates an **ephemeral** rootfs using `moss::Client::builder("boulder", installation).ephemeral(rootfs)` (so build roots reuse `moss`'s local CAS via reflink/hardlink!) rather than overlayfs `[CODE pkg-aerynos-os-tools:boulder/src/build/root.rs:28-56]`.
  - Bind-mounts persistent host caches read-write (`ccache`, `gocache`, `gomodcache`, `cargocache`, `zigcache`, `sccache`, `ltocache`) and the recipe directory read-only `[CODE pkg-aerynos-os-tools:boulder/src/container.rs:20-55]`.
- **Automatic dependency/provider analysis (`boulder/src/package/analysis/`)**:
  - Inspects staged ELF files (`elf` crate) for `SONAME`/`DT_NEEDED`/`PT_INTERP`, Python modules, pkg-config `.pc`, CMake, and `/usr/bin` executables to auto-populate `Provides` and `Depends` in `.stone` metadata `[CODE pkg-aerynos-os-tools:boulder/src/package/analysis/handler/elf.rs]`.
- **Reproducibility posture**:
  - Resolves git tags/branches to pinned commit hashes in `stone.yaml` (`boulder/src/upstream.rs:247`), propagates `SOURCE_DATE_EPOCH` from env or git commit time (`boulder/src/recipe.rs:159-177`), restores file `{a,m}times` after ELF stripping (`boulder/src/package/analysis/handler.rs:209-233`), and supports manifest verification (`verify_manifest`).
  - However, `boulder/src/package/emit.rs:161-165` explicitly admits *"we can't guarantee bit-for-bit deterministic output of manifest files"* (hence verifying by `ContentMatch` fallback when `HashMatch` fails) `[CODE pkg-aerynos-os-tools:boulder/src/package/emit.rs:161-183]`, and persistent writable build caches (`ccache`/`sccache`/`cargocache`) plus optional networking during build phases mean `boulder` is *clean-room isolated*, not strictly *hermetic/pure* like Nix or Bazel `[INFERRED]`.

---

## 3. Reference Systems Analysis

### 3.1 Nix / Guix (Content-Addressed Closures, Pure Derivations, GC)
- **What to steal**:
  - **Exact input-closure addressing & pure hermetic builds**: Every build runs without network access, seeing only its explicitly declared input closure; outputs are immutable in the store, making reproducibility (`R-EFF`/quality gate: byte-identical double build at M3) a structural property rather than a best-effort convention `[DOC https://nix.dev/manual/nix/latest/store/types/local-store.html; INFERRED]`.
  - **Content-addressed derivations (`ca-derivations`)**: Avoids cascading rebuilds ("early cutoff") when a dependency change yields identical build output; note that in Nix 2.36.0 `ca-derivations` remains **experimental** (`__contentAddressed`, incompatible with `impure-derivations`) `[DOC https://nix.dev/manual/nix/latest/development/experimental-features.html]`.
  - **GC roots**: Mark-and-sweep reachability from explicit GC roots (active boot generation, pinned rollback generations, running process handles, active build roots) guarantees nothing in use is ever collected `[DOC https://nix.dev/manual/nix/latest/store/types/local-store.html]`.
- **What to reject**:
  - Nix's lazy, Turing-complete functional evaluation language. Per F's decision `A35` (adopted by Soliton), a generation expression is a **closed, finite, depth-bounded tree** — not a programming language `[CODE iritur-f:generation/src/lib.rs:6-28; DOC /home/dimmus/soliton/docs/research/06-f-decisions.md:A35]`. Also reject Nix's mutable `/nix/store/<hash>-<name>` path-embedding hack (which forces ELF RPATH rewriting and breaks pure content-addressing without `ca-derivations`).

### 3.2 OSTree / `bootc` + `composefs` + `fs-verity`
- **OSTree** `[DOC https://ostreedev.github.io/ostree/atomic-upgrades/]`:
  - Content-addressed object repository (`/ostree/repo/objects/`, SHA-256) with commit trees, static deltas (binary diffs between commits), and atomic boot-time deployment switching via the "swapped directory pattern" (`/boot` symlink flipped between `/ostree/boot.0` and `/ostree/boot.1`), plus 3-way `/etc` merge against `/usr/etc` defaults.
  - Classic OSTree checkouts suffer the same hardlink-farm weakness as `moss`: slow checkout/fsck and mutable-by-root filesystem tree without runtime read-time integrity checks `[DOC https://github.com/containers/composefs/blob/main/README.md]`.
- **`composefs` + `fs-verity`** `[DOC https://github.com/containers/composefs/blob/main/README.md]`:
  - Replaces the hardlink farm with a **single reproducible, immutable metadata image** (EROFS on Linux) whose file nodes redirect via `trusted.overlay.redirect` / `trusted.overlay.metacopy` xattrs to a content-addressed backing store.
  - **Two game-changing properties**:
    1. **$O(1)$ activation & zero blit storm**: Activating a new generation mounts/switches one compact metadata image rather than creating 230,000 hardlinks/reflinks.
    2. **End-to-end runtime integrity (metadata + data)**: The metadata image itself is verified against a single signed root digest (e.g., kernel cmdline / boot manifest), and every backing blob is verified on page-in (via fs-verity Merkle tree in Linux, or BLAKE3 verified-streaming / chunk-hash check in Soliton's `Pager`!). Shared files automatically share page-cache frames across mounts/processes!
  - **Direct fit for Soliton**: Soliton's storage domain (`sol-storage` + kernel `Pager`, ADR-013, `17-architecture.md` §3.6, §7) is a user-space Rust service! It does **not** need Linux EROFS + overlayfs hacks — Soliton's storage service can directly expose an immutable **Generation View** (an in-memory/mmap'd immutable directory index backed by the content-addressed chunk store on RedoxFS) and verify BLAKE3 chunk hashes on demand during `Pager` page-in! `[INFERRED]`

### 3.3 Alpine `apk` v3 (`apk-tools` 3.0.10, GPL-2.0-only)
- **ADB (Alpine Description Binary)** `[CODE pkg-apk-tools:doc/apk-v3.5.scd:1-140; src/apk_adb.h:1-99; src/adb.c:148-310; src/adb_comp.c:31-33]`:
  - Unified zero-copy binary format for packages (`ADB_SCHEMA_PACKAGE`), repository indexes (`ADB_SCHEMA_INDEX`), and installed DB (`ADB_SCHEMA_INSTALLED_DB`).
  - Typed 32-bit LE tagged words (4-bit type: `Special`, `Int`, `Int32`, `Int64`, `Blob8/16/32`, `Array`, `Object` + 28-bit immediate/offset) allowing direct offset traversal without deserializing the whole graph.
  - Strict block state machine: `ADB_BLOCK_ADB` (metadata) → one or more `ADB_BLOCK_SIG` (cryptographic signatures over the `ADB` block, supporting multiple signature versions/algorithms cleanly!) → `ADB_BLOCK_DATA` (compressed with Zstd via `apk_ostream_zstd`, hashed with SHA-256 / SHA-512).
  - **Key lesson**: Putting `ADB_BLOCK_SIG` right after `ADB_BLOCK_ADB` lets a single unified format carry **signed** packages *and* **signed** repository indexes!
- **Solver (`src/solver.c`, GPL-2.0-only)** `[CODE pkg-apk-tools:src/solver.c:1-100; src/apk_adb.h:27-35]`:
  - Up- and down-propagating forward-checking deductive solver with cache-line-packed `struct name_state` and `struct pkg_state` (`apk_balloc` bump allocator).
  - First-class **virtual provides** with `provider_priority`, `install_if` (automatic conditional install, e.g., install locale or driver companion when both base package and hardware/language marker are present), `replaces` / `replaces_priority`, and `conflicts`.
  - **Licence verdict**: **GPL-2.0-only** `[CODE pkg-apk-tools:LICENSE]` — **cannot reuse code** in Soliton's permissive tree (ADR-020 / `20-reuse-map.md` rule 2); adopt the *ideas* (signed binary index, virtual provides with priority, `install_if` / conditional requirements, zero-copy schema layout) only.

### 3.4 F's Content-Addressed Generations (`iritur-f`, Apache-2.0 OR MIT)
Verified from `06-f-decisions.md` (A26, A34–A36, A38) and `iritur-f/generation/src/lib.rs`:
- **Closed generation tree (`A35`)**: Fixed-width node kinds, bounded depth, canonical bytewise sorting (non-canonical input refused with diff, duplicates refused), folding to one 32-byte root hash (`generation::fold::root`) `[CODE iritur-f:generation/src/lib.rs:6-51]`.
- **Update = generation swap (`A34`)**: Running system is whichever generation root is active; non-kernel component changes swap live place-by-place via the component manager (`R-MOD-2`), requiring a reboot **only** when the kernel image hash differs `[DOC /home/dimmus/soliton/docs/research/06-f-decisions.md:A34]`. Note F's honest caveat: a root hash alone is not Secure Boot — Soliton pairs it with an Ed25519 signature chain (`R-SEC-1`).
- **Compiled capability manifests (`A26`)**: `manifest.toml` is compiled to a fixed `#[repr(C)]` `Record`; component identity = `H(Record || image)` with a compile→decompile==source fixpoint check `[DOC /home/dimmus/soliton/docs/research/06-f-decisions.md:A26]`.
- **CDC chunking (`A36`)**: Content-defined chunking with two-sided re-chunking bound (`claims/0017`: ≤ 786,432 bytes re-chunked per 4 KiB edit; `claims/0018`: mean 32–128 KiB chunks) `[DOC /home/dimmus/soliton/docs/research/06-f-decisions.md:§4]`.
- **Barrier-sequenced atomic publish (`A38`)**: Tested by cutting power at every write boundary (`zone/tests/cut.rs`: 108,280 cuts, 0 third states, torn roots refused) `[DOC /home/dimmus/soliton/docs/research/06-f-decisions.md:A38]`.

### 3.5 RedoxFS Compatibility Audit (`b1-redoxfs`, MIT)
Verified directly in `/var/tmp/os-research/repos/b1-redoxfs/src/`:
- **Has**: Copy-on-Write (CoW) tree transactions, H-tree directories, checksummed/encrypted blocks, and **hardlinks** (`Transaction::link_node`, incrementing `node.links: Le<u32>`) `[CODE b1-redoxfs:src/transaction.rs:886-953; src/node.rs:156]`.
- **Does NOT have**:
  1. **No file-level reflinks (`FICLONE`)**: `src/clone.rs` is a whole-filesystem disk-to-disk copy tool (`redoxfs-clone`), NOT intra-FS extent sharing between two inodes `[CODE b1-redoxfs:src/clone.rs:10-78; src/bin/clone.rs]`.
  2. **No `renameat2(RENAME_EXCHANGE)`**: `Transaction::rename_node` only overwrites target (`remove_node` + `link_node` + `remove_node`) `[CODE b1-redoxfs:src/transaction.rs:1452-1489]`.
  3. **Known durability bug (ADR-013)**: No disk flush barrier between data/tree blocks and header update, and `fsync` is currently a no-op — already tracked as a mandatory M2 fix in `20-reuse-map.md` §4 `[DOC /home/dimmus/soliton/docs/plan/20-reuse-map.md:126]`.
- **Implication for Soliton**: Soliton **cannot** blindly port `moss`'s Linux-specific `FICLONE` + `renameat2(RENAME_EXCHANGE)` `/usr`-blit architecture onto RedoxFS without extending RedoxFS — and **should not want to**, because `moss`'s own benchmark proves full-tree hardlink blitting takes 6–74 seconds for a 1-package install! Instead, storing immutable CAS chunks/blobs on RedoxFS and exposing active generations through Soliton's storage service as a zero-blit immutable tree (switched atomically by updating a single signed generation pointer with pre-header flush barrier) works natively on RedoxFS *and* achieves $O(1)$ activation `[INFERRED]`.

---

## 4. Thematic Architecture Comparison & Trade-Off Analysis

### (a) Archive & Wire Format

| Dimension | Redox `pkgar` (MIT) | AerynOS `.stone` v1 (MPL-2.0) | Alpine `apk` v3 ADB (GPL-2.0) | **Recommended Soliton `.solpkg` Format** |
|---|---|---|---|---|
| Header/Payload split | Fixed 136 B `Header` + `308*N` B `Entry` table + data; splittable `.pkgar_head`/`.pkgar_data` | 32 B header + typed payloads (`Meta`, `Content` megablob, `Index`, `Layout`, `Attributes`) | Block stream: `ADB_BLOCK_ADB` → `ADB_BLOCK_SIG` → `ADB_BLOCK_DATA` | **Split-friendly typed section container**: Fixed 64 B header → **Signed Manifest/Meta + Chunk/Layout Table (`.solhead`)** → **Ed25519 Signature Block** → **Seekable-Zstd / CDC Chunk Payload (`.soldata`)** |
| Compression | Per-entry `Uncompressed` or `LZMA2` (`lzma-rust2`); no Zstd | Whole-`Content` single `Zstd` (`zstdmt`) megablob (no random access without full unpack) | `Zstd` (`apk_ostream_zstd`) | **Seekable Zstd** (standard Zstd frames + skippable seek table footer `0x8F92EAB1` `[DOC facebook/zstd seekable spec]`) over **deduplicated FastCDC chunks** (min 16 KiB / avg 64 KiB / max 256 KiB, `fastcdc` v5.0.0 MIT). Gives both cross-chunk compression efficiency *and* HTTP Range delta downloads! |
| Hashing & Chunking | Per-file `BLAKE3` (no sub-file chunking; 1-byte edit re-downloads whole 50 MB binary) | Per-file **`xxh3_128`** (non-cryptographic!) + `xxh3_64` payload checksum | Per-file `SHA-256` / `SHA-512` | **`BLAKE3` everywhere** (cryptographic 256-bit, SIMD/Rayon-parallel, built-in Merkle tree for verified streaming `bao`-style page verification, faster than SHA-256 and safe against adversarial collisions) + **FastCDC sub-file chunking** for files > 64 KiB (small files stored as single chunks) |
| Signatures | Ed25519 (`dryoc` NaCl) over `Header` (which commits to `Entry` table BLAKE3) | **NONE** (relies on TLS + unsigned `stone.index` SHA-256) | Multi-sig `ADB_BLOCK_SIG` over `ADB` metadata block | **Ed25519 (`ed25519-dalek` or `dryoc`)** over canonical header committing to metadata, compiled capability manifest hash (F A26), layout table, and chunk Merkle root; **mandatory on BOTH packages AND repository root/index** (TUF-style role separation: root → timestamp/snapshot → targets/index to prevent freeze/rollback/mix-and-match attacks!) |
| Streaming verification | Verifies `Header` sig first, then `Entry` table BLAKE3, then each file's BLAKE3 on unpack | Verifies whole `.stone` SHA-256 on download, then `xxh3_64` per payload + `xxh3_128` per file | Verifies `ADB_BLOCK_SIG` before extracting `ADB_BLOCK_DATA` | Verify Ed25519 sig on `.solhead` (a few KiB) *before* fetching/decompressing any data; verify each chunk's BLAKE3 during streaming unpack directly into CAS; reject corrupted chunks before touching any generation tree |
| Path/metadata limits | 255-byte fixed path, FILE/SYMLINK only, no dirs/uid/gid/xattrs | Arbitrary UTF-8 (`AStr`), full UNIX types/uid/gid/mode, typed `Provides`/`Depends`/`Conflicts` | Arbitrary paths, ACLs, xattrs, triggers, virtual provides | Arbitrary UTF-8 paths, dirs/files/symlinks/modes, typed `Provides`/`Depends`/`Conflicts`/`Interfaces` (R-MOD-4), compiled capability `Record` (F A26), SPDX licence list, optional Wasm component section |

**Why Seekable-Zstd + FastCDC beats both `pkgar` and `.stone`:**
- `pkgar`'s per-file LZMA2 allows HTTP Range fetches of unchanged files, but a 1-line patch to a 30 MiB Rust binary (e.g., `sol-compositor` or `rustc`) forces re-downloading all 30 MiB, and LZMA2 decompresses ~5–10× slower than Zstd.
- `.stone`'s single Zstd megablob gets great compression for full installs, but has **no** HTTP Range delta capability (a client must download the entire `.stone` even if 99% of assets are already in `/.moss/store/assets/`).
- Ordering unique FastCDC chunks into Seekable-Zstd frames (e.g., 256 KiB–1 MiB frames, or 1 chunk per frame for large chunks and grouped frames for small chunks) lets a client: (1) fetch the small signed `.solhead` first, (2) check which BLAKE3 chunk IDs are already in the local CAS, (3) issue coalesced HTTP Range requests only for missing frames (or download full `.solpkg` on fresh install), and (4) verify every chunk's BLAKE3 on arrival before committing to CAS `[INFERRED]`.

### (b) Store & Generation Layout

Comparing the three store/activation architectures:

1. **In-place mutation (`pkgar`/`pkg`, `apk`, `dpkg`/`rpm`)**:
   - Fast single-package install, zero extra indirection.
   - **Fails `R-STOR-2`** (interrupted update leaves mixed tree; no atomic rollback without FS snapshots).
2. **CAS + Full-tree hardlink/reflink blit (`moss`, classic OSTree)**:
   - Atomic `/usr` swap via `renameat2(RENAME_EXCHANGE)` (Linux).
   - **Measured penalty**: 6–74 s per 1-package install on 230k entries (`moss-filesystem-performance.md`); requires `FICLONE` + `RENAME_EXCHANGE` which RedoxFS lacks `[CODE b1-redoxfs:src/transaction.rs]`.
3. **CAS + Immutable Generation Tree View (`composefs` + F `A34–A36` + Soliton `sol-storage` Pager)** — **RECOMMENDED**:
   - **On-disk layout on RedoxFS**:
     ```
     /sol/
       store/
         chunks/<aa>/<bb>/<blake3_hex>     # immutable FastCDC chunks (small files = 1 chunk)
         aot/<cpu_sig>/<wasm_blake3>.cwasm # AOT-compiled wasmtime artefacts (ADR-015)
         manifests/<blake3_hex>.rec        # compiled #[repr(C)] capability Records (F A26)
       generations/
         <gen_id>/
           tree.solgen                     # canonical closed generation tree (F A35) + Ed25519/local sig
           root.hash                       # 32-byte BLAKE3 generation root
       refs/
         active -> generations/<gen_id>    # single atomic pointer (fsync barrier!)
         boot-default -> generations/<id>  # bootloader-selected kernel+image root
         pinned/<name> -> generations/<id> # GC roots
       db/
         index.bin                         # pre-built binary repo/package index (ADR-022)
         state.db                          # transactional state history (SQLite or WAL B-tree)
     /etc/                                 # mutable host configuration (KDL user/desktop config, 3-way merged defaults in /sol/sys/etc)
     /var/                                 # mutable runtime state, logs, caches
     /home/                                # user data
     ```
   - **Activation (zero-blit, $O(1)$ + $O(\Delta \text{components})$)**:
     - Instead of materializing 230k hardlinks on RedoxFS, `sol-storage` (Soliton's user-space storage domain, `17-architecture.md` §4.2, §7) serves `/sol/sys/` (and `/usr/` compatibility view for POSIX/`relibc`) directly from the active generation's immutable `tree.solgen` index backed by `/sol/store/chunks/`, answering file reads via kernel `Pager` page-mapped frames with **BLAKE3 chunk verification on page-in** `[INFERRED]`.
     - **Non-kernel updates (live hot-swap, `R-MOD-2`, F `A34`)**:
       1. Download missing chunks → verify BLAKE3 → write into `/sol/store/chunks/` (atomic temp + rename + `fsync`).
       2. Run sandboxed **transaction hooks** (manifest compilation `F A26`, Wasm `wasmtime` AOT precompilation `ADR-015`, interface compatibility check `R-MOD-4`, licence/isolation check `F A33`).
       3. Write canonical `generations/<N>/tree.solgen` (closed tree folding to 32-byte root hash) + `fsync`.
       4. Barrier-sequenced atomic flip of `refs/active` (`fsync` directory + pre-header RedoxFS flush barrier, tested via F's power-cut model test `A38` across ≥50/1000 cut points for `R-STOR-2`).
       5. Compute `generation::diff(old_root, new_root)` (exact changed components): notify Soliton's component manager (`sol-supervisor`) to gracefully stop dependents, respawn changed drivers/services in their existing **places** (F `A25`, `R-MOD-2`, ADR-016), and restart dependents — **zero reboot**.
     - **Kernel profile updates (`R-MOD-1`, `R-MOD-6`, `R-SEC-1`)**:
       - When `diff.kernel_hash` changed, stage signed kernel binary + `generations/<N>/root.hash` into the UEFI ESP boot entry (Limine config, ADR-017) with atomic swap (`/boot` generation slot), verify signature chain (`R-SEC-1`), and mark reboot-pending. Active running kernel is never patched (`R-MOD-6`).
     - **Rollback**: Flip `refs/active` (or select previous Limine boot entry `sol.root=<prev_hash>`) → bit-identical return in milliseconds (F `claims/0030`).
     - **Garbage Collection**: Mark-and-sweep from GC roots (`refs/active`, `refs/boot-default`, `refs/pinned/*`, last $K$ generations, plus currently-running component manifest hashes queried from `sol-supervisor` so a live process's backing chunks are never collected before restart!). Deletes unreachable `generations/*`, `manifests/*`, `aot/*`, and `chunks/*`.

### (c) Dependency Solver & Repository Metadata

| Solver | Language | Licence | LOC | Algorithm | Virtual Provides / Disjunctions | Conditional Deps | Error Diagnostics | Reuse Verdict for Soliton |
|---|---|---|---|---|---|---|---|---|
| **`resolvo` v0.12.2** (`prefix-dev/resolvo`) | Rust (ed. 2024) | **BSD-3-Clause** `[CODE pkg-resolvo:Cargo.toml:14]` | 11,304 | CDCL SAT (MiniSat-derived, lazy/async) | **First-class**: `Requirement::Union(VersionSetUnionId)` across multiple packages `[CODE pkg-resolvo:src/requirement.rs:13-22]` | **First-class**: `Requirement::with_condition(ConditionId)` `[CODE pkg-resolvo:src/requirement.rs:27-32]` | Built-in human-readable conflict tree `[CODE pkg-resolvo:README.md:36-44]` | **TAKE (Primary choice)** — purpose-built for OS/conda/RPM-style multi-provider graphs, permissive BSD-3-Clause, async lazy loading, zero C/GPL baggage |
| **`pubgrub` v0.4.0** (`pubgrub-rs/pubgrub`) | Rust (ed. 2024) | **MPL-2.0** `[CODE pkg-pubgrub:Cargo.toml:18]` | 5,484 | PubGrub CDCL (ASP-based) | Must be emulated via synthetic virtual packages (awkward for `provides: iface:display@1.2` + multi-provider priorities) | No native `install_if` / conditional requirement | Best-in-class prose conflict explanations (`uv`, Cargo) `[CODE pkg-pubgrub:README.md:44-77]` | **FALLBACK / ALTERNATIVE** — simpler/smaller if Soliton stays pure package-name semver; weaker than `resolvo` for OS-level `Provides`/`Conflicts`/interface negotiation (`R-MOD-4`) |
| **`libsolv`** (`openSUSE/libsolv`) | C | **BSD-3-Clause** `[DOC openSUSE/libsolv:LICENSE.BSD]` | ~50k+ C | CDCL SAT (RPM/ZYpp/DNF/conda) | Full OS-grade (`Provides`/`Obsoletes`/`Supplements`/`Recommends`) | Full | Mature | **REJECT** — C codebase (breaks Soliton P6 Rust-native system & host-testable simplicity); `resolvo` was explicitly built in Rust to supersede it `[CODE pkg-resolvo:README.md:48-56]` |
| **`apk` v3 `solver.c`** | C | **GPL-2.0-only** `[CODE pkg-apk-tools:src/solver.c:7]` | ~4k C (in 28.9k repo) | Forward-checking deductive | Full (`provider_priority`, virtuals) | `install_if` | Concise | **REJECT code (GPL-2.0)**; **ADAPT concepts** (provider priority, `install_if` for hardware-triggered driver packages!) |
| **`moss` `transaction.rs`** | Rust | MPL-2.0 | ~200 | Greedy BFS on `Dag` | Bare `(kind, name)` only — **NO version ranges** `[CODE pkg-aerynos-os-tools:moss/src/dependency.rs:18-21]` | None | Minimal | **REJECT** — cannot express `R-MOD-4` versioned interface floors/ceilings |
| **`pkg` (`pkgutils`)** | Rust | MIT | ~150 | Naive loop (`recursion=100`, panics) | None | None | Panics | **REJECT** |

**Modeling `R-MOD-4` (Versioned Interfaces) directly in `resolvo`**:
- Every Soliton component manifest declares `provides_interfaces = [{ name = "sol.display", version = "1.3.0", features = ["hdr", "vblank"] }]` and `requires_interfaces = [{ name = "sol.display", floor = "1.0.0", ceiling = "<2.0.0", features = ["vblank"] }]`.
- In `resolvo`, each interface capability maps to a `VersionSetUnion` of all packages providing a compatible `(version in [floor, ceiling), features ⊇ required_features)`! Thus **incompatible interface upgrades are rejected at solve time before a single byte is downloaded**, complementing runtime bind-time refusal (`R-MOD-4`) `[INFERRED]`.
- `ConditionalRequirement` in `resolvo` models `apk`'s `install_if` cleanly (e.g., auto-select `sol-driver-display-intel` when hardware-profile marker + `sol-compositor` are present) `[CODE pkg-resolvo:src/requirement.rs:27-32; INFERRED]`.

**Repository Metadata Format (aligned with ADR-022 refinement)**:
- Per `ADR-022` (2026-12-01 refinement): TOML is 32 MB/s (fast for individual manifests at ~30 µs), JSON is 278 MB/s, and a **pre-built compact binary index** removes parsing from the bulk query path entirely `[DOC /home/dimmus/soliton/docs/plan/18-decisions.md:546-558]`.
- Therefore:
  - **Source manifests & recipes**: **TOML** (`package.toml`, `manifest.toml`, `recipe.toml`) — human-inspectable, Taplo JSON-Schema validated, 14–20× faster than KDL, `no_std` parser available (`ADR-022`).
  - **Human-edited system package/profile intent** (optional desktop user view, like AerynOS `system-model.kdl`): **KDL** or **TOML** (TOML for machine-written `generation.toml` per F A35 + ADR-022; KDL only if exposed as user desktop config).
  - **Repository index on wire & disk (`repo.solidx`)**: **Signed compact binary index** (after `apk` v3 ADB / `.stone` `Repository` payload, e.g., `rkyv`/`zerocopy`-aligned or fixed TLV table + Zstd) wrapped in a **TUF-like signed metadata envelope** (`root.toml` + `snapshot.sig` + `repo.solidx` Ed25519 signature + expiry timestamp) for fast offline verification, zero-copy lookups, and freeze/rollback protection `[INFERRED]`.

### (d) Build System (`boulder` vs Nix vs `cookbook`)

| Dimension | Redox `cookbook` (MIT) | AerynOS `boulder` (MPL-2.0) | Nix Derivations (LGPL) | **Recommended Soliton `sol-forge` (`tools/forge`)** |
|---|---|---|---|---|
| Recipe format | `recipe.toml` (TOML) | `stone.yaml` (YAML — violates ADR-022) | `.nix` (Turing-complete lazy FP — violates F A35) | **Declarative `recipe.toml`** (TOML, ADR-022) with closed typed build templates (`cargo`, `workspace`, `cmake`, `meson`, `autotools`, `wasm-component`, `custom`) + explicit `[inputs]` pinned by SHA-256 / BLAKE3 / git commit |
| Build isolation (M0–M4 Linux host) | None (`bash -e` on host) | Rootless Linux namespaces (`CLONE_NEWUSER\|NEWNS\|NEWPID\|NEWIPC\|NEWUTS\|NEWNET` + `pivot_root`) via `crates/container` (680 LOC, MPL-2.0) | Linux namespaces + chroot store + zero network | **Adapt `crates/container` (MPL-2.0, 680 LOC)** for rootless hermetic builds on Linux host (`networking = false` during build; only declared build-dep CAS rootfs mounted read-only + tmpfs/overlay workdir) |
| Build isolation (M5 self-hosting on Soliton) | Native `bash` | Linux-only (`nix`/`nc` syscalls) | Linux/macOS only | **Native Soliton capability sandbox** (spawn builder component with empty handle table + read-only generation tree handle + writable build `VmObject`/dir handle + **no network capability** — cleaner and stronger than Linux namespaces!) `[INFERRED]` |
| Reproducibility | Weak (mtime rebuilds, no `SOURCE_DATE_EPOCH`) | Good (`SOURCE_DATE_EPOCH`, mtime restore, git pinning), but mutable host caches & non-bit-exact manifests (`emit.rs:163`) | Gold standard (pure env, normalized timestamps, path remapping) | **Strict**: `SOURCE_DATE_EPOCH=0` (or recipe commit epoch), `-Zremap-cwd-prefix` / `--remap-path-prefix` (F `claims/0028`), canonical sorted archive/manifest encoding, `cargo xtask build --twice` byte-identical gate (M3 quality gate `[DOC 16-principles-and-requirements.md:§6]`), optional opt-in cache layer strictly excluded from release/CI reproducible builds |
| Cross-compilation (M0–M4) vs Self-hosting (M5) | Cross-compiles via `redoxer` + `relibc` sysroot | Native-arch primarily (`architecture::host()`) | First-class `pkgsCross` (`buildPackages` vs `hostPackages`) | **Explicit `host_deps` vs `target_deps` split** (like Nix / `cookbook`'s `host:`/`target:` prefixes) targeting `x86_64-unknown-soliton` from Linux host in M0–M4; identical `recipe.toml` runs natively inside Soliton sandbox if M5 self-hosting (`R-APP-3`) is taken |
| Auto dependency extraction | ELF `DT_NEEDED` only | ELF `SONAME`/`DT_NEEDED`/`PT_INTERP`, pkg-config, CMake, Python, `/usr/bin` | Output path hash scanning (runtime closure discovery) | **Multi-scanner**: (1) Soliton compiled capability manifest (`provides_interfaces`/`requires_interfaces`), (2) WIT component imports/exports for `.wasm` packages (`wasmparser`), (3) ELF `DT_NEEDED`/`SONAME` for C/C++/`relibc` dynamic libs |

### (e) Soliton-Specific Build & Install Hooks

These four hooks differentiate Soliton from every Linux/Redox package manager and satisfy binding Soliton requirements:

1. **Capability Manifest Compilation & Identity Binding (`F A26`, `R-ABI-1`, `R-REL-1`)**:
   - At **build time** (`sol-forge`): compiles `manifest.toml` into a fixed-layout `#[repr(C)]` `sol_abi::manifest::Record`, runs the compile→decompile==source fixpoint check (F `A26`), verifies supervision completeness (`R-REL-1`: every driver/service declares restart policy, watchdog, speculation domain `F A23`, isolation profile `frame|fused|isolated|sandboxed`), and embeds the binary `Record` + `BLAKE3(Record || binary)` as the component identity in `.solpkg`.
   - At **install time** (`sol-pkg` transaction hook): verifies the `Record` layout checksum & signature, checks that no unprivileged package requests forbidden kernel/hardware capabilities (`PciDevice`, `Iommu`, `Resource`) without passing system policy, and stores the compiled `Record` into `/sol/store/manifests/<hash>.rec`. Nothing at runtime ever parses TOML (`F A26`, `17-architecture.md` §4.1).
2. **WebAssembly Component AOT Compilation (`R-ABI-2`, `ADR-015`)**:
   - Upstream `wasmtime` 51.0's `no_std` / lightweight runtime requires AOT-compiled `.cwasm` artefacts (`18-decisions.md` ADR-015, `20-reuse-map.md`).
   - `.solpkg` ships portable signed `.wasm` Component Model binaries + WIT interface declarations.
   - At **install time** (inside a **sandboxed, no-network, memory-capped transaction trigger** modeled on `moss`'s `TriggerScope::Transaction`, *never* trusting compiler input!): `sol-pkg` invokes `wasmtime` (`Engine::precompile_component`) targeting the host CPU baseline (`x86-64-v3`, ADR-017) with deterministic codegen flags, verifies WIT imports against `R-MOD-4`, and writes the compiled artefact into `/sol/store/aot/<cpu_sig>/<wasm_blake3>.cwasm` (with its hash recorded in the generation metadata).
   - If the host CPU microarchitecture changes (e.g., disk moved to another machine) or `wasmtime` runtime version upgrades, a system trigger re-precompiles all active Wasm components into a new generation cleanly `[INFERRED]`.
3. **IOMMU & Licence Boundary Enforcement (`R-SEC-2`, `F A33`, `16` §6)**:
   - **Build time**: `sol-forge` checks `SPDX` licence expressions against the workspace allow-list (`MIT`, `Apache-2.0`, `BSD-*`, `0BSD`, `MPL-2.0`, `Zlib`, `Unicode-3.0`) and enforces `F A33`: any package carrying a `GPL-*` or `LGPL-*` licence is **statically forbidden** from declaring `isolation = "frame"` or `isolation = "fused"` into a permissive domain — it *must* declare `isolation = "isolated"` (separate address space, ring-only IPC) and separate binary artifact.
   - **Install time**: `sol-pkg` refuses to activate any driver package declaring PCI/DMA device bindings unless its manifest sets `isolation = "isolated"` (or an explicitly allow-listed signed system domain) with `iommu = "required"` (`R-SEC-2`, `ADR-009`), preventing an unsigned or misconfigured driver from bypassing VT-d/AMD-Vi isolation `[INFERRED]`.
4. **Device-Binding Conflict & Topology Determinism Check (`F A41`, `ADR-009`)**:
   - Before activating a generation, `sol-pkg` validates across all enabled driver manifests in `tree.solgen` that no two active drivers claim the exact same `(pci_vendor, pci_device, class)` binding without an explicit priority/conflict resolution, preserving F `A41` ("topology is a function of manifests, never bus scan order") `[INFERRED]`.

---

## 5. Concrete "Take / Adapt / Build" Reuse Verdict

| Source | Artifact | Licence (verified) | Size | Verdict | Concrete Rationale & Action |
|---|---|---|---|---|---|
| **`prefix-dev/resolvo`** v0.12.2 | CDCL SAT dependency solver crate | **BSD-3-Clause** `[CODE pkg-resolvo:Cargo.toml]` | 11,304 LOC | **TAKE** (direct Cargo dependency / vendored) | Pure Rust, permissive BSD-3-Clause, supports `Requirement::Union` (virtual provides / R-MOD-4 versioned interfaces) and `ConditionalRequirement` (`install_if`), async lazy loading, good conflict diagnostics. Beats `pubgrub` for OS-level multi-provider graphs and avoids C `libsolv` / GPL `apk`. |
| **`nlfiedler/fastcdc-rs`** v5.0.0 | FastCDC v2020 content-defined chunker | **MIT** `[DOC fastcdc-rs:Cargo.toml]` | ~1.5k LOC | **TAKE** (direct Cargo dependency) | Pure Rust, zero mandatory deps, deterministic FastCDC 2016/2020 matching F `A36` deduplication goal. |
| **AerynOS `crates/container`** (`os-tools`) | Rootless Linux namespace sandbox (`CLONE_NEWUSER/NS/PID/NET` + `pivot_root`) | **MPL-2.0** `[CODE pkg-aerynos-os-tools:LICENSE.txt]` | 680 LOC | **ADAPT** (vendor into `tools/forge/` for Linux host builds M0–M4) | Clean, self-contained, battle-tested rootless builder isolation for Linux host cross-builds; MPL-2.0 file-level copyleft is compatible with Soliton's `20-reuse-map.md` Rule 2 (lives only in host build tool `tools/forge`, never linked into OS runtime). |
| **AerynOS `crates/vfs`** (`os-tools`) | In-memory VFS tree builder, symlink-dir redirect & conflict detector | **MPL-2.0** | 637 LOC | **ADAPT** (algorithm / crate if needed for POSIX tree conflict checking) | Solves cross-package path conflicts and symlinked-directory ordering cleanly in memory before committing a generation tree. |
| **AerynOS `crates/triggers`** (`os-tools`) | Declarative path-glob trigger engine (`before`/`after`, inhibitors) | **MPL-2.0** | 270 LOC | **ADAPT** (port design to TOML instead of YAML, per ADR-022) | Two-stage transaction (`tx.d`) vs system (`sys.d`) trigger model fits Soliton's Wasm AOT + manifest hooks cleanly; small enough (270 LOC) to rewrite cleanly in MIT/Apache-2.0 TOML. |
| **AerynOS `crates/stone` & `moss` & `boulder`** | `.stone` format, `moss` blitter/DB, `boulder` YAML recipes | **MPL-2.0** | 35k LOC total | **REJECT code; ADAPT ideas** | **Four blockers**: (1) `.stone` v1 has **zero cryptographic signatures** and uses non-cryptographic `xxh3_128`/`xxh3_64` for CAS/payloads; (2) `moss` full-tree hardlink/reflink blit takes 6–74 s per install and relies on Linux `FICLONE`+`RENAME_EXCHANGE` (absent in RedoxFS); (3) `moss` has no SAT solver or version ranges; (4) `boulder` uses YAML (forbidden by ADR-022) and Linux-only rootfs assumptions. **Keep**: separated Meta/Content/Index/Layout design, ELF auto-provider analysis idea, two-scope triggers, refcount GC. |
| **Redox `pkgar` / `pkgutils` / `cookbook`** | `.pkgar` archive, `pkg` CLI, `cookbook` builder | **MIT** `[CODE pkg-redox-pkgutils:LICENSE]` | 9.1k + 5.2k LOC | **REJECT code; ADAPT ideas** | Note: `20-reuse-map.md` tentatively listed `pkgar` for M4 ("needs a repository format"). Deep audit reveals deeper gaps: fixed 255-byte paths, FILE/SYMLINK only, LZMA2-only (no Zstd), no sub-file CDC, non-atomic per-file rename commit, unsigned `repo.toml`, panicking naive dep loop, unisolated `cookbook`. **Keep**: split `.head`/`.data` verification-first principle, Ed25519 + BLAKE3 trust primitives (`dryoc` / `blake3`), HTTP Range delta concept. |
| **F `generation` crate** (`iritur-f`) | Closed canonical generation tree, `fold::root`, `diff`, `select` | **Apache-2.0 OR MIT** `[CODE iritur-f:generation/src/lib.rs:1]` | 1,578 LOC | **ADAPT** (vendor & extend schema for packages + Wasm AOT + signed root) | Already `no_std`, canonical-enforced, host-tested, zero-eval (A35), directly produces `diff` for live component hot-swap (R-MOD-2) and boot-time `select` (R-SEC-1). |
| **Alpine `apk-tools` v3** | ADB binary format & `solver.c` | **GPL-2.0-only** `[CODE pkg-apk-tools:LICENSE]` | 28,909 C LOC | **REJECT code (GPL); ADAPT ideas** | Adopt signed-metadata-before-data block framing (`ADB_BLOCK_SIG`), unified binary index format, `provider_priority`, and `install_if` (via `resolvo` `ConditionalRequirement`). |
| **Soliton `sol-pkg` + `sol-forge`** | `.solpkg` codec, CAS + zero-blit generation service, TUF-style signed index, Soliton hooks | **MIT OR Apache-2.0** | ~5–8k LOC est. | **BUILD** | Core integration point uniting `resolvo`, `fastcdc`, Seekable-Zstd, BLAKE3, Ed25519, F's generation tree, `wasmtime` AOT, F `A26` manifests, and `sol-storage` Pager verification. |

---

## 6. Best-of-the-Best Architecture Recommendation for Soliton

### 6.1 Two Tools, One Shared Format Crate
1. **`sol-pkg-format` (`no_std` + `alloc` core, MIT OR Apache-2.0)**:
   - Shared wire/on-disk types for `.solpkg` (binary packages), `.solidx` (signed repository indexes), and `.solgen` (canonical generation trees, adapted from F `generation`).
   - **Crypto & hashing**: **Ed25519** signatures + **BLAKE3** everywhere (header, chunk IDs, manifest records, generation root hash). Zero non-cryptographic hashes in any trust/CAS path.
   - **Wire layout of `.solpkg`**:
     1. Fixed 64-byte header (`magic = b"\0slp"`, `format_ver = 1`, `flags`, `head_len`, `sig_len`, `data_len`, `head_blake3`).
     2. **Head section** (Zstd-compressed binary records, splittable as `.solhead`): typed package metadata (`name`, `version`, `arch`, `spdx_licenses`, `provides`, `depends`, `conflicts`, `install_if`, `interfaces` per R-MOD-4), embedded compiled capability `Record` (F A26) if component, `Layout` entries (full UTF-8 paths, dirs/files/symlinks/modes/chunk-list), and `ChunkIndex` (`(frame_idx, offset, len, blake3)`).
     3. **Signature section** (`SIG` block, after `apk` v3): 1+ Ed25519 signatures over `head_blake3` + key IDs (enables seamless key rotation).
     4. **Data section** (splittable as `.soldata`): deduplicated **FastCDC** chunks packed into **Seekable-Zstd** frames (`0x8F92EAB1` seek table). Enables single-stream fast installs *and* coalesced HTTP Range delta fetches for updates!
   - **Signed Repository Index (`repo.solidx` + `root.toml` + `snapshot.sig`)**:
     - Compact binary package index (ADR-022 refinement: zero bulk TOML/JSON parsing) signed with Ed25519 + expiry timestamp + snapshot version (TUF-style defense against downgrade, freeze, and mix-and-match attacks).

2. **`sol-pkg` (System Package & Generation Manager, `system/packages/`)**:
   - **Solver**: `resolvo` (BSD-3-Clause) over the binary index, modeling `R-MOD-4` versioned interfaces (`floor`/`ceiling`/`features`) as `VersionSetUnion` and hardware/optional companions (`install_if`) as `ConditionalRequirement`.
   - **CAS + Zero-Blit Generation Store**:
     - Stores verified BLAKE3 chunks in `/sol/store/chunks/`, compiled manifests in `/sol/store/manifests/`, and AOT `.cwasm` in `/sol/store/aot/<cpu_sig>/` on RedoxFS (with pre-header flush barrier, ADR-013).
     - **No 230k-hardlink blit storm**: `sol-storage` mounts/projects the active `generations/<N>/tree.solgen` directly as the read-only `/sol/sys` (and `/usr`) view, serving pages via kernel `Pager` with BLAKE3 verification on read (`composefs` semantics natively in Soliton's storage service!).
     - **Two-stage transactional activation**:
       - *Stage 1 (Transaction hooks, sandboxed, no network)*: verify signatures & BLAKE3 → compile/validate capability `Record` (`F A26`) → enforce licence/isolation (`F A33`) & IOMMU (`R-SEC-2`) rules → check device-binding uniqueness (`F A41`) → AOT-compile `.wasm` components via `wasmtime` (`ADR-015`).
       - *Stage 2 (Atomic publish & live apply)*: write canonical `tree.solgen` → `fsync` + RedoxFS flush barrier → atomically flip `refs/active` → diff `old_root` vs `new_root`:
         - If **only non-kernel components** changed: instruct `sol-supervisor` to stop/respawn affected places live (`R-MOD-2`, zero reboot).
         - If **kernel image** changed: atomically update signed UEFI/Limine boot slot (`R-SEC-1`, `R-MOD-6`) and flag reboot required.
     - **Power-cut testing**: Adapt F's `zone/tests/cut.rs` (`A38`) to cut power at every write barrier during `sol-pkg` commit (satisfying `R-STOR-2`'s 50+ interrupted-update acceptance test deterministically!).
     - **GC**: Mark-and-sweep from GC roots (`active`, `boot-default`, `pinned/*`, last $N$ generations, plus live component hashes from `sol-supervisor`).

3. **`sol-forge` (Hermetic Declarative Builder, `tools/forge/`)**:
   - **Recipes**: Strictly declarative **TOML** (`recipe.toml`, per ADR-022 — no YAML, no Turing-complete language). Explicitly separates `host_deps` and `target_deps` so the same recipe cross-compiles on Linux (M0–M4) and builds natively on Soliton (M5, `R-APP-3`).
   - **Isolation**: Adapts AerynOS `crates/container` (680 LOC, MPL-2.0) for rootless Linux namespace builds (`networking = false`) during M0–M4; uses Soliton's native capability sandbox (empty handle table, RO generation tree, no net cap) at M5.
   - **Reproducibility**: Enforces `SOURCE_DATE_EPOCH`, `-Zremap-cwd-prefix` / `--remap-path-prefix`, pinned input hashes, canonical archive/manifest sorting, and clean-cache double-build CI gate (`cargo xtask build --twice`, M3 gate).
   - **Auto-analysis**: Extracts `R-MOD-4` interface deps/provides from `manifest.toml`, WIT imports/exports from `.wasm`, and ELF `DT_NEEDED`/`SONAME` for `relibc` C/C++ packages.

### 6.2 Updating Soliton's Existing Reuse Map (`20-reuse-map.md`) & ADR-013
- **Recommended amendment to `20-reuse-map.md` and `ADR-013`**: Replace *"Redox `pkgar` package format and tooling (MIT) — needs a repository format"* with **`.solpkg` (owned, MIT OR Apache-2.0)** inspired by `pkgar`'s Ed25519+BLAKE3 split header, `.stone`'s separated typed payloads, `apk` v3's signed binary index block framing, and Seekable-Zstd + FastCDC (`fastcdc` MIT), paired with **`resolvo` (BSD-3-Clause)** for solving and **AerynOS `crates/container` (MPL-2.0)** adapted in `tools/forge/` for Linux-host hermetic builds. Keep Redox `pkgar` only as a design reference (not vendored code), because fixing `pkgar`'s 255-byte paths, LZMA2-only compression, missing dirs/metadata, non-atomic renames, and unsigned repo metadata is already a format rewrite `[INFERRED]`.

---

## 7. Not Verified

The following items were **not** verified from primary code or direct measurement in this study:
1. **Live runtime benchmarks of `sol-pkg` / `fastcdc` / Seekable-Zstd / `resolvo` vs `pubgrub`**: Nothing was compiled or benchmarked on this host; `fastcdc-rs`'s README publishes no throughput table `[DOC fastcdc-rs:README.md]`, and `resolvo` vs `libsolv` speed claims in `pkg-resolvo/README.md` (`"considerably faster than libsolv in large complex cases"`) are `[CLAIM pkg-resolvo:README.md:52]` without a bundled benchmark table.
2. **AerynOS `stone` v2 / `Ion` format**: Comments in `crates/stone/src/header/v1.rs:11` and `moss/src/dependency.rs:20-21` mention a planned future `stone` v2 / `Ion` format and richer versioned dependencies; no v2 implementation existed in `AerynOS/os-tools` at commit `6f8b44618c` (2026-11-26).
3. **`composefs` quantitative benchmark numbers**: `containers/composefs/README.md` contains no published benchmark numbers; specific `ostree fsck`/mount latency numbers from Red Hat blog posts were not fetched due to WebSearch rate limiting (HTTP 429) on two queries.
4. **OSTree exact `LICENSE` file and `bootc` repo**: OSTree's web docs attribute copyright to Red Hat without stating the SPDX identifier on the fetched page; `bootc` source was not cloned.
5. **Guix Scheme daemon / substitute server details**: Not directly inspected from source; Nix 2.36.0 manual pages were used as the representative functional-store reference.
6. **Redox `pkg` HTTP Range delta plans**: Whether Redox plans to wire `pkgar-repo`'s `PackageUrl` HTTP Range reader into `PkgarBackend::upgrade()` (which currently downloads full `.pkgar` files) was not checked against Redox issue trackers.
7. **`wasmtime` AOT compile time & memory footprint on desktop-sized Wasm components**: Must be measured at M4/M5 under `P1`/`P14` to tune transaction trigger resource caps.
