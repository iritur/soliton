/* zcode-workflow
description: "Gated single-task workflow for Soliton: validates task_id, creates an isolated git worktree under ../soliton-wt/<task_id>, verifies the baseline inside the worktree, implements with logical commits, runs deterministic verify.py T2 gates in a bounded fix loop, performs read-only review with per-finding independent confirmation (re-running full T2 after any review fix), verifies read-only diff integrity, and delivers a strict gate verdict + primary markdown report."
whenToUse: "One bounded Soliton feature, bug fix, or optimization that needs isolated worktree execution, independent review/confirmation, and a strict gate verdict. Use soliton-studio for multi-task delivery."
args:
  task_id:
    type: string
    description: "File-safe slug (lowercase letters, digits, dot, dash, underscore) for ../soliton-wt/<task_id>"
    required: true
  task:
    type: string
    description: "Task specification and acceptance criteria"
    required: true
  base:
    type: string
    description: "Base git ref to branch the worktree from"
    default: main
*/
// Scope: current-project — Soliton gated single-task workflow (ADR-020, ADR-024, ADR-025).

interface ImplSummary {
  /** 2-3 sentences explaining what was implemented and committed. */
  summary: string;
  /** Workspace-relative paths modified or created. */
  changedFiles: string[];
  /** Commit hashes created inside the worktree. */
  commits: string[];
  /** Highest-risk area the reviewer should focus on. */
  reviewFocus: string;
}

interface Finding {
  /** Workspace-relative path with line: "kernel/abi/src/lib.rs:14". */
  where: string;
  /** One sentence describing the defect. */
  what: string;
  /** Quoted lines or command output proving the defect. */
  evidence: string;
  /** Severity: reserve "high" for UB, security, data loss, or regression. */
  severity: "low" | "medium" | "high";
}

interface ReviewResult {
  /** "approve" or "changes_requested". */
  verdict: "approve" | "changes_requested";
  /** One short paragraph summarizing review quality and blockers. */
  summary: string;
  findings: Finding[];
}

interface Confirmation {
  /** True only when reproduced from cited evidence alone. */
  holds: boolean;
  /** True when the issue already existed at the base ref. */
  preexisting: boolean;
  /** 1-2 sentences explaining the verification. */
  reason: string;
}

interface ConfirmedFinding extends Finding {
  status: "verified" | "unconfirmed";
  preexisting: boolean;
  disposition: "fixed" | "refuted" | "pre-existing" | "open";
}

interface GateVerdict {
  /** Final gate outcome. */
  verdict: "READY" | "NOT_READY" | "BLOCKED" | "NEEDS_REDESIGN";
  /** 2-3 sentences stating the conclusion and any blockers. */
  conclusion: string;
  /** Concrete commands and checks verified. */
  verified: string[];
  /** Anything not checked and why. */
  notCovered: string[];
}

artifact.table("stages", {
  title: "Task stage progress",
  key: "stage",
  columns: [
    { field: "stage", label: "Stage" },
    { field: "status", label: "Status" },
    { field: "detail", label: "Detail" },
  ],
});

const rawTaskId = String(args.task_id).trim();
if (!/^[a-z0-9][a-z0-9._-]{0,40}$/.test(rawTaskId)) {
  throw new Error(`Invalid task_id "${rawTaskId}": must match ^[a-z0-9][a-z0-9._-]{0,40}$`);
}
const taskPrompt = String(args.task).trim();
const baseRef = String(args.base ?? "main").trim();
const wtPath = `../soliton-wt/${rawTaskId}`;
const branch = `zcode/task/${rawTaskId}`;

async function runFullVerify(): Promise<{ ok: boolean; output: string }> {
  const res = await world.run(
    "python3",
    ["-I", `${wtPath}/tools/scripts/verify.py`, "--tier", "2", "--worktree", wtPath, "--base", baseRef],
    { timeoutMs: 360_000, output: { tail: 16_384 } },
  );
  return {
    ok: res.exitCode === 0,
    output: [res.stdout, res.stderr].filter((s) => s.length > 0).join("\n"),
  };
}

