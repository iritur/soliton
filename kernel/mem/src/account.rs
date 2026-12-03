// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Per-component memory accounts (ADR-008, F A21): every kernel object a
//! component causes to exist is charged to its account; exhaustion is a
//! local, deterministic refusal — never a global OOM and never a wait.
//!
//! Charges return linear credit tokens; refund is explicit, because the real
//! integration ties refunds to the owning handles ([`crate::own`]). A token
//! dropped without refund keeps the charge: leaked memory is a caller bug the
//! account correctly keeps counting.

use sol_abi::{ARGUMENT_INVALID_FIELD, RESOURCE_QUOTA_EXHAUSTED, SolError};

/// Ceilings for one component's memory consumption.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountLimits {
    /// Maximum chargeable frames (any kind of backing).
    pub frames: u64,
    /// Maximum concurrently pinned frames.
    pub pinned_frames: u64,
    /// Maximum live memory objects.
    pub objects: u64,
}

/// Current consumption per kind.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    /// Frames currently charged (paged, contiguous, physical, pager-backed).
    frames: u64,
    /// Frames currently pinned.
    pinned: u64,
    /// Objects currently charged.
    objects: u64,
}

impl Usage {
    /// Charged frames across all kinds.
    #[must_use]
    pub const fn frames(&self) -> u64 {
        self.frames
    }

    /// Pinned frames.
    #[must_use]
    pub const fn pinned(&self) -> u64 {
        self.pinned
    }

    /// Live objects.
    #[must_use]
    pub const fn objects(&self) -> u64 {
        self.objects
    }
}

/// One component's memory account: deterministic charge/refund against fixed
/// ceilings, one counter per kind.
#[derive(Clone, Copy, Debug)]
pub struct MemoryAccount {
    limits: AccountLimits,
    usage: Usage,
}

/// Linear proof that `frames` frames were charged to an account. No `Copy` /
/// `Clone`: the charge is refunded exactly once, through
/// [`MemoryAccount::refund_frames`].
#[derive(Debug)]
pub struct FrameCredit {
    frames: u64,
}

/// Linear proof that pinned frames were charged (same rules as
/// [`FrameCredit`]).
#[derive(Debug)]
pub struct PinnedCredit {
    frames: u64,
}

/// Linear proof that one memory object was charged.
#[derive(Debug)]
pub struct ObjectCredit {
    // One object; the field-less token documents the charge.
}

impl FrameCredit {
    /// The charged amount.
    #[must_use]
    pub const fn frames(&self) -> u64 {
        self.frames
    }
}

impl PinnedCredit {
    /// The charged amount.
    #[must_use]
    pub const fn frames(&self) -> u64 {
        self.frames
    }
}

impl MemoryAccount {
    /// An account with fixed ceilings.
    #[must_use]
    pub const fn new(limits: AccountLimits) -> Self {
        Self {
            limits,
            usage: Usage {
                frames: 0,
                pinned: 0,
                objects: 0,
            },
        }
    }

    /// The ceilings.
    #[must_use]
    pub const fn limits(&self) -> AccountLimits {
        self.limits
    }

    /// Current consumption.
    #[must_use]
    pub const fn usage(&self) -> Usage {
        self.usage
    }

