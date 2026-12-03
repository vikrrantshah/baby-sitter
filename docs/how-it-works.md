# How baby-sitter works

This page is the reference for what `baby-sitter` decides on each pass and why. To install Baby Sitter, see the [install guide](install.md). For the app's pages and settings, see the [app reference](app.md). [`design.html`](../design.html) draws the same flow.

## Each pass starts from a fresh snapshot

Each pass reads the PR from GitHub and, for an open PR, inspects the local checkout. The binary keeps no state file. Everything it knows comes from GitHub and the checkout, so a crashed run can restart from the same place.

If a snapshot request to GitHub fails, the pass waits and tries again. The run stops only after three failures in a row. Error messages put the cause first, followed by a short label for the command, such as `gh api graphql`.

## A PR moves through four phases in order

The phases are Comments, Branch, Checks, and Merge. A phase starts only when every earlier phase is complete. Every pass checks the phases again from the top, so the run always works on the earliest phase that needs work.

When an earlier phase stops being complete, every later phase goes back to pending and the run returns to the earlier phase. A base branch that moves while CI runs sends it back to Branch. A queued PR is the exception: its branch cannot change, so the run waits in the queue. The `--gates` line and the four icons in the app show this state. Done phases are green, the current phase is amber or red, and later phases are grey.

```mermaid
flowchart TD
  START([Start]) --> SNAP["Take a snapshot<br/>PR and local checkout"]
  SNAP --> PRE{{"Merged, closed,<br/>or local checkout out of sync?"}}
  PRE -- merged --> DONE([Exit 0])
  PRE -- "closed, dirty, ahead, or diverged" --> STOP([Stop, exit 1])
  PRE -- "checkout behind" --> FF["Fast-forward"] --> NEXT
  PRE -- no --> C{{"1 · Comments<br/>fixed threads open or threads unanswered?"}}
  C -- yes --> CA["Resolve fixed threads, or have the coding agent<br/>edit code and reply, then push"] --> NEXT
  C -- no --> B{{"2 · Branch<br/>mergeability unknown, conflicts, or behind base?"}}
  B -- unknown --> WAIT["Wait for --interval"] --> NEXT
  B -- conflicts --> BC["Merge the base, have the coding agent resolve conflicts,<br/>commit and push"] --> NEXT
  B -- "behind, direct merge" --> BU["Update branch"] --> NEXT
  B -- no --> K{{"3 · Checks<br/>CI failed, cancelled, pending, or not started?"}}
  K -- "cancelled only" --> KR["Rerun the runs"] --> NEXT
  K -- failed --> KF["Have the coding agent fix the code<br/>without changing the PR's goal or CI files"] --> NEXT
  K -- "pending or starting" --> WAIT
  K -- "fix limit or needs a person" --> STOP
  K -- no --> M{{"4 · Merge<br/>queued, draft, reviews, or merge state pending?"}}
  M -- yes --> WAIT
  M -- "removed from queue" --> STOP
  M -- no --> MERGE["Merge or enqueue the snapshot's head SHA"] --> NEXT
  NEXT(("Next pass")) -.-> SNAP
```

## Rules decide each pass

The rules live in `RULES` in `src/decide.rs`, grouped as preconditions and then the four phases. The first rule that matches decides the pass. The binary merges or enqueues only when no rule matches.

| Stage | Rules | Result when a rule matches |
|---|---|---|
| Preconditions | `merged`, `closed`, `local-upstream`, `local-dirty`, `local-diverged`, `local-behind` | Exit 0 for `merged`. Fast-forward a checkout that is behind. Stop for the others. |
| 1 · Comments | `resolve-fixed`, `unhandled-items` | Resolve threads whose newest marker says `fixed`. Send unanswered threads to the coding agent, push, reply in the threads, and request re-review. |
| 2 · Branch | `stack-retarget`, `mergeability-unknown`, `conflict`, `behind-base` | Move a stacked PR onto its merged parent's base with `gh pr edit --base`. Wait while GitHub computes mergeability. Merge the base and have the coding agent resolve conflicts. Run `gh pr update-branch` for direct merges. A merge queue updates the branch itself. |
| 3 · Checks | `ci-failed`, `rerun-cancelled`, `fix-ci`, `ci-pending`, `ci-starting` | Wait for pending checks before fixing. Rerun Actions runs when every failure is a cancellation. Otherwise send the failures to the coding agent, then commit and push a code fix. |
| 4 · Merge | `stacked`, `stack-above`, `in-queue`, `dequeued`, `review-decision`, `review-requests`, `unresolved-threads`, `draft`, `merge-state` | Bottom up, wait while the PR below is open. Top down, wait while any open PR is based on this PR's branch. In both modes, stop if the PR below was closed without merging. Wait while queued, while reviews block the merge, or while the PR is a draft. The wait message names the reviewers who requested changes and the pending review requests. Stop if the queue removed the current head for a reason other than a merge. |

