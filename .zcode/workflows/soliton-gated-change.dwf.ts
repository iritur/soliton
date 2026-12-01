/* zcode-workflow
description: "Gated single-task workflow for Soliton: creates a dedicated git worktree under ../soliton-wt/<task_id>, verifies baseline, implements with logical commits, runs deterministic T1/T2/QEMU gates in a bounded fix loop, performs read-only review with pipelined per-finding confirmation, re-gates, and delivers a gate verdict + markdown report."
whenToUse: "One bounded Soliton feature, bug fix, or optimization that needs isolated worktree execution, independent review/confirmation, and a strict gate verdict. Use soliton-studio for multi-task delivery."
args:
  task_id:
    type: string
    description: "Short slug for worktree ../soliton-wt/<task_id> and branch zcode/task/<task_id>"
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

const taskId = String(args.task_id).trim();
const taskPrompt = String(args.task).trim();
const baseRef = String(args.base ?? "main").trim();
const wtPath = `../soliton-wt/${taskId}`;
const branch = `zcode/task/${taskId}`;

phase("Create isolated worktree and verify baseline");
log(`Setting up worktree ${wtPath} on branch ${branch} from ${baseRef}`);
const wt = await world.run("git", ["worktree", "add", "-b", branch, wtPath, baseRef]);
if (wt.exitCode !== 0) {
  throw new Error(`Failed to create worktree ${wtPath}: ${wt.stderr.slice(0, 1200)}`);
}
const baseLint = await world.run("python3", ["-I", `${wtPath}/tools/scripts/lint_no_shell.py`, "--selftest"]);
const baseXtask = await world.run("cargo", ["xtask", "selftest"], { timeoutMs: 120_000 });
report(
  {
    stage: "baseline",
    status: baseLint.exitCode === 0 && baseXtask.exitCode === 0 ? "pass" : "warn",
    detail: `worktree=${wtPath} lint=${baseLint.exitCode} xtask=${baseXtask.exitCode}`,
  },
  "stages",
);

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
report({ stage: "implement", status: "done", detail: `${impl.commits.length} commit(s), ${impl.changedFiles.length} file(s)` }, "stages");

phase("Run deterministic verification and bounded fix loop");
const fixer = agent("Fixer", {
  system:
    "Follow .zcode/agents/soliton-fixer.md strictly. Apply minimal fixes in the assigned worktree, " +
    "commit each logical fix, never weaken tests or push. Escalate plainly if blocked.",
});
let gatesGreen = false;
let lastGateErr = "";
for (let round = 1; round <= 3; round += 1) {
  const noShell = await world.run("python3", ["-I", `${wtPath}/tools/scripts/lint_no_shell.py`, "--selftest"]);
  const check = await world.run("cargo", ["check", "--manifest-path", `${wtPath}/Cargo.toml`, "--workspace"], {
    timeoutMs: 300_000,
    output: { tail: 16_384 },
  });
  const xtask = await world.run("cargo", ["test", "--manifest-path", `${wtPath}/Cargo.toml`, "-p", "soliton-xtask"], {
    timeoutMs: 180_000,
    output: { tail: 16_384 },
  });
  if (noShell.exitCode === 0 && check.exitCode === 0 && xtask.exitCode === 0) {
    gatesGreen = true;
    break;
  }
  lastGateErr = [noShell.stderr, check.stderr, xtask.stderr].filter((s) => s.length > 0).join("\n---\n");
  log(`Verification round ${round} failed; dispatching fixer.`);
  await fixer.ask(
    `Worktree ${wtPath} failed deterministic verification (round ${round}):\n${lastGateErr.slice(-6000)}\n` +
      `Fix the root cause cleanly and commit the fix inside ${wtPath}.`,
  );
}
report({ stage: "verify", status: gatesGreen ? "pass" : "fail", detail: gatesGreen ? "lint + workspace check + xtask tests passed" : "fix loop exhausted" }, "stages");

phase("Independent review and pipelined finding confirmation");
const reviewer = agent("Reviewer", {
  system:
    "Follow .zcode/agents/soliton-reviewer.md strictly. Read-only: do not edit any file. " +
    "Ask what breaks, violates ADRs/layering/unsafe rules, or misses tests. Escalate plainly if blocked.",
});
const review = await reviewer.ask<ReviewResult>(
  `Review worktree ${wtPath} against ${baseRef} (changed files: ${impl.changedFiles.join(", ")}). ` +
    `Focus: ${impl.reviewFocus}. Do not edit files.`,
);

const confirmed: ConfirmedFinding[] = await Promise.all(
  review.findings.map(async (f, i) => {
    const confirmer = agent(`Confirmer-${i + 1}`, {
      system:
        "Follow .zcode/agents/soliton-confirmer.md strictly. Read-only: verify this one finding from cited lines alone.",
    });
    const c = await confirmer.ask<Confirmation>(
      `Worktree: ${wtPath}, base: ${baseRef}.\nVerify finding: ${JSON.stringify(f)}`,
    );
    return {
      ...f,
      status: c.holds ? "verified" : "unconfirmed",
      preexisting: c.preexisting,
      disposition: !c.holds ? "refuted" : c.preexisting ? "pre-existing" : "open",
    };
  }),
);

const actionable = confirmed.filter((f) => f.disposition === "open" && f.severity !== "low");
if (actionable.length > 0) {
  log(`Applying ${actionable.length} confirmed review finding(s).`);
  await fixer.ask(
    `Worktree ${wtPath}: fix these confirmed review findings and commit each logical fix:\n` +
      JSON.stringify(actionable, null, 2),
  );
  const recheck = await world.run("cargo", ["check", "--manifest-path", `${wtPath}/Cargo.toml`, "--workspace"], {
    timeoutMs: 300_000,
    output: { tail: 16_384 },
  });
  if (recheck.exitCode === 0) {
    for (const item of actionable) {
      item.disposition = "fixed";
    }
    gatesGreen = true;
  } else {
    gatesGreen = false;
    lastGateErr = recheck.stderr;
  }
}
report(
  {
    stage: "review",
    status: actionable.every((f) => f.disposition === "fixed") ? "pass" : "warn",
    detail: `${confirmed.length} finding(s), ${actionable.length} actionable`,
  },
  "stages",
);

if (!gatesGreen) {
  await hole<void>(
    "Manual escalation for failing gate",
    `Worktree ${wtPath} failed deterministic gates after bounded retries.\nError tail:\n${lastGateErr.slice(-3000)}`,
  );
}

phase("Final gate verdict and report");
const gitStatus = await world.run("git", ["-C", wtPath, "status", "--short"]);
const gitLog = await world.run("git", ["-C", wtPath, "log", `${baseRef}..HEAD`, "--oneline"]);
const gatekeeper = agent("Gatekeeper", {
  system:
    "Follow .zcode/agents/soliton-gatekeeper.md strictly. Read-only. Issue READY only when all evidence is green, " +
    "working tree is clean (all logical units committed), and zero open confirmed medium/high findings remain.",
});
const gate = await gatekeeper.ask<GateVerdict>(
  `Issue final verdict for ${wtPath} (branch ${branch}).\n` +
    `Gates green: ${gatesGreen}\n` +
    `Clean status output:\n${gitStatus.stdout || "(clean)"}\n` +
    `Commits:\n${gitLog.stdout}\n` +
    `Confirmed findings:\n${JSON.stringify(confirmed)}`,
);
report({ stage: "gate", status: gate.verdict, detail: gate.conclusion }, "stages");

await artifact.markdown(
  "report",
  [
    `# Soliton Gated Change — \`${taskId}\` (${gate.verdict})`,
    "",
    `- **Run ID:** \`${run.id}\``,
    `- **Worktree:** \`${wtPath}\` (branch \`${branch}\`)`,
    `- **Verdict:** **${gate.verdict}**`,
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
    title: `Gated Change Report (${taskId})`,
    description: `${gate.verdict}: ${gate.conclusion.slice(0, 180)}`,
    primary: true,
  },
);

return {
  conclusion: gate.conclusion,
  verdict: gate.verdict,
  worktree: wtPath,
  branch,
  findings: confirmed,
  verified: gate.verified,
  notCovered: gate.notCovered,
};
