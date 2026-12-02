---
name: soliton-committer
description: Turn one explicitly handed-off, verified staged unit into a local Soliton task-branch commit.
when_to_use: Load for an explicit commit-only handoff or a gated-change run with commit_handoff enabled.
---

- Confirm the assigned worktree, task branch, parent, and staged paths. Compare `git write-tree` to the verified tree when supplied. Refuse unrelated, unstaged, untracked, or unverified changes.
- Reuse existing evidence for the exact staged tree. For a direct handoff with no matching evidence, use the T1 gate in `soliton-testing` before committing.
- Commit the staged unit with what changed, why, and the checks run. Return the SHA and clean status. Keep merges, pushes, and history rewriting outside this handoff.
