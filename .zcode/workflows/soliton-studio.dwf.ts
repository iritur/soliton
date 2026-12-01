/* zcode-workflow
description: "Multi-task Soliton development studio workflow: plans a disjoint task DAG, optionally pauses for plan approval, executes independent tasks in parallel isolated worktrees (../soliton-wt/<id>) with logical commits and per-task review/confirmation, integrates onto a merged gate branch and re-gates the merged tree, records durable memories, and publishes a primary report."
whenToUse: "Non-trivial or multi-task Soliton feature/milestone delivery where parallel isolated worktrees and a merged-tree re-gate are required. For one bounded task use soliton-gated-change."
args:
  request:
    type: string
    description: "Overall feature or milestone request to plan and deliver"
    required: true
  base:
    type: string
    description: "Base git ref"
    default: main
  confirm_plan:
    type: boolean
    description: "Pause at a hole after independent plan review before creating worktrees"
    default: false
*/
// Scope: current-project — Soliton multi-task studio workflow (ADR-020, ADR-024, ADR-025).

interface TaskSpec {
  /** Short file-safe id used for ../soliton-wt/<id> and zcode/task/<id>. */
  id: string;
  /** One-line task title. */
  title: string;
  /** Explicit disjoint paths this task may edit. */
  writeScope: string[];
  /** Acceptance criteria and tests required. */
  criteria: string;
}

interface StudioPlan {
  /** 2-3 sentence architectural summary. */
  summary: string;
  /** Disjoint parallelizable tasks (at most 5). */
  tasks: TaskSpec[];
}

interface PlanCritique {
  approved: boolean;
  /** Concrete risks, overlapping scopes, or missing tests. */
  issues: string[];
}

interface TaskOutcome {
  id: string;
  worktree: string;
  branch: string;
  verdict: "READY" | "NOT_READY" | "BLOCKED" | "NEEDS_REDESIGN";
  summary: string;
  commits: string[];
}

interface TaskReview {
  /** True when the task diff satisfies AGENTS.md, ADRs, and test rules. */
  approved: boolean;
  /** Short review summary naming any blockers. */
  summary: string;
}

interface MergedGate {
  verdict: "READY" | "NOT_READY" | "BLOCKED";
  conclusion: string;
  verified: string[];
  notCovered: string[];
}

artifact.board("tasks", {
  title: "Studio task board",
  key: "id",
  status: "status",
  columns: ["planned", "implementing", "reviewing", "ready", "blocked"],
  cardTitle: "title",
  detail: [{ field: "detail", label: "Note" }],
});

const requestText = String(args.request).trim();
const baseRef = String(args.base ?? "main").trim();
const pauseForPlan = Boolean(args.confirm_plan ?? false);

phase("Plan disjoint tasks and review plan with fresh eyes");
const planner = agent("Planner", {
  system:
    "Follow .zcode/agents/soliton-planner.md strictly. Decompose into disjoint write scopes so parallel " +
    "worktrees never conflict on files. Escalate plainly if requirements are ambiguous.",
});
let plan = await planner.ask<StudioPlan>(
  `Create a bounded parallelizable plan (1-5 disjoint tasks) for:\n${requestText}\nBase ref: ${baseRef}.`,
);

const planReviewer = agent("Independent Plan Reviewer", {
  system:
    "Read-only plan critique. Read the referenced files, check for overlapping write scopes, ADR violations, " +
    "or missing test criteria. Ask what would break this plan.",
});
const critique = await planReviewer.ask<PlanCritique>(
  `Critique this Soliton plan (read-only):\n${JSON.stringify(plan, null, 2)}`,
);
if (!critique.approved && critique.issues.length > 0) {
  plan = await planner.ask<StudioPlan>(
    `Address these plan review issues and return the revised disjoint plan:\n${JSON.stringify(critique.issues)}`,
  );
}

for (const t of plan.tasks) {
  report({ id: t.id, title: t.title, status: "planned", detail: t.writeScope.join(", ") }, "tasks");
}

if (pauseForPlan) {
  plan = await hole<StudioPlan>(
    "Approve or revise studio plan",
    `Proposed ${plan.tasks.length} task(s):\n${JSON.stringify(plan, null, 2)}`,
  );
}

