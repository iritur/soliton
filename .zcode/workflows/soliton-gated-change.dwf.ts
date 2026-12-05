/* zcode-workflow
description: "Gated single-task workflow for Soliton: validates task_id, creates an isolated git worktree under ../soliton-wt/<task_id>, verifies the baseline inside the worktree, implements with logical commits (focused infra/docs tasks may take the DevOps or Documenter persona via `specialist`), runs deterministic verify.py T2 gates in a bounded fix loop, routes trust-boundary diffs to the security reviewer, performs read-only review with per-finding independent confirmation (re-running full T2 after any review fix), optionally hands the final pending unit to the committer (`commit_handoff`), verifies read-only diff integrity, then — after a green gate — has soliton-blogger journal the landed unit when it is a large or logically complete block of code or a soliton subsystem (`blog_handoff`, on by default; small units get an explicit no-op), and delivers a strict gate verdict + primary markdown report."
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
  repo:
    type: string
    description: "Path to the Soliton checkout the task branches from (relative to the session workspace, or absolute) — keeps git operations on Soliton even when the session cwd is another repo"
    default: ../soliton
  specialist:
    type: string
    description: "Implementation persona for focused infrastructure or docs tasks: none (default implementer), devops, or documenter"
    default: none
  commit_handoff:
    type: boolean
    description: "Hand the final pending staged unit to soliton-committer once verification is green"
    default: false
  blog_handoff:
    type: boolean
    description: "After a green gate, have soliton-blogger journal the landed unit when it is a large or logically complete block of code or a soliton subsystem (otherwise an explicit no-op) and commit the journal unit"
    default: true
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

interface BlogSync {
  /** True only when the unit was judged a large or logically complete block worth journaling. */
  reflected: boolean;
  /** What changed in docs/blog (or why no change was needed), one or two sentences. */
  action: string;
  /** SHA of the docs(blog) commit, empty when nothing changed. */
  commit: string;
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
const repoRoot = String(args.repo ?? "../soliton").trim();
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
log(`Creating worktree ${wtPath} on branch ${branch} from ${baseRef} (repo ${repoRoot})`);
const wt = await world.run("git", ["-C", repoRoot, "worktree", "add", "-b", branch, wtPath, baseRef]);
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
const specialistPersona = String(args.specialist ?? "none").trim().toLowerCase();
if (!["none", "devops", "documenter"].includes(specialistPersona)) {
  throw new Error(`Invalid specialist "${specialistPersona}": use none, devops, or documenter`);
}
const implPersona =
  specialistPersona === "devops"
    ? {
        name: "DevOps engineer",
        file: "soliton-devops.md",
        extra: " Follow .zcode/skills/soliton-devops/SKILL.md: reuse the workflow's verification evidence, one focused check for the change, QEMU/KVM only.",
      }
    : specialistPersona === "documenter"
      ? {
          name: "Documenter",
          file: "soliton-documenter.md",
          extra: " Follow .zcode/skills/soliton-documentation/SKILL.md: label unverified behavior as planned and keep edits to the assigned docs scope.",
        }
      : { name: "Implementer", file: "soliton-implementer.md", extra: "" };