phase("Create isolated worktree and verify baseline");
log(`Creating worktree ${wtPath} on branch ${branch} from ${baseRef}`);
const wt = await world.run("git", ["worktree", "add", "-b", branch, wtPath, baseRef]);
if (wt.exitCode !== 0) {
  throw new Error(
    `Refusing to overwrite existing worktree/branch ${wtPath} (${branch}): ${wt.stderr.slice(0, 800)}`,
  );
}
const baseCheck = await runFullVerify();
report(
  {
    stage: "baseline",
    status: baseCheck.ok ? "pass" : "fail",
    detail: baseCheck.ok ? `baseline T2 green in ${wtPath}` : "baseline T2 failed on base ref",
  },
  "stages",
);
if (!baseCheck.ok) {
  throw new Error(`Baseline T2 failed in ${wtPath} before any edits:\n${baseCheck.output.slice(-2500)}`);
}

phase("Implement task in isolated worktree");
const implementer = agent("Implementer", {
  system:
    "Follow .zcode/agents/soliton-implementer.md strictly. Work ONLY inside the assigned worktree, " +
    "commit every tested logically complete unit, never push, and use QEMU/KVM (never VMware) for automated tests. " +
    "If a check is impossible to pass or instructions contradict, escalate plainly rather than faking.",
});
const impl = await implementer.ask<ImplSummary>(
  `Worktree: ${wtPath} (branch ${branch}, base ${baseRef}).\n` +
    `Task:\n${taskPrompt}\n\n` +
    `Implement cleanly, add tests for new behavior (P12), run T0/T1 checks inside ${wtPath}, ` +
    `and commit each tested logical unit.`,
);
report(
  { stage: "implement", status: "done", detail: `${impl.commits.length} commit(s), ${impl.changedFiles.length} file(s)` },
  "stages",
);

phase("Verify implementation with bounded fix loop");
const fixer = agent("Fixer", {
  system:
    "Follow .zcode/agents/soliton-fixer.md strictly. Apply minimal fixes in the assigned worktree, " +
    "commit each logical fix, never weaken tests or push. Escalate plainly if blocked.",
});
let gatesGreen = false;
let lastGateErr = "";
for (let round = 1; round <= 3; round += 1) {
  const check = await runFullVerify();
  if (check.ok) {
    gatesGreen = true;
    break;
  }
  lastGateErr = check.output;
  log(`T2 verification failed (round ${round}); dispatching fixer.`);
  await fixer.ask(
    `Worktree ${wtPath} failed deterministic T2 verification (round ${round}):\n${lastGateErr.slice(-6000)}\n` +
      `Fix the root cause cleanly and commit the fix inside ${wtPath}.`,
  );
}
if (!gatesGreen) {
  // Always re-check after the final round's fixer commit.
  const finalCheck = await runFullVerify();
  gatesGreen = finalCheck.ok;
  lastGateErr = finalCheck.output;
}
report(
  { stage: "verify", status: gatesGreen ? "pass" : "fail", detail: gatesGreen ? "verify.py T2 green" : "fix loop exhausted" },
  "stages",
);

phase("Review changes and confirm each finding");
const beforeReviewStatus = await world.run("git", ["-C", wtPath, "status", "--porcelain"]);
const reviewer = agent("Code reviewer", {
  system:
    "Follow .zcode/agents/soliton-reviewer.md strictly. Read-only: do not edit any file. " +
    "Ask what breaks, violates ADRs/layering/unsafe rules, or misses tests. Escalate plainly if blocked.",
});
const review = await reviewer.ask<ReviewResult>(
  `Review worktree ${wtPath} against ${baseRef} (changed files: ${impl.changedFiles.join(", ")}). ` +
    `Focus: ${impl.reviewFocus}. Do not edit any file.`,
);

const confirmed: ConfirmedFinding[] = await Promise.all(
  review.findings.map(async (f, i) => {
    const confirmer = agent(`Finding verifier ${i + 1}`, {
      system:
        "Follow .zcode/agents/soliton-confirmer.md strictly. Read-only: verify this one finding from cited lines alone.",
    });
    const c = await confirmer.ask<Confirmation>(
      `Worktree: ${wtPath}, base: ${baseRef}.\nVerify finding: ${JSON.stringify(f)}`,
    );
    const entry: ConfirmedFinding = {
      ...f,
      status: c.holds ? "verified" : "unconfirmed",
      preexisting: c.preexisting,
      disposition: !c.holds ? "refuted" : c.preexisting ? "pre-existing" : "open",
    };
    report(entry);
    return entry;
  }),
);

const afterReviewStatus = await world.run("git", ["-C", wtPath, "status", "--porcelain"]);
if (afterReviewStatus.stdout !== beforeReviewStatus.stdout) {
  throw new Error(`Read-only review stage modified worktree ${wtPath} unexpectedly.`);
}

