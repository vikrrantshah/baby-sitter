# Baby Sitter app reference

This page describes every page and setting in the Baby Sitter app. To install the app, see the [install guide](install.md). For the rules a babysit follows, see [How baby-sitter works](how-it-works.md).

## Pull requests

The **Pull requests** page lists the open, draft, and recently merged PRs of the repositories you turned on under **Settings > Repositories**. PRs are listed by repository, then by PR number from highest to lowest. The list reloads every minute, so new PRs appear without pressing refresh.

![The Pull requests page with a stack of three PRs babysat bottom up, a watched draft, and two idle PRs.](images/pull-requests.png)

Play on a row starts a babysit. The row then shows the four phases and what Baby Sitter is doing now. A babysit ends when the PR merges, when its timeout passes, or when it needs you, and the row then shows the reason. Dismiss a finished row to delete its worktree.

A PR in a merge queue shows its position, such as `#2 in queue`.

Each row has a **More actions** menu to mark a draft ready for review, convert a PR to draft, close it, or copy its link.

### Search and filters

The search box finds PRs by number or title. Digits, with or without a leading `#`, match PR numbers that start with them. Every search also matches titles, ignoring case. While you search, the two filter groups dim and stop applying, so a match shows whatever its babysit or state.

The repository picker next to the refresh button limits the list to one repository, during a search too.

Two filter groups narrow the list further:

- The first shows **All**, **Watched**, or **Unwatched** PRs, each with a count of the PRs in the chosen repository. Neither the search nor the second group changes those counts. **Watched** covers running babysits, PRs whose babysit ended with a merge, and every other PR in the same stack as one of those.
- The second shows **All**, **Open**, **Drafts**, or **Merged** PRs. **Open** means ready for review or queued.

### Stacks

A PR is stacked when its base branch is another PR's branch, the PR below it. A stack lands in one of two ways:

- **Bottom up**, the default. Baby Sitter never merges a stacked PR into the PR below. Its babysit handles comments, branch updates, and CI as usual, then waits with a message such as "Waiting for #12 below to merge". When the PR below merges, Baby Sitter moves the stacked PR onto that PR's base if GitHub has not already done so. It then merges the new base in, waits for CI, and merges. Each PR lands on its own, one at a time.
- **Top down.** Each PR waits with a message such as "Waiting for #12 above to merge" while a PR is stacked on it. The top PR merges into the PR below it, then that PR merges into the one below it, and so on. The bottom PR then carries the whole stack and lands once, through the default branch's usual checks and merge queue. The PRs above the bottom merge into branches, so the default branch's review and CI rules apply only to the bottom PR.

A stack takes the place of its bottom PR in the list. Each stacked row sits under the PR below it, and a vertical line joins the play buttons of PRs in the same stack.

**Babysit stack bottom up** and **Babysit stack top down** in a row's **More actions** menu start every open PR in the stack in that mode. Top down also starts PRs on side branches of the stack, because each PR waits for every PR stacked on it. A stack runs in one mode at a time. Play on a PR whose stack already runs top down joins it top down.

A stack started from the **More actions** menu appears in one card. The card shows the mode, the merged progress, one timer, one **Stop** button, the PR that merges next, and a rail that flows in the merge direction. Play starts only its own PR, so a stack whose PRs you start one at a time keeps separate rows.

## Settings > Status

**Status** checks every tool Baby Sitter needs: `gh` and its sign-in, `git`, and each coding agent in use. Each red check names the command that fixes it. **Status** checks that each agent in use is installed and, except omp, signed in. Under **Permissions**, **Status** shows whether Baby Sitter may post notifications.

![Settings > Status with every required check green and notification access not yet requested.](images/status.png)

## Settings > Repositories

**Repositories** lists the repositories of the chosen organization. Turn on the repositories you want to babysit. The refresh button next to the organization picker reloads the list from GitHub. The GitHub icon next to a repository's name, in this list and on the repository's settings page, opens the repository on GitHub.

The gear next to a repository opens its settings:

- Overrides for any value from **Settings > App**, including the coding agent and model.
- **Setup command**, such as `pnpm install`. Baby Sitter runs it once in each PR worktree before the babysit starts. A finished setup does not run again unless you change the command. It is the only package install, so set it for any repository whose checks need dependencies. If the command fails, the babysit stops with its error and the app removes the worktree. The next start runs the setup again.

## Settings > App

**Settings > App** holds the defaults for every repository.

![Settings > App scrolled to the Merged PRs and Updates sections, with the defaults above them.](images/settings-app.png)

| Setting | Default | Meaning |
|---|---|---|
| **Timeout** | `2h` | Deadline for a babysit of a ready PR. |
| **Draft timeout** | `2h` | Deadline for a babysit of a draft PR. |
| **Interval** | `30s` | Time between checks while a babysit waits. |
| **Auto-dismiss merged PRs** | off | Clears merged rows and their worktrees after the **Clear after** delay. |
| **Agent harness** | Codex | The coding agent: Codex, Claude Code, pi, or omp. |
| **Model** | **Harness default** | A model the installed agent offers. **Harness default** leaves the choice to the agent. |
| **Install updates automatically** | off | See [Keep Baby Sitter up to date](install.md#keep-baby-sitter-up-to-date). |

A repository that picks its own agent ignores the app's model, because a model name belongs to one agent.

### Coding agent sandboxes

Codex runs in its `workspace-write` sandbox, which keeps `.git` read-only and disables network access by default.

Claude Code, pi, and omp run in a macOS sandbox that permits writes to the worktree outside `.git`, temporary folders, and their own non-settings state. They have full network and read access, including `~/.ssh` and anything a command can read from the Keychain.

## Settings > Prompts

**Settings > Prompts** replaces the instructions the coding agent gets for review threads, failing CI, and merge conflicts.

1. Turn on **Custom review prompt**, **Custom CI fix prompt**, or **Custom conflict prompt**.
2. Edit the text.
3. Select **Save**.

Until you save, the default prompt applies. Turning a toggle off restores the default and keeps your text for later. Running babysits use the change the next time they call the agent. Your text replaces only the instructions. Baby Sitter still adds the threads, checks, or conflicted files, and its safety checks apply regardless of the text.

## Quitting

Quitting the app stops every babysit. The next launch restarts them with their original deadlines.