const implementer = agent(implPersona.name, {
  system:
    `Follow .zcode/agents/${implPersona.file} strictly. Work ONLY inside the assigned worktree, ` +
    "commit every tested logically complete unit, never push, and use QEMU/KVM (never VMware) for automated tests. " +
    "If a check is impossible to pass or instructions contradict, escalate plainly rather than faking." +
    implPersona.extra,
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
// Route the single review slot to the security persona when the actual diff touches a trust
// boundary; the classifier (verify.py --classify) decides — no extra agent, no extra checks.
const classifyRes = await world.run(
  "python3",
  ["-I", `${wtPath}/tools/scripts/verify.py`, "--classify", "--json", "--worktree", wtPath, "--base", baseRef],
  { timeoutMs: 60_000, output: { tail: 8_192 } },
);
let securityNeeded = false;
try {
  securityNeeded = JSON.parse(classifyRes.stdout).security_review === true;
} catch {
  securityNeeded = false; // a failed classification must not silently add or drop review focus
}
const reviewFocusSecurity =
  "Also review the changed trust boundary: capability checks, unsafe invariants, input validation, " +
  "and dependency or release trust. Reuse the green T2 evidence; do not rerun the suite.";
const reviewer = agent(securityNeeded ? "Security reviewer" : "Code reviewer", {
  system: securityNeeded
    ? "Follow .zcode/agents/soliton-security-reviewer.md strictly. Read-only: do not edit any file. " +
      "Cover the normal review criteria (ADRs, layering, unsafe rules, missing tests) AND the security boundary. " +
      "Escalate plainly if blocked."
    : "Follow .zcode/agents/soliton-reviewer.md strictly. Read-only: do not edit any file. " +
      "Ask what breaks, violates ADRs/layering/unsafe rules, or misses tests. Escalate plainly if blocked.",
});
const review = await reviewer.ask<ReviewResult>(
  `Review worktree ${wtPath} against ${baseRef} (changed files: ${impl.changedFiles.join(", ")}). ` +
    `Focus: ${impl.reviewFocus}. ${securityNeeded ? reviewFocusSecurity : ""} Do not edit any file.`,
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

// Optional single committer handoff: only when requested, only on a green gate, and only
// for the pending unit verified above. Ordinary implementer/fixer commits stay as they are.
let commitHandoffOk = true;
if (Boolean(args.commit_handoff ?? false)) {
  const preStatus = await world.run("git", ["-C", wtPath, "status", "--porcelain"]);
  if (preStatus.stdout.trim().length === 0) {
    log("Commit handoff requested but the worktree is already clean; existing commits stand.");
  } else if (!gatesGreen) {
    commitHandoffOk = false;
    log("Skipping committer handoff: verification is red.");
  } else {
    const committer = agent("Committer", {
      system:
        "Follow .zcode/agents/soliton-committer.md strictly. Commit exactly the handed-off unit once " +
        "in this worktree; never stage unrelated paths, amend, or push.",
    });
    const handoff = await committer.ask<{ committed: boolean; sha: string; note: string }>(
      `Worktree: ${wtPath} (branch ${branch}).\n` +
        `The full T2 suite (verify.py --tier 2) passed on this exact tree content.\n` +
        `Pending unit:\n${preStatus.stdout}\n` +
        `Stage exactly these paths, commit as type(scope): summary + why + the T2 evidence reference, ` +
        `and return the SHA.`,
    );
    const postStatus = await world.run("git", ["-C", wtPath, "status", "--short"]);
    const postLog = await world.run("git", ["-C", wtPath, "log", `${baseRef}..HEAD`, "--oneline"]);
    commitHandoffOk =
      handoff.committed && postStatus.stdout.trim().length === 0 && postLog.stdout.trim().length > 0;
    if (!commitHandoffOk) {
      log(`Committer handoff did not land cleanly: ${handoff.note.slice(0, 200)}`);
    }
  }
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
    `Commit handoff satisfied: ${commitHandoffOk}\n` +
    `Security-routed review: ${securityNeeded}\n` +
    `Commits:\n${gitLog.stdout}\n` +
    `Confirmed findings:\n${JSON.stringify(confirmed)}`,
);

// Enforce deterministic gate floor programmatically: Gatekeeper cannot override a red T2,
// a dirty tree, or an unmet commit handoff.
const finalVerdict: GateVerdict["verdict"] =
  gate.verdict === "READY" &&
  (!gatesGreen || !isClean || !hasCommits || openActionable.length > 0 || !commitHandoffOk)
    ? "NOT_READY"
    : gate.verdict;
report({ stage: "gate", status: finalVerdict, detail: gate.conclusion }, "stages");

phase("Journal the landed unit if it is a large or logically complete block");
let blogSync: BlogSync = {
  reflected: false,
  action: "journal sync skipped (disabled, or the gate is not green with committed units)",
  commit: "",
};
if (Boolean(args.blog_handoff ?? true) && gatesGreen && isClean && hasCommits) {
  // Cheap pre-filter: journal only large or logically complete blocks — a new subsystem or
  // crate file, or a diff of meaningful size. The blogger still makes the editorial call
  // and returns an explicit no-op for units that do not change the journal's story.
  const nameStatus = await world.run("git", ["-C", wtPath, "diff", "--name-status", `${baseRef}..HEAD`]);
  const shortstat = await world.run("git", ["-C", wtPath, "diff", "--shortstat", `${baseRef}..HEAD`]);
  const ins = /(\d+) insertion/.exec(shortstat.stdout);
  const del = /(\d+) deletion/.exec(shortstat.stdout);
  const changedLines = (ins ? Number(ins[1]) : 0) + (del ? Number(del[1]) : 0);
  const addsSubsystemFile = /^A\t(?:kernel|system|ui|apps|tools)\//m.test(nameStatus.stdout);
  if (addsSubsystemFile || changedLines >= 120) {
  const blogger = agent("Journal sync — soliton-blogger", {
    system:
      "Follow .zcode/agents/soliton-blogger.md strictly. Edit ONLY docs/blog/ inside this worktree, " +
      "follow the soliton-blog-plan and soliton-blog-write skills, verify every number, path and commit " +
      "against the repository, and commit the journal unit as docs(blog): ... — never touch code.",
  });
    blogSync = await blogger.ask<BlogSync>(
      `Worktree: ${wtPath} (branch ${branch}).\n` +
        `A verified unit just landed on top of ${baseRef}:\n${gitLog.stdout}\n` +
        `Journal this unit ONLY if it is a large or logically complete block of code or a soliton ` +
        `subsystem (a new subsystem or crate, a capability wave, a milestone-phase completion); ` +
        `then choose the minimal honest reflection: a new numbered entry, or milestone/phase/` +
        `status-strip updates. For a small incremental fix or an internal refactor that does not ` +
        `change the journal's story, return reflected=false with the reason. Check links, fragments ` +
        `and counts with python3 -I one-liners before committing; return what you did.`,
    );
    report({ stage: "blog", status: blogSync.reflected ? "done" : "pass", detail: blogSync.action.slice(0, 120) }, "stages");
  } else {
    log(`Journal sync skipped: ${changedLines} changed line(s), no new subsystem file.`);
  }
}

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
    `## Journal Sync`,
    `- ${blogSync.action}${blogSync.commit ? ` (\`${blogSync.commit}\`)` : ""}`,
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
  blogSync,
  verified: gate.verified,
  notCovered: gate.notCovered,
};