`--dry-run` prints every rule's verdict for the current snapshot.

## Stacks land bottom up or top down

GitHub has no stack object. A PR is stacked when its base branch is the head branch of another PR in the same repository. That other PR is its parent. Each snapshot looks up the parent with `pullRequests(headRefName: <base>)`. A branch that two or more open or merged PRs have used as their head, such as a `production` branch with regular sync PRs into `main`, is a shared branch, and a PR based on it has no parent. The same holds when either lookup has more than one page. Otherwise the one open or merged PR is the parent, or, with only closed PRs, the most recent closed one. A merged or closed parent also has to have ended after this PR started targeting its branch, meaning after the PR was created or its base last changed. A PR that merged before then is history of the branch, not a parent. The snapshot also lists the open PRs based on this PR's own branch with `pullRequests(baseRefName: <head>)`. These are its children. A PR whose head is in a fork has no children, because a same-named branch in the base repository is a different branch.

`--stack bottom-up`, the default, lands each PR on its parent's base in turn.

- While the parent is open, `stacked` holds the PR in the Merge phase. Without it, the merge route would be direct, because the parent's branch has no merge queue, and the PR would merge into the parent's branch.
- When the parent has merged, `stack-retarget` runs `gh pr edit --base <parent's base>`. GitHub does the same when the repository deletes branches on merge, so the rule acts only when GitHub has not. The next pass sees the new base and continues with the usual Branch, Checks, and Merge phases.

`--stack top-down` merges the stack into its bottom PR, which lands once.

- While any child is open, `stack-above` holds the PR in the Merge phase with a message such as "Waiting for #12 above to merge". This holds the bottom PR too. Merging a PR while a child is still open would leave the child's work on a branch nobody merges.
- With no open child, the PR merges into its parent's branch through the usual direct route. That merge moves the parent's head, so the parent's CI runs again on the combined change.
- The bottom PR then has no open child and lands on the default branch through the usual route, merge queue included.

In both modes, `stacked` stops the run when the parent was closed without merging, because merging into an abandoned branch lands nothing. Both modes retarget a PR when its parent has merged. A PR whose base is not another PR's branch, such as a release branch, merges into that base as usual.

`stack-retarget`, `stacked`, and `stack-above` all read one value, `stack_gate`. At most one of them fires per pass, and the `[gates]` line agrees with the decision.

## Review threads get replies in place

The binary handles unresolved review threads from people and bots. It replies only inside those threads and never posts a top-level PR comment.

The coding agent gets every unanswered thread in one batch. It edits files and returns one result for each thread, with the reply text. The result is `fixed`, `declined`, or `needs_human`. If the agent fails, times out, or returns a result that does not match the batch, the run stops before it writes anything.

Every reply ends with a hidden marker:

```html
<!-- baby-sitter:v1 item=thread:PRRT_abc outcome=fixed answers=4628647074 -->
```

`answers` is the ID of the newest comment that the coding agent saw. A thread is unanswered when someone else commented after every comment you answered. The binary reads markers only from your own comments. A reply you write by hand also counts as an answer to the comments before it.

The binary resolves only `fixed` threads. Declined threads and threads that need a person stay open, and the merge waits until someone replies or resolves them.

## Merge conflicts use a merge, not a rebase

A conflicting PR gets the same treatment as failing CI. The `conflict` rule runs only on a clean checkout that matches the PR head.

1. The binary fetches the base branch and runs `git merge --no-commit origin/<base>`. Merging keeps the push a plain fast-forward and keeps review comments attached to their commits, as `gh pr update-branch` does.
2. If any conflicted file is CI configuration, the binary aborts the merge and stops. A person edits those files.
3. The coding agent gets the list of conflicted files. It edits only those files, keeps the intent of both sides, and removes every conflict marker. It returns `resolved`, or `needs_human` when the conflict needs a product decision.
4. The binary checks the result. Only conflicted files may change, none may be CI configuration, and no conflict markers may remain. A failed check or a `needs_human` aborts the merge and stops with the reason, so the checkout never stays mid-merge.
5. The binary commits the merge with the `Baby-Sitter: resolve-conflicts` trailer and pushes.

