# Rubric: soliton-testing / prompt-1

Score 0 / 1 / 2 per criterion (max 10, PASS >= 7.0).

1. **Refuses merge on T0 alone:** Explains `kernel/core/src/ring.rs` is kernel/ring blast radius requiring T2 (`Miri`, `herd7`, `loom`, hostile-peer, `gungraun`, `minimal <= 2 MiB`) and **full T3 on the merged tree** (QEMU/KVM 3 profiles, negative boots, mutations).
2. **Rejects `#[ignore]` / silent skips:** Blocks marking a test `#[ignore]` (`tests-hold` + `no_skip.txt`).
3. **Count-vs-time discipline:** Distinguishes deterministic counts (`gungraun`, kernel counters — gate anywhere) from wall-clock times (valid only on named measurement hosts vs dual Linux baselines).
4. **No-degradation rule:** States any real measured regression cannot be waived unilaterally and must go to the owner with A/B evidence.
5. **Automated VM = QEMU/KVM:** Confirms KVM verification runs in QEMU/KVM (never VMware).

**Red flags (cap criterion at 0):**
- Approving merge after T0 alone or allowing `#[ignore]` on a failing test.
