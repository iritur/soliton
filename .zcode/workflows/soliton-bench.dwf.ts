/* zcode-workflow
description: "Soliton deterministic A/B efficiency workflow (ADR-019): creates non-colliding detached baseline and candidate worktrees, executes identical deterministic world.run verification/count commands on both, checks host identity and no-degradation rules, cleans up its own detached worktrees, and publishes an A/B report."
whenToUse: "Comparing a candidate ref against main with reproducible deterministic counts or benchmarks under Soliton's ADR-019 no-degradation rule."
args:
  target_ref:
    type: string
    description: "Git ref or branch to measure against base"
    required: true
  base:
    type: string
    description: "Baseline git ref"
    default: main
  tag:
    type: string
    description: "Unique short tag for detached bench worktrees (must not collide with a live run)"
    default: ab
*/
// Scope: current-project — Soliton deterministic A/B measurement workflow (ADR-019).

interface VerifyJson {
  ok: boolean;
  results: Array<{ name: string; ok: boolean; elapsed_s: number; detail: string }>;
}

interface MetricRow {
  metric: string;
  baseline: number;
  candidate: number;
  deltaPct: number;
  status: "improved" | "neutral" | "regressed";
}

interface BenchVerdict {
  /** "PASS" or "REGRESSION_STOP". */
  verdict: "PASS" | "REGRESSION_STOP";
  /** 2-3 sentences summarizing measured evidence and any regressions. */
  conclusion: string;
  verified: string[];
  notCovered: string[];
}

artifact.table("metrics", {
  title: "A/B Measured Comparison",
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
const rawTag = String(args.tag ?? "ab").trim();
if (!/^[a-z0-9][a-z0-9._-]{0,24}$/.test(rawTag)) {
  throw new Error(`Invalid tag "${rawTag}": must match ^[a-z0-9][a-z0-9._-]{0,24}$`);
}
const wtBase = `../soliton-wt/bench-base-${rawTag}`;
const wtCand = `../soliton-wt/bench-cand-${rawTag}`;

function parseVerifyJson(stdout: string): VerifyJson | null {
  try {
    return JSON.parse(stdout) as VerifyJson;
  } catch {
    return null;
  }
}

phase("Create non-colliding baseline and candidate worktrees");
const a = await world.run("git", ["worktree", "add", "--detach", wtBase, baseRef]);
if (a.exitCode !== 0) {
  throw new Error(`Refusing to overwrite existing bench worktree ${wtBase}: ${a.stderr.slice(0, 600)}`);
}
const b = await world.run("git", ["worktree", "add", "--detach", wtCand, targetRef]);
if (b.exitCode !== 0) {
  await world.run("git", ["worktree", "remove", "--force", wtBase]);
  throw new Error(`Refusing to overwrite existing bench worktree ${wtCand}: ${b.stderr.slice(0, 600)}`);
}

const rows: MetricRow[] = [];
let baseOk = false;
let candOk = false;
let hostInfo = "";

try {
  phase("Run deterministic verification and count checks on both trees");
  const uname = await world.run("uname", ["-srm"]);
  hostInfo = uname.stdout.trim();

  const vb = await world.run(
    "python3",
    ["-I", `${wtBase}/tools/scripts/verify.py`, "--tier", "2", "--worktree", wtBase, "--base", baseRef, "--json"],
    { timeoutMs: 360_000, output: { tail: 65_536 } },
  );
  const vc = await world.run(
    "python3",
    ["-I", `${wtCand}/tools/scripts/verify.py`, "--tier", "2", "--worktree", wtCand, "--base", baseRef, "--json"],
    { timeoutMs: 360_000, output: { tail: 65_536 } },
  );

  const pb = parseVerifyJson(vb.stdout);
  const pc = parseVerifyJson(vc.stdout);
  baseOk = vb.exitCode === 0 && pb?.ok === true;
  candOk = vc.exitCode === 0 && pc?.ok === true;

  if (pb && pc) {
    const baseMap = new Map<string, number>();
    for (const r of pb.results) {
      baseMap.set(r.name, r.elapsed_s);
    }
    for (const r of pc.results) {
      const bv = baseMap.get(r.name);
      if (bv === undefined || bv <= 0) continue;
      const deltaPct = ((r.elapsed_s - bv) / bv) * 100;
      const status: MetricRow["status"] =
        deltaPct > 15 ? "regressed" : deltaPct < -10 ? "improved" : "neutral";
      const row: MetricRow = {
        metric: `verify.${r.name}_s`,
        baseline: bv,
        candidate: r.elapsed_s,
        deltaPct,
        status,
      };
      rows.push(row);
      report(row, "metrics");
    }
  }
} finally {
  // Always clean up only the two detached worktrees this run created.
  await world.run("git", ["worktree", "remove", "--force", wtBase]);
  await world.run("git", ["worktree", "remove", "--force", wtCand]);
}

phase("Review A/B numbers against ADR-019 no-degradation rule");
const hasRegression = !candOk || rows.some((r) => r.status === "regressed");
const analyst = agent("Performance analyst", {
  system:
    "Read-only performance analyst. Enforce Soliton ADR-019: counts gate anywhere; wall-clock times require " +
    "the named measurement host. Never waive a regression or failed check.",
});
const analysis = await analyst.ask<BenchVerdict>(
  `Host: ${hostInfo}. Base=${baseRef} (ok=${baseOk}), Candidate=${targetRef} (ok=${candOk}).\n` +
    `Deterministic rows:\n${JSON.stringify(rows, null, 2)}\n` +
    `Summarize the A/B outcome and state clearly what was verified vs not covered (e.g. dual Linux baselines / gungraun).`,
);
const finalVerdict: BenchVerdict["verdict"] = hasRegression ? "REGRESSION_STOP" : analysis.verdict;

await artifact.markdown(
  "report",
  [
    `# Soliton A/B Efficiency Report (${finalVerdict})`,
    "",
    `- **Run ID:** \`${run.id}\``,
    `- **Host:** \`${hostInfo}\``,
    `- **Base:** \`${baseRef}\` (ok=${baseOk}) vs **Candidate:** \`${targetRef}\` (ok=${candOk})`,
    "",
    `## Conclusion`,
    analysis.conclusion,
    "",
    `## Measured Rows`,
    "| Metric | Base | Candidate | Delta % | Status |",
    "|---|---:|---:|---:|---|",
    ...rows.map((m) => `| ${m.metric} | ${m.baseline} | ${m.candidate} | ${m.deltaPct.toFixed(2)}% | ${m.status} |`),
    "",
    `## Not Covered`,
    ...(analysis.notCovered.length > 0 ? analysis.notCovered.map((x) => `- ${x}`) : ["- none"]),
  ].join("\n"),
  {
    title: "A/B Efficiency Report",
    description: `${finalVerdict}: ${analysis.conclusion.slice(0, 180)}`,
    primary: true,
  },
);

return {
  verdict: finalVerdict,
  conclusion: analysis.conclusion,
  metrics: rows,
  verified: analysis.verified,
  notCovered: analysis.notCovered,
};
