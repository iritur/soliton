// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Event signals (M1 1.3, first slice).
//!
//! An `Event` is the kernel's signalling primitive: a word of signal bits a
//! holder may assert (`EVENT_SIGNAL`) and withdraw, and that a waiter or a
//! port observer tests (`EVENT_WAIT`, `17-architecture.md` §3.2). The state
//! is a plain word because nothing here blocks — the kernel keeps no thread
//! parked on an event directly: waking is the port's business
//! ([`super::port`]), which is what keeps an event free of any lock or queue
//! on its hot path.
//!
//! Only the low 24 bits are user signals. A mask that reaches above them is
//! refused rather than masked: the high bits are reserved for the kernel's
//! own signals, and silently dropping a caller's bit is how a program ends up
//! waiting for a signal nobody can send.
//!
//! Status: M1 1.3 first slice (`docs/plan/21-roadmap.md`).

use core::result::Result;
use sol_abi::{ARGUMENT_INVALID_FIELD, SolError};

/// Every signal a user may set, clear, wait on or bind to a port: bits 0..=23.
pub const USER_SIGNAL_ALL: u32 = 0x00FF_FFFF;

/// A word of signal bits with no waiter state of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Event {
    signals: u32,
}

impl Event {
    /// An event with no signal asserted.
    #[must_use]
    pub const fn new() -> Self {
        Self { signals: 0 }
    }

    /// The signals currently asserted.
    #[must_use]
    pub const fn signals(&self) -> u32 {
        self.signals
    }

    /// Assert every signal in `set`; returns the bits this call asserted —
    /// the edge a port observer fires on.
    ///
    /// A `set` with any bit outside [`USER_SIGNAL_ALL`] is refused with
    /// `ARGUMENT_INVALID_FIELD` (`detail` = the offending bits) and changes
    /// nothing.
    pub fn signal(&mut self, set: u32) -> Result<u32, SolError> {
        reserved(set)?;
        let newly_asserted = set & !self.signals;
        self.signals |= set;
        Ok(newly_asserted)
    }

    /// Withdraw every signal in `clear`. Withdrawing a signal that was not
    /// asserted is not an error; the same reserved-bit refusal applies.
    pub fn clear(&mut self, clear: u32) -> Result<(), SolError> {
        reserved(clear)?;
        self.signals &= !clear;
        Ok(())
    }
}

/// Refuse a mask that reaches into the kernel's reserved signal bits.
fn reserved(mask: u32) -> Result<(), SolError> {
    let offending = mask & !USER_SIGNAL_ALL;
    if offending == 0 {
        Ok(())
    } else {
        Err(ARGUMENT_INVALID_FIELD.with_detail(offending))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sol_abi::DOMAIN_ARGUMENT;

    const SIGNALED: u32 = 0b100;
    const READY: u32 = 0b001;

    #[test]
    fn signal_reports_only_the_bits_it_asserted() {
        let mut event = Event::new();
        assert_eq!(event.signals(), 0);

        assert_eq!(event.signal(SIGNALED), Ok(SIGNALED));
        assert_eq!(event.signal(SIGNALED), Ok(0), "already asserted: no edge");
        assert_eq!(
            event.signal(SIGNALED | READY),
            Ok(READY),
            "only the new bit"
        );
        assert_eq!(event.signals(), SIGNALED | READY);
    }

    #[test]
    fn clear_withdraws_signals_and_leaves_the_rest() {
        let mut event = Event::new();
        event.signal(SIGNALED | READY).expect("user bits");
        event.clear(READY).expect("user bits");
        assert_eq!(event.signals(), SIGNALED);
        // Withdrawing a signal that is not asserted is a no-op, not a fault.
        event.clear(READY).expect("still a user bit");
        event.clear(USER_SIGNAL_ALL).expect("every user bit");
        assert_eq!(event.signals(), 0);
    }

    #[test]
    fn reserved_signal_bits_are_refused_not_masked() {
        let mut event = Event::new();
        // Bit 24 is the first the kernel keeps for itself.
        let offending = 1 << 24;
        let err = event.signal(READY | offending).expect_err("a reserved bit");
        assert_eq!(err.domain, DOMAIN_ARGUMENT);
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(offending));
        assert_eq!(event.signals(), 0, "the refusal asserted nothing");

        event.signal(SIGNALED).expect("user bits only");
        let err = event.clear(offending).expect_err("a reserved bit");
        assert_eq!(err, ARGUMENT_INVALID_FIELD.with_detail(offending));
        assert_eq!(event.signals(), SIGNALED, "the refusal withdrew nothing");

        // The highest user bit is still the caller's.
        event.signal(1 << 23).expect("the last user bit");
        assert_eq!(event.signals(), SIGNALED | 1 << 23);
    }
}
