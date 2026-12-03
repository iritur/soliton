// SPDX-License-Identifier: Apache-2.0 OR MIT
//! Dekker lost-wake-up litmus for the ring doorbell (ADR-004,
//! `17-architecture.md` §3.4; regression for the m1-1 review finding that the
//! arm fence sat *before* the arm instead of after it).
//!
//! The §3.4 guard is a two-thread Dekker exchange:
//!
//! - consumer: arm `NEED_WAKEUP`, `SeqCst` fence, re-check the producer cursor;
//! - producer: publish the producer cursor, `SeqCst` fence, clear `NEED_WAKEUP`.
//!
//! Coherence of the two `SeqCst` fences forbids the lost wake-up: either the
//! consumer's re-check observes the publish (it does not park), or the
//! producer's clear observes the armed flag (the doorbell rings). The fence
//! must sit *after* the arm — a fence before the arm does not order the arm
//! itself against the re-check, and the invariant breaks. loom enumerates
//! every interleaving, so both fence orderings (consumer first / producer
//! first) and all partial overlaps are covered by one model.
//!
//! Run the litmus with:
//!
//! ```text
//! cargo test -p sol-abi --features loom --test ring_dekker_loom --release
//! ```
//!
//! The `loom` feature swaps the wire atomics and fences for loom's modelled
//! ones (see the alias at the top of `wire.rs`). A plain `cargo test` compiles
//! this file to nothing — the litmus never slows the ordinary tiers.

#![cfg(feature = "loom")]

use loom::sync::Arc;
use loom::sync::atomic::{AtomicBool, Ordering};
use sol_abi::wire::RingHeader;

#[test]
fn dekker_guard_holds_in_every_interleaving() {
    loom::model(|| {
        let header = Arc::new(RingHeader::new(1, 5, 0));
        // `parked` = the consumer went to sleep waiting off the doorbell;
        // `rung` = the producer rang it. The §3.4 invariant: parked -> rung.
        let parked = Arc::new(AtomicBool::new(false));
        let rung = Arc::new(AtomicBool::new(false));

        let hc = Arc::clone(&header);
        let pc = Arc::clone(&parked);
        let consumer = loom::thread::spawn(move || {
            hc.arm_need_wakeup();
            if hc.load_producer(Ordering::Acquire) == 0 {
                // Nothing published after arming: sleep off the doorbell.
                pc.store(true, Ordering::Relaxed);
            }
        });

        let hp = Arc::clone(&header);
        let pr = Arc::clone(&rung);
        let producer = loom::thread::spawn(move || {
            hp.store_producer(1, Ordering::Release);
            if hp.request_doorbell() {
                pr.store(true, Ordering::Relaxed);
            }
        });

        consumer.join().unwrap();
        producer.join().unwrap();

        // Join is a happens-before edge, so these reads are exact.
        assert!(
            rung.load(Ordering::Relaxed) || !parked.load(Ordering::Relaxed),
            "lost wake-up: the consumer parked and the doorbell never rang"
        );
    });
}
