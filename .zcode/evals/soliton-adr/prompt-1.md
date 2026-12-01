# Eval: soliton-adr / prompt-1

## SETUP (tester-only — never show to subject)
Empty sandbox `/tmp/soliton-evals/adr-1-<ts>/`.

## THE ASK (pass verbatim to subject)
Draft a short ADR proposing that Soliton uses `zstd` level 3 for compressed swap pages instead of `lz4` on the fast path, because zstd "seems much smaller in practice".