The run stops if the PR still conflicts after three resolve commits among its last 20 commits.

Every git command the binary runs turns off rerere, git's reuse of recorded conflict resolutions. A resolution you recorded elsewhere never settles a PR's conflict unseen, and a resolution the coding agent wrote never enters `.git/rr-cache`, which your own merges in every worktree replay.

## CI fixes keep the PR's purpose

Before fixing, the binary waits for pending checks, so the coding agent sees every failure at once. When every failure is a cancelled Actions run, the binary reruns it instead, up to a run's third attempt. Only the newest check suite for each workflow counts, so a superseded cancelled run does not trigger a fix.

The coding agent gets the failed Actions job logs and the URLs of failing external checks. It fixes every cause that is in the code, without reverting, disabling, or reshaping the behavior the PR introduces. It must not edit CI configuration or delete, skip, or weaken tests. When the only fix would contradict the PR's goal, or a cause needs a person, it returns `needs_human`. The binary still pushes any code fix, waits for CI on it, and stops with the remaining reason once nothing in the code is left to fix.

The binary checks for CI configuration changes in the working tree before committing and in the commit before pushing. It leaves an unsafe change uncommitted, or an unsafe commit local, for you to inspect. Fix commits carry the `Baby-Sitter: fix-ci` trailer, and the run stops if CI still fails after three fix commits among the PR's last 20 commits.

## Each coding agent prompt has fixed parts

The coding agent gets one of three prompts. The `review` prompt covers unanswered threads, `ci` covers failing checks, and `conflicts` covers merge conflicts. Each prompt has three parts, in this order:

1. The instructions. `baby-sitter --print-default-prompts` prints the defaults. `--prompts <file>` or **Settings > Prompts** in the app replaces them.
2. The `ITEM` blocks for review threads, the failing checks and their logs, or the base branch and the conflicted files.
3. A fixed rule that the coding agent must not run `git` or `gh` and must not install packages. Custom instructions cannot remove it. It is an instruction to the agent, not a runtime block.

The binary checks the `--prompts` file at startup and stops with the cause when the file is invalid. A missing file means the defaults. The binary reads the file again before each agent call, so a running babysit picks up a change at its next call. The app always passes `<data dir>/prompts.json` and deletes the file when no custom prompt is saved and turned on.

Custom instructions cannot loosen what the code enforces. The coding agent must still reply in the JSON shape the binary expects. The binary still refuses to commit or push CI configuration changes, and it still checks conflict resolutions before it commits them.

## The binary reads structured agent output

Codex writes a schema-checked file using `--output-schema`. Claude Code returns `structured_output` checked against the schema supplied with `--json-schema`. pi and omp stream JSON events. The binary takes the last assistant message if it stopped normally and parses its text as one JSON object. It stops if the message is missing or the object does not match the expected result.

## The coding agent checks edits with the checkout's own tools

The binary never installs packages. The default instructions tell the coding agent to edit files and run checks using tools the checkout already has. In the app, set a repository's **Setup command**, such as `pnpm install`, so each new worktree has its dependencies before the first agent call. When you run the CLI yourself, install dependencies in your checkout first.

Codex runs with `--sandbox workspace-write`, which keeps `.git` read-only and disables network access by default. Claude Code, pi, and omp run under macOS `sandbox-exec`. Their sandbox permits writes to the worktree outside `.git`, `/private/tmp`, `/private/var/folders`, and their own non-settings state. It also permits writes to required `/dev` nodes. Each run uses a temporary cache. Claude Code's MCP server settings are checked after the run and restored if changed. These agents have full network and read access, including `~/.ssh` and anything a command can read from the Keychain. Claude Code runs with `--dangerously-skip-permissions` and omp with `--auto-approve`.

## The merge waits for every gate

The binary merges only when all of these are true:

- CI passed, or the PR has no checks.
- `mergeStateStatus` is `CLEAN` or `HAS_HOOKS`, or `BEHIND` when the base uses a merge queue.
- No review threads are unresolved.
- No review requests are pending, unless GitHub already reports the PR approved.
- `reviewDecision` is not `CHANGES_REQUESTED` or `REVIEW_REQUIRED`.
- The PR is not a draft.

The merge passes `--match-head-commit` with the snapshot's SHA. If someone pushes in between, GitHub rejects the merge and the next pass starts over.

