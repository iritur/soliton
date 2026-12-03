// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Per-component memory accounts (ADR-008, F A21): every kernel object a
//! component causes to exist is charged to its account; exhaustion is a
//! local, deterministic refusal — never a global OOM and never a wait.
//!
//! Charges return linear credit tokens; refund is explicit, because the real
//! integration ties refunds to the owning handles ([`crate::own`]). A token
//! dropped without refund keeps the charge: leaked memory is a caller bug the
//! account correctly keeps counting.

use sol_abi::{ARGUMENT_INVALID_FIELD, INTERNAL_CORRUPT_STATE, RESOURCE_QUOTA_EXHAUSTED, SolError};

/// Kernel-side identity of a component's memory account (unique per component
/// in `sol-core`, WP 1.3). Credits carry this id so a refund against the wrong
/// account is refused instead of corrupting or underflowing its counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(pub u64);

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
/// ceilings, one counter per kind. Non-`Copy`/non-`Clone` so an account cannot
/// be aliased into diverging copies.
#[derive(Debug)]
pub struct MemoryAccount {
    id: AccountId,
    limits: AccountLimits,
    usage: Usage,
}

/// Linear proof that `frames` frames were charged to `account`. No `Copy` /
/// `Clone`: the charge is refunded exactly once, through the issuing account's
/// [`MemoryAccount::refund_frames`].
#[derive(Debug)]
pub struct FrameCredit {
    account: AccountId,
    frames: u64,
}

/// Linear proof that pinned frames were charged to `account` (same rules as
/// [`FrameCredit`]).
#[derive(Debug)]
pub struct PinnedCredit {
    account: AccountId,
    frames: u64,
}

/// Linear proof that one memory object was charged to `account`.
#[derive(Debug)]
pub struct ObjectCredit {
    account: AccountId,
}

impl FrameCredit {
    /// The issuing account.
    #[must_use]
    pub const fn account(&self) -> AccountId {
        self.account
    }

    /// The charged amount.
    #[must_use]
    pub const fn frames(&self) -> u64 {
        self.frames
    }
}

impl PinnedCredit {
    /// The issuing account.
    #[must_use]
    pub const fn account(&self) -> AccountId {
        self.account
    }

    /// The charged amount.
    #[must_use]
    pub const fn frames(&self) -> u64 {
        self.frames
    }
}

impl ObjectCredit {
    /// The issuing account.
    #[must_use]
    pub const fn account(&self) -> AccountId {
        self.account
    }
}

impl MemoryAccount {
    /// An account with an explicit identity and fixed ceilings.
    #[must_use]
    pub const fn new(id: AccountId, limits: AccountLimits) -> Self {
        Self {
            id,
            limits,
            usage: Usage {
                frames: 0,
                pinned: 0,
                objects: 0,
            },
        }
    }

    /// The account's identity.
    #[must_use]
    pub const fn id(&self) -> AccountId {
        self.id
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
        Ok(FrameCredit {
            account: self.id,
            frames,
        })
    }

