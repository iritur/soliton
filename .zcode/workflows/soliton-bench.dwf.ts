/* zcode-workflow
description: "Soliton efficiency & no-degradation benchmark workflow (ADR-019): runs deterministic count gates and/or Linux baseline A/B benchmarks in an isolated worktree, checks for regressions, and publishes A/B evidence without waiving regressions."
whenToUse: "Evaluating an optimization, measuring Soliton against dual Linux baselines, or verifying a performance-sensitive change under ADR-019."
args:
  target_ref:
    type: string
    description: "Git ref or branch to benchmark against base"
    required: true
  base:
    type: string
    description: "Baseline git ref"
    default: main
  crate:
    type: string
    description: "Optional crate or benchmark package to measure (empty = workspace check + 19-bench/xtask)"
    default: ""
*/
// Scope: current-project — Soliton A/B efficiency measurement workflow (ADR-019).

interface MetricRow {
  /** Metric identifier, e.g. "xtask.loc" or "ring.noop_ns". */
  metric: string;
  /** Baseline measurement value. */
  baseline: number;
  /** Candidate measurement value. */
  candidate: number;
  /** Percentage delta ((candidate - baseline) / baseline * 100). */
  deltaPct: number;
  /** "improved" | "neutral" | "regressed". */
  status: "improved" | "neutral" | "regressed";
}

interface BenchAnalysis {
  /** "PASS" or "REGRESSION_STOP". */
  verdict: "PASS" | "REGRESSION_STOP";
  /** 2-3 sentences summarizing A/B findings. */
  conclusion: string;
  metrics: MetricRow[];
  verified: string[];
  notCovered: string[];
}

artifact.table("metrics", {
  title: "A/B Efficiency Comparison",
  key: "metric",
  columns: [
    { field: "metric", label: "Metric" },
    { field: "baseline", label: "Base" },
    { field: "candidate", label: "Candidate" },
    { field: "deltaPct", label: "Delta", unit: "%" },
    { field: "status", label: "Status" },
  ],
});

const baseRef = String(args.base ?? "main").trim();
const targetRef = String(args.target_ref).trim();
const crateArg = String(args.crate ?? "").trim();
const refSlug = targetRef.replace(/[^A-Za-z0-9_-]/g, "_").slice(0, 24) || "cand";
const wtBase = `../soliton-wt/bench-base-${refSlug}`;
const wtCand = `../soliton-wt/bench-cand-${refSlug}`;

phase("Prepare isolated baseline and candidate worktrees");
await world.run("git", ["worktree", "remove", "--force", wtBase]);
await world.run("git", ["worktree", "remove", "--force", wtCand]);
const a = await world.run("git", ["worktree", "add", "--detach", wtBase, baseRef]);
const b = await world.run("git", ["worktree", "add", "--detach", wtCand, targetRef]);
if (a.exitCode !== 0 || b.exitCode !== 0) {
  throw new Error(`Worktree creation failed:\n${a.stderr}\n${b.stderr}`);
}

phase("Run deterministic counts and host benchmark checks");
const tester = agent("Benchmark Tester", {
  system:
    "Follow .zcode/agents/soliton-tester.md strictly. Read-only on code. Run identical commands on both " +
    "worktrees, preserve raw distributions (p50/p95/p99 or exact counts), and never hide variance or regressions.",
});
const rawData = await tester.ask(
  `Compare baseline worktree ${wtBase} (${baseRef}) vs candidate worktree ${wtCand} (${targetRef}).\n` +
    `Target crate filter: ${crateArg || "(default: cargo xtask doctor/selftest + workspace bench targets)"}.\n` +
    `Run identical deterministic count checks and any available microbenchmarks on both trees and report raw outputs.`,
);

phase("Analyze A/B evidence against no-degradation rule");
const analyst = agent("Benchmark Analyst", {
  system:
    "Independent read-only performance analyst. Enforce Soliton P1/P14/ADR-019: counts gate anywhere, " +
    "wall-clock times require named host context. Any measured regression returns REGRESSION_STOP.",
});
const analysis = await analyst.ask<BenchAnalysis>(
  `Analyze these raw A/B outputs (base=${baseRef}, candidate=${targetRef}):\n${rawData}`,
);

for (const row of analysis.metrics) {
  report(row, "metrics");
}

await artifact.markdown(
  "report",
  [
    `# Soliton A/B Efficiency Report (${analysis.verdict})`,
    "",
    `- **Run ID:** \`${run.id}\``,
    `- **Base:** \`${baseRef}\` vs **Candidate:** \`${targetRef}\``,
    "",
    `## Conclusion`,
    analysis.conclusion,
    "",
    `## Metrics`,
    "| Metric | Base | Candidate | Delta % | Status |",
    "|---|---:|---:|---:|---|",
    ...analysis.metrics.map(
      (m) => `| ${m.metric} | ${m.baseline} | ${m.candidate} | ${m.deltaPct.toFixed(2)}% | ${m.status} |`,
    ),
    "",
    `## Not Covered`,
    ...(analysis.notCovered.length > 0 ? analysis.notCovered.map((x) => `- ${x}`) : ["- none"]),
  ].join("\n"),
  {
    title: "A/B Efficiency Report",
    description: `${analysis.verdict}: ${analysis.conclusion.slice(0, 180)}`,
    primary: true,
  },
);

return analysis;