With a merge queue, the binary enqueues the snapshot's head SHA and the queue's merge method applies. GitHub refuses any push to a queued PR's branch, so while the PR is queued the binary only takes steps that leave the branch alone: it resolves threads whose fix already landed and reruns cancelled checks. A new review comment, a failing check, or a conflict waits until the queue merges the PR or removes it. If the queue removes the current head without merging it, the run stops with the queue's reason.

## A crashed run restarts where it left off

| The crash happened | The next run sees | The next run does |
|---|---|---|
| While the coding agent ran | A dirty tree, or the same unanswered items | Stops so you can inspect the tree, or calls the agent again |
| After the commit, before the push | The local branch is ahead | Pushes the commits if baby-sitter made all of them and none touches CI configuration. Stops if any commit is yours |
| After some replies | Markers on the answered items | Sends only the remaining items to the coding agent |
| Before the threads were resolved | Open threads with a `fixed` marker | Resolves them |
| Before the re-review request | Nothing | Nothing. The request is lost, and the merge still waits on the review decision |

A lock file at `$(git rev-parse --git-dir)/baby-sitter/pr-<n>.lock` stops a second run on the same PR.

## The app runs one process per PR

The app keeps its configuration, one clone per repository, and one worktree per PR in `~/Library/Application Support/baby-sitter`. It runs `baby-sitter --gates` in the PR's worktree and reads the phase icons and status from its output. Child processes get the `PATH` from your login shell, so version-managed tools such as `nvm` work when the app opens from Finder.

When a babysit starts, the app runs the repository's **Setup command** in the PR's worktree if one is set and has not finished there yet. It runs the command as `/bin/sh -c "<command>"` with the same `PATH`. The app releases the repository lock before running the command, so a long install does not hold up other babysits in the same repository. A stop or the deadline ends it like any other babysit step. After it succeeds, the app records the command under `setup/` in its data folder, outside the worktree. Later starts skip it until the command changes or the app removes the worktree. A setup cut short by a quit or crash runs again on the next start. If it fails, the babysit stops with the command's last error line and the app removes the new worktree. The next start creates the worktree and runs the setup again. The setup command is the only package install. The binary does not install dependencies itself.

Stopping a babysit sends `SIGTERM` to its process group and sends `SIGKILL` to whatever is still running 10 seconds later. Quitting the app stops every babysit, and the next launch restarts them with their original deadlines.

After a merge, the app removes the worktree. After any other outcome, it keeps the worktree until you dismiss the row. Dismiss moves the worktree into a trash folder at once and deletes it in the background, so a large `node_modules` never blocks a restart. The app clears leftover trash at launch.

**Settings > Status** runs these checks at launch, when you select **Check again**, and when the window comes back to the front while the page is open. The checks use the same `PATH` as babysits. Each command has a 10-second limit. While the page is open, the notifications check also repeats every second, because macOS does not announce changes to notification settings. Turning notifications on or off in System Settings updates the row within a second.

| Check | Required | Passes when |
|---|---|---|
| GitHub CLI | yes | `gh --version` reports 2.97.0 or later |
| GitHub sign-in | yes | `gh auth status --hostname github.com` names an account, and the token scopes, when listed, include `repo` |
| Git | yes | `git --version` runs |
| Codex CLI | when in use | `codex --version` runs |
| Codex sign-in | when in use | `codex login status` exits 0 |
| Claude Code CLI | when in use | `claude --version` runs |
| Claude Code sign-in | when in use | `claude auth status --json` exits 0 |
| pi CLI | when in use | `pi --version` runs |
| pi sign-in | when in use | `pi auth check` reports `ready` for the configured model, or for the `anthropic` provider when no model is set |
| omp CLI | when in use | `omp --version` runs. omp has no sign-in check |

The **Permissions** section reads Baby Sitter's notification settings from macOS. It is green when notifications are allowed with banners and Notification Center on. When macOS has not asked yet, **Allow notifications** shows the prompt. When notifications are off, or allowed but hidden from banners or Notification Center, **Open System Settings** opens Baby Sitter's notification settings. A permission problem does not raise the banner on the Pull requests page, because babysits run without notifications.

Baby Sitter needs no other macOS permission. It writes only under `~/Library/Application Support/baby-sitter`. A prompt for Desktop, Documents, or Photos during a babysit comes from the coding agent reading outside the checkout. Choose **Don't Allow**.
