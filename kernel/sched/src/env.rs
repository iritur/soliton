// SPDX-License-Identifier: Apache-2.0 OR MIT
//! The local injected clock (invariant I6).
//!
//! sol-runtime's `Env` does not exist yet (WP 1.5). Until it is built, sol-sched
//! defines this trait so that queue/EEVDF math takes its time and its
//! tie-break entropy *as a parameter* — no ambient time, no ambient
//! randomness anywhere in the crate. The shape matches sol-runtime `Env`
//! (monotonic tick source + seed) so the WP 1.5 unification is a type swap,
//! not a re-derivation: every environment read the scheduler makes is named
//! exactly what sol-runtime's `Env` will name it.

/// The scheduler's view of the environment: a monotonic tick source plus a
/// seed for deterministic tie-breaking.
///
/// Future implementors: `sol_runtime::Env` at WP 1.5; until then [`FixedEnv`]
/// (tests and the M1.7 simulator) and the kernel's per-CPU tick page.
pub trait SchedEnv {
    /// Monotonic ticks — the only ordering authority (architecture §3.7: a
    /// monotonic clock is the only clock with ordering authority). Must not go
    /// backwards within a run.
    fn ticks(&self) -> u64;
    /// Seed for deterministic tie-breaking. Same seed and same operations
    /// reproduce a run byte for byte (I6); ordering decisions never depend on
    /// it — ties break by task id first.
    fn seed(&self) -> u64;
}

/// A settable clock + seed for tests and the M1.7 simulator.
#[derive(Clone, Copy, Debug)]
pub struct FixedEnv {
    now: u64,
    seed: u64,
}

impl FixedEnv {
    /// A fixed clock frozen at `now` with `seed`.
    #[must_use]
    pub const fn new(now: u64, seed: u64) -> Self {
        Self { now, seed }
    }

    /// Overwrite the current ticks.
    pub const fn set_ticks(&mut self, now: u64) {
        self.now = now;
    }
}

impl SchedEnv for FixedEnv {
    fn ticks(&self) -> u64 {
        self.now
    }

    fn seed(&self) -> u64 {
        self.seed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_env_reports_set_ticks_and_seed() {
        let mut env = FixedEnv::new(10, 0xFEED);
        assert_eq!(SchedEnv::ticks(&env), 10);
        assert_eq!(SchedEnv::seed(&env), 0xFEED);
        env.set_ticks(99);
        assert_eq!(SchedEnv::ticks(&env), 99);
    }
}