const actionable = confirmed.filter((f) => f.disposition === "open" && f.severity !== "low");
if (actionable.length > 0) {
  log(`Fixing ${actionable.length} confirmed review finding(s) and re-running full T2.`);
  await fixer.ask(
    `Worktree ${wtPath}: fix these confirmed review findings and commit each logical fix:\n` +
      JSON.stringify(actionable, null, 2),
  );
  const recheck = await runFullVerify();
  gatesGreen = recheck.ok;
  lastGateErr = recheck.output;
  if (recheck.ok) {
    // Independently verify each actionable finding was actually resolved in the diff.
    await Promise.all(
      actionable.map(async (item, i) => {
        const reconfirm = agent(`Fix verifier ${i + 1}`, {
          system: "Read-only: verify whether the cited finding has been resolved in the worktree.",
        });
        const res = await reconfirm.ask<Confirmation>(
          `Worktree: ${wtPath}, base: ${baseRef}.\nDoes this defect STILL hold after the fix? ${JSON.stringify(item)}`,
        );
        if (!res.holds) {
          item.disposition = "fixed";
        }
      }),
    );
  }
}
const openActionable = confirmed.filter((f) => f.disposition === "open" && f.severity !== "low");
report(
  {
    stage: "review",
    status: openActionable.length === 0 ? "pass" : "warn",
    detail: `${confirmed.length} finding(s), ${openActionable.length} still open`,
  },
  "stages",
);

if (!gatesGreen) {
  await hole<void>(
    "Manual escalation for failing gate",
    `Worktree ${wtPath} failed deterministic T2 verification after bounded retries.\nError tail:\n${lastGateErr.slice(-3000)}`,
  );
  const afterHole = await runFullVerify();
  gatesGreen = afterHole.ok;
  lastGateErr = afterHole.output;
}

phase("Final gate verdict and report");
const gitStatus = await world.run("git", ["-C", wtPath, "status", "--short"]);
const gitLog = await world.run("git", ["-C", wtPath, "log", `${baseRef}..HEAD`, "--oneline"]);
const isClean = gitStatus.stdout.trim().length === 0;
const hasCommits = gitLog.stdout.trim().length > 0;
const gatekeeper = agent("Gatekeeper", {
  system:
    "Follow .zcode/agents/soliton-gatekeeper.md strictly. Read-only. Issue READY only when verify.py T2 is green, " +
    "the worktree is clean with committed logical units, and zero open confirmed medium/high findings remain.",
});
const gate = await gatekeeper.ask<GateVerdict>(
  `Issue final verdict for ${wtPath} (branch ${branch}).\n` +
    `Deterministic T2 green: ${gatesGreen}\n` +
    `Clean working tree: ${isClean}\n` +
    `Has commits: ${hasCommits}\n` +
    `Commits:\n${gitLog.stdout}\n` +
    `Confirmed findings:\n${JSON.stringify(confirmed)}`,
);

// Enforce deterministic gate floor programmatically: Gatekeeper cannot override a red T2 or dirty tree.
const finalVerdict: GateVerdict["verdict"] =
  gate.verdict === "READY" && (!gatesGreen || !isClean || !hasCommits || openActionable.length > 0)
    ? "NOT_READY"
    : gate.verdict;
report({ stage: "gate", status: finalVerdict, detail: gate.conclusion }, "stages");

await artifact.markdown(
  "report",
  [
    `# Soliton Gated Change — \`${rawTaskId}\` (${finalVerdict})`,
    "",
    `- **Run ID:** \`${run.id}\``,
    `- **Worktree:** \`${wtPath}\` (branch \`${branch}\`)`,
    `- **Verdict:** **${finalVerdict}**`,
    `- **T2 green:** ${gatesGreen} · **Clean tree:** ${isClean}`,
    "",
    `## Conclusion`,
    gate.conclusion,
    "",
    `## Commits`,
    "```",
    gitLog.stdout.trim() || "(none)",
    "```",
    "",
    `## Verified`,
    ...gate.verified.map((v) => `- ${v}`),
    "",
    `## Not Covered`,
    ...(gate.notCovered.length > 0 ? gate.notCovered.map((v) => `- ${v}`) : ["- none"]),
  ].join("\n"),
  {
    title: `Gated Change Report (${rawTaskId})`,
    description: `${finalVerdict}: ${gate.conclusion.slice(0, 180)}`,
    primary: true,
  },
);

return {
  conclusion: gate.conclusion,
  verdict: finalVerdict,
  worktree: wtPath,
  branch,
  findings: confirmed,
  verified: gate.verified,
  notCovered: gate.notCovered,
};