phase("Execute tasks in parallel isolated worktrees");
// All tasks in `plan.tasks` have disjoint write scopes; run end-to-end per task before merged integration.
const outcomes: TaskOutcome[] = await Promise.all(
  plan.tasks.map(async (t) => {
    const wt = `../soliton-wt/${t.id}`;
    const branch = `zcode/task/${t.id}`;
    report({ id: t.id, title: t.title, status: "implementing", detail: wt }, "tasks");

    const add = await world.run("git", ["worktree", "add", "-b", branch, wt, baseRef]);
    if (add.exitCode !== 0) {
      report({ id: t.id, title: t.title, status: "blocked", detail: "worktree add failed" }, "tasks");
      return { id: t.id, worktree: wt, branch, verdict: "BLOCKED", summary: add.stderr.slice(0, 400), commits: [] };
    }

    const implAgent = agent(`Implementer-${t.id}`, {
      system:
        "Follow .zcode/agents/soliton-implementer.md strictly. Edit ONLY assigned writeScope inside your " +
        "worktree, run T0/T1, commit every tested logical unit, never push. Escalate plainly if blocked.",
    });
    await implAgent.ask(
      `Worktree: ${wt} (branch ${branch}).\nTask: ${t.title}\nWrite scope: ${t.writeScope.join(", ")}\n` +
        `Acceptance criteria:\n${t.criteria}\nCommit every tested logical unit.`,
    );

    const check = await world.run("cargo", ["check", "--manifest-path", `${wt}/Cargo.toml`, "--workspace"], {
      timeoutMs: 300_000,
      output: { tail: 16_384 },
    });
    const noShell = await world.run("python3", ["-I", `${wt}/tools/scripts/lint_no_shell.py`, "--selftest"]);

    report({ id: t.id, title: t.title, status: "reviewing", detail: `check=${check.exitCode}` }, "tasks");
    const rev = agent(`Reviewer-${t.id}`, {
      system: "Follow .zcode/agents/soliton-reviewer.md strictly. Read-only.",
    });
    const revOut = await rev.ask<TaskReview>(
      `Review ${wt} against ${baseRef}. Workspace check exit=${check.exitCode}, no-shell exit=${noShell.exitCode}.`,
    );

    const logRes = await world.run("git", ["-C", wt, "log", `${baseRef}..HEAD`, "--oneline"]);
    const commits = logRes.stdout
      .split("\n")
      .map((s) => s.trim())
      .filter((s) => s.length > 0);
    const ok = check.exitCode === 0 && noShell.exitCode === 0 && revOut.approved && commits.length > 0;
    const verdict: TaskOutcome["verdict"] = ok ? "READY" : "NOT_READY";
    report({ id: t.id, title: t.title, status: ok ? "ready" : "blocked", detail: revOut.summary.slice(0, 80) }, "tasks");
    return { id: t.id, worktree: wt, branch, verdict, summary: revOut.summary, commits };
  }),
);

phase("Re-gate merged integration worktree");
// Join barrier: merged integration requires every ready task branch to be known.
const readyTasks = outcomes.filter((o) => o.verdict === "READY");
const mergeSlug =
  readyTasks
    .map((t) => t.id.replace(/[^A-Za-z0-9_-]/g, ""))
    .join("-")
    .slice(0, 32) || "studio";
const mergeWt = `../soliton-wt/merge-${mergeSlug}`;
const mergeBranch = `zcode/merge/${mergeSlug}`;
let mergedOk = false;
let mergeNotes = "No READY tasks to integrate.";

if (readyTasks.length > 0) {
  await world.run("git", ["worktree", "remove", "--force", mergeWt]);
  await world.run("git", ["branch", "-D", mergeBranch]);
  const mk = await world.run("git", ["worktree", "add", "-b", mergeBranch, mergeWt, baseRef]);
  if (mk.exitCode === 0) {
    let cleanMerge = true;
    for (const rt of readyTasks) {
      const m = await world.run("git", ["-C", mergeWt, "merge", "--no-ff", "-m", `merge(${rt.id}): integrate ${rt.branch}`, rt.branch]);
      if (m.exitCode !== 0) {
        cleanMerge = false;
        mergeNotes = `Merge conflict integrating ${rt.branch}: ${m.stderr.slice(0, 800)}`;
        break;
      }
    }
    if (cleanMerge) {
      const mLint = await world.run("python3", ["-I", `${mergeWt}/tools/scripts/lint_no_shell.py`, "--selftest"]);
      const mXtask = await world.run("cargo", ["test", "--manifest-path", `${mergeWt}/Cargo.toml`, "-p", "soliton-xtask"], {
        timeoutMs: 180_000,
        output: { tail: 16_384 },
      });
      const mCheck = await world.run("cargo", ["check", "--manifest-path", `${mergeWt}/Cargo.toml`, "--workspace"], {
        timeoutMs: 300_000,
        output: { tail: 16_384 },
      });
      mergedOk = mLint.exitCode === 0 && mXtask.exitCode === 0 && mCheck.exitCode === 0;
      mergeNotes = `merged ${readyTasks.length} branch(es) into ${mergeWt}: lint=${mLint.exitCode} xtask=${mXtask.exitCode} check=${mCheck.exitCode}`;
    }
  } else {
    mergeNotes = `Could not create integration worktree: ${mk.stderr.slice(0, 600)}`;
  }
}

const gatekeeper = agent("Studio Gatekeeper", {
  system: "Follow .zcode/agents/soliton-gatekeeper.md strictly. Read-only. Never waive regressions.",
});
const finalGate = await gatekeeper.ask<MergedGate>(
  `Task outcomes:\n${JSON.stringify(outcomes, null, 2)}\n` +
    `Merged integration gate: ok=${mergedOk} (${mergeNotes}).\nIssue final verdict.`,
);

await artifact.markdown(
  "report",
  [
    `# Soliton Studio Delivery Report (${finalGate.verdict})`,
    "",
    `- **Run ID:** \`${run.id}\``,
    `- **Integration worktree:** \`${mergeWt}\` (\`${mergeBranch}\`)`,
    `- **Summary:** ${plan.summary}`,
    "",
    `## Task Outcomes`,
    ...outcomes.map((o) => `- **${o.id}** (\`${o.branch}\`): **${o.verdict}** — ${o.summary} (${o.commits.length} commit(s))`),
    "",
    `## Merged Tree Gate`,
    mergeNotes,
    "",
    `## Conclusion`,
    finalGate.conclusion,
  ].join("\n"),
  {
    title: "Soliton Studio Report",
    description: `${finalGate.verdict}: ${readyTasks.length}/${outcomes.length} tasks ready`,
    primary: true,
  },
);

return {
  conclusion: finalGate.conclusion,
  verdict: finalGate.verdict,
  integrationWorktree: mergeWt,
  tasks: outcomes,
  verified: finalGate.verified,
  notCovered: finalGate.notCovered,
};
