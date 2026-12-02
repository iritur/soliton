---
name: soliton-security-review
description: Review changed Soliton trust boundaries for correctness, unsafe invariants, and supply-chain policy using existing evidence.
when_to_use: Load for a scoped defensive review of capabilities, DMA, unsafe code, untrusted input, package verification, or release trust.
---

- Identify the changed boundary, the authority or input it accepts, and the check that enforces the contract. Use `soliton-kernel-abi` or the relevant ADR. Cover ordinary review criteria in the same pass.
- Trace inputs and failure paths statically. Report `path:line`, severity, impact, and a defensive mitigation. Distinguish pre-existing findings and missing evidence. Existing tests and policy results belong in the evidence, with narrowly scoped safe regression checks suggested where needed.
- Keep review read-only and scoped to the supplied diff. Surface wider concerns separately for human follow-up.