    /// Refund a frame charge to its issuing account; returns the refunded
    /// amount. Refusal: credit issued by another account or exceeding current
    /// usage → `INTERNAL_CORRUPT_STATE`.
    pub fn refund_frames(&mut self, credit: FrameCredit) -> Result<u64, SolError> {
        if credit.account != self.id {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(credit.account.0 as u32));
        }
        let Some(next) = self.usage.frames.checked_sub(credit.frames) else {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(credit.frames as u32));
        };
        self.usage.frames = next;
        Ok(credit.frames)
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
        Ok(PinnedCredit {
            account: self.id,
            frames,
        })
    }

    /// Refund a pinned charge to its issuing account; returns the refunded
    /// amount. Refusal: credit issued by another account or exceeding current
    /// usage → `INTERNAL_CORRUPT_STATE`.
    pub fn refund_pinned(&mut self, credit: PinnedCredit) -> Result<u64, SolError> {
        if credit.account != self.id {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(credit.account.0 as u32));
        }
        let Some(next) = self.usage.pinned.checked_sub(credit.frames) else {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(credit.frames as u32));
        };
        self.usage.pinned = next;
        Ok(credit.frames)
    }

    /// Charge one memory object against the object ceiling.
    pub fn charge_object(&mut self) -> Result<ObjectCredit, SolError> {
        if self.usage.objects >= self.limits.objects {
            return Err(RESOURCE_QUOTA_EXHAUSTED.with_detail(0));
        }
        self.usage.objects += 1;
        Ok(ObjectCredit { account: self.id })
    }

    /// Refund an object charge to its issuing account. Refusal: credit issued
    /// by another account or zero live objects → `INTERNAL_CORRUPT_STATE`.
    pub fn refund_object(&mut self, credit: ObjectCredit) -> Result<(), SolError> {
        if credit.account != self.id {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(credit.account.0 as u32));
        }
        let Some(next) = self.usage.objects.checked_sub(1) else {
            return Err(INTERNAL_CORRUPT_STATE.with_detail(credit.account.0 as u32));
        };
        self.usage.objects = next;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account_with_id(id: u64) -> MemoryAccount {
        MemoryAccount::new(
            AccountId(id),
            AccountLimits {
                frames: 100,
                pinned_frames: 10,
                objects: 4,
            },
        )
    }

    fn account() -> MemoryAccount {
        account_with_id(1)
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
        assert_eq!(a.refund_frames(c2), Ok(40));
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
        a.refund_frames(f).unwrap();
        a.refund_pinned(p).unwrap();
        a.refund_object(o).unwrap();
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
        a.refund_frames(f).unwrap();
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
        a.refund_object(credits.pop().expect("credit exists"))
            .unwrap();
        a.charge_object().expect("freed slot");
        assert_eq!(a.usage().objects(), 4);
    }

    #[test]
    fn cross_account_refunds_are_refused_without_corrupting_usage() {
        let mut issuer = account_with_id(1);
        let mut other = account_with_id(2);

        let f = issuer.charge_frames(60).unwrap();
        let p = issuer.charge_pinned(5).unwrap();
        let o = issuer.charge_object().unwrap();
        assert_eq!(f.account(), AccountId(1));
        assert_eq!(p.account(), AccountId(1));
        assert_eq!(o.account(), AccountId(1));

        // Refunding into a fresh account (usage 0) refuses instead of underflowing.
        assert_eq!(
            other.refund_frames(f),
            Err(INTERNAL_CORRUPT_STATE.with_detail(1))
        );
        assert_eq!(
            other.refund_pinned(p),
            Err(INTERNAL_CORRUPT_STATE.with_detail(1))
        );
        assert_eq!(
            other.refund_object(o),
            Err(INTERNAL_CORRUPT_STATE.with_detail(1))
        );
        assert_eq!(other.usage(), Usage::default());
        assert_eq!(issuer.usage().frames(), 60);
        assert_eq!(issuer.usage().pinned(), 5);
        assert_eq!(issuer.usage().objects(), 1);

        // Even when the other account has usage >= credit, foreign refunds are refused.
        let _other_f = other.charge_frames(80).unwrap();
        let foreign_f = issuer.charge_frames(10).unwrap();
        assert_eq!(
            other.refund_frames(foreign_f),
            Err(INTERNAL_CORRUPT_STATE.with_detail(1))
        );
        assert_eq!(other.usage().frames(), 80);

        // Even if two accounts mistakenly share an id, checked_sub prevents underflow.
        let mut duplicate_id = account_with_id(1);
        let dup_f = issuer.charge_frames(10).unwrap();
        assert_eq!(
            duplicate_id.refund_frames(dup_f),
            Err(INTERNAL_CORRUPT_STATE.with_detail(10))
        );
        assert_eq!(duplicate_id.usage().frames(), 0);
    }

    #[test]
    fn replaying_the_same_sequence_yields_the_same_usage() {
        // Determinism: identical op sequences produce identical usage.
        let run = || {
            let mut a = account();
            let c = a.charge_frames(70).expect("fits");
            a.refund_frames(c).unwrap();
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