    /// Charge `frames` frames against the frame ceiling.
    ///
    /// Refusals (deterministic): zero → `ARGUMENT_INVALID_FIELD`; beyond the
    /// ceiling → `RESOURCE_QUOTA_EXHAUSTED` whose detail is the *remaining*
    /// chargeable amount — the caller's next question.
    pub fn charge_frames(&mut self, frames: u64) -> Result<FrameCredit, SolError> {
        if frames == 0 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(0));
        }
        let remaining = self.limits.frames - self.usage.frames;
        if frames > remaining {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(remaining as u32));
        }
        self.usage.frames += frames;
        Ok(FrameCredit { frames })
    }

    /// Refund a frame charge; returns the refunded amount.
    pub fn refund_frames(&mut self, credit: FrameCredit) -> u64 {
        self.usage.frames -= credit.frames;
        credit.frames
    }

    /// Charge pinned frames against the pinned ceiling (same refusal rules as
    /// [`MemoryAccount::charge_frames`]).
    pub fn charge_pinned(&mut self, frames: u64) -> Result<PinnedCredit, SolError> {
        if frames == 0 {
            return Err(ARGUMENT_INVALID_FIELD.with_detail(0));
        }
        let remaining = self.limits.pinned_frames - self.usage.pinned;
        if frames > remaining {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(remaining as u32));
        }
        self.usage.pinned += frames;
        Ok(PinnedCredit { frames })
    }

    /// Refund a pinned charge; returns the refunded amount.
    pub fn refund_pinned(&mut self, credit: PinnedCredit) -> u64 {
        self.usage.pinned -= credit.frames;
        credit.frames
    }

    /// Charge one memory object against the object ceiling.
    pub fn charge_object(&mut self) -> Result<ObjectCredit, SolError> {
        if self.usage.objects >= self.limits.objects {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(0));
        }
        self.usage.objects += 1;
        Ok(ObjectCredit {})
    }

    /// Refund an object charge.
    pub fn refund_object(&mut self, credit: ObjectCredit) {
        self.usage.objects -= 1;
        let ObjectCredit {} = credit; // consume the token: no silent reuse
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> MemoryAccount {
        MemoryAccount::new(AccountLimits {
            frames: 100,
            pinned_frames: 10,
            objects: 4,
        })
    }

    #[test]
    fn charge_up_to_the_ceiling_then_refusal_with_remaining() {
        let mut a = account();
        let c1 = a.charge_frames(60).expect("within ceiling");
        assert_eq!(a.usage().frames(), 60);
        // 40 left: a 41-frame charge is refused with detail = 40.
        assert_eq!(
            a.charge_frames(41).err(),
            Some(RESOURCE_QUOTA_EXHAUSTED.with_detail(40)),
            "the detail answers: how much could I have charged?"
        );
        // Exactly the remainder succeeds.
        let c2 = a.charge_frames(40).expect("exactly the remainder");
        assert_eq!(a.usage().frames(), 100);
        // Nothing left.
        assert_eq!(
            a.charge_frames(1).err(),
            Some(RESOURCE_QUOTA_EXHAUSTED.with_detail(0))
        );

        // Refund restores, deterministically.
        assert_eq!(a.refund_frames(c2), 40);
        assert_eq!(a.usage().frames(), 60);
        let c3 = a.charge_frames(40).expect("restored ceiling");
        let _ = c1;
        let _ = c3;
    }

    #[test]
    fn zero_charges_are_refused() {
        let mut a = account();
        assert_eq!(
            a.charge_frames(0).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(0))
        );
        assert_eq!(
            a.charge_pinned(0).err(),
            Some(ARGUMENT_INVALID_FIELD.with_detail(0))
        );
        assert_eq!(a.usage(), Usage::default());
    }

    #[test]
    fn kinds_are_charged_independently() {
        let mut a = account();
        let f = a.charge_frames(100).expect("frames full");
        let p = a.charge_pinned(10).expect("pinned independent of frames");
        let o = a.charge_object().expect("objects independent of frames");
        assert_eq!(a.usage().frames(), 100);
        assert_eq!(a.usage().pinned(), 10);
        assert_eq!(a.usage().objects(), 1);
        a.refund_frames(f);
        a.refund_pinned(p);
        a.refund_object(o);
        assert_eq!(a.usage(), Usage::default());
    }

    #[test]
    fn pinned_ceiling_is_separate_from_frames() {
        let mut a = account();
        a.charge_pinned(10).expect("pinned full");
        assert_eq!(
            a.charge_pinned(1).err(),
            Some(RESOURCE_QUOTA_EXHAUSTED.with_detail(0)),
            "pinned ceiling is independent of the (larger) frame ceiling"
        );
        // And vice versa: full frames don't block a 1-frame pin.
        let f = a.charge_frames(100).expect("frames ceiling independent");
        a.refund_frames(f);
    }

    #[test]
    fn object_ceiling_counts_live_objects() {
        let mut a = account();
        let mut credits = CreditLog::new();
        for _ in 0..4 {
            credits.push(a.charge_object().expect("within the 4-object ceiling"));
        }
        assert_eq!(
            a.charge_object().err(),
            Some(RESOURCE_QUOTA_EXHAUSTED.with_detail(0))
        );
        // Refund one credit: a slot frees and one more charge fits.
        a.refund_object(credits.pop().expect("credit exists"));
        a.charge_object().expect("freed slot");
        assert_eq!(a.usage().objects(), 4);
    }

    #[test]
    fn replaying_the_same_sequence_yields_the_same_usage() {
        // Determinism: identical op sequences produce identical usage.
        let run = || {
            let mut a = account();
            let c = a.charge_frames(70).expect("fits");
            a.refund_frames(c);
            let p = a.charge_pinned(5).expect("fits");
            let o = a.charge_object().expect("fits");
            let _token_pair = (p, o); // kept charged while usage is read
            (a.usage(), a.limits())
        };
        assert_eq!(run(), run());
    }

    /// Fixed-capacity credit log; tests stay allocation-free in `no_std`.
    struct CreditLog {
        buf: [Option<ObjectCredit>; 8],
        len: usize,
    }
    impl CreditLog {
        const fn new() -> Self {
            Self {
                buf: [const { None }; 8],
                len: 0,
            }
        }
        fn push(&mut self, c: ObjectCredit) {
            self.buf[self.len] = Some(c);
            self.len += 1;
        }
        fn pop(&mut self) -> Option<ObjectCredit> {
            if self.len == 0 {
                return None;
            }
            self.len -= 1;
            self.buf[self.len].take()
        }
    }
}
