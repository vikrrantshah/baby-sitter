# Baby Sitter

Baby Sitter takes a GitHub pull request from open to merged. It answers review threads, keeps the branch up to date with its base, fixes failing CI, and then merges the PR or adds it to the merge queue. When a PR needs a person, Baby Sitter stops and says why.

It comes in two forms:

- **Baby Sitter**, a macOS app. Turn on your repositories, press play on a pull request, and get a notification when it merges or needs you. The app babysits many PRs at once.
- **`baby-sitter`**, the command-line tool the app runs. It babysits one PR from that PR's checkout.

A coding agent you already use writes the code changes and the reply text: Codex by default, or Claude Code, pi, or omp. Baby Sitter does every git and GitHub write itself and checks the agent's edits before it commits them.

![The Pull requests page. A stack of three PRs runs bottom up: the draft at the bottom is next to merge, and the two above wait for it. Below the stack, a draft PR is being watched and two PRs are idle.](docs/images/pull-requests.png)

## What a babysit does

Each pass reads the PR from GitHub and works on the first of four phases that is not done:

1. **Comments.** The coding agent answers unresolved review threads and fixes the code they ask about. Baby Sitter replies in each thread and resolves the fixed ones.
2. **Branch.** Baby Sitter updates the branch from its base. When the two conflict, the agent resolves the conflicted files.
3. **Checks.** Baby Sitter waits for CI. It reruns cancelled runs and has the agent fix the code behind real failures.
4. **Merge.** Baby Sitter waits for approvals, then merges or enqueues the exact commit it checked.

If an earlier phase slips, for example a new review comment arrives while CI runs, the babysit goes back to it. Stacked PRs, where one PR's base is another PR's branch, land one at a time from the bottom or all at once from the top. Baby Sitter keeps no state file, so a babysit that crashes restarts where it left off.

## What it never does

- Edit CI configuration, or delete, skip, or weaken tests.
- Revert or reshape what the PR sets out to do just to make CI pass.
- Force-push. Every push is a fast-forward of the PR branch.
- Post a top-level PR comment. It replies only inside review threads.
- Merge a commit it did not check. The merge names the exact head SHA, and GitHub rejects it if someone pushed in between.

## Install

Install the app and the `baby-sitter` command with Homebrew:

```sh
brew trust --tap vikrrantshah/tap
brew install --cask vikrrantshah/tap/baby-sitter
```

Baby Sitter also needs `gh` signed in to GitHub and a coding agent signed in. The [install guide](docs/install.md) covers those, the disk image download, the first launch, updates, and uninstalling.

## Quick start

### In the app

1. Open **Settings** with Cmd+, and select **Status**. Fix each red check with the command it names, such as `gh auth login` or `codex login`.
2. Select **Repositories** and turn on the repositories you want to babysit.
3. On **Pull requests**, press play on a PR. Its row shows the four phases and what Baby Sitter is doing now.
4. Wait for the notification. A babysit ends when the PR merges, when its timeout passes, or when it needs you. The row then shows the reason.

### From the command line

Run `baby-sitter` inside the PR's checkout:

```sh
gh pr checkout 123
baby-sitter --dry-run    # print what every rule decides, change nothing
baby-sitter              # drive the PR to merged
```

## Known limits

- CI failures caused by secrets, infrastructure, or flaky tests need a person. Baby Sitter pushes any code fix it can, then stops and names the remaining cause.
- A PR with more than 100 review threads, comments in one thread, reviews, or review requests stops the babysit. Baby Sitter does not act on a partial view. Checks are fetched in full, however many there are.
- Baby Sitter does not resend a re-review request that a crash lost.
- Baby Sitter does not support PRs from forks.
- The app runs only on macOS.

## Documentation

- [Install guide](docs/install.md): requirements, installation, the first launch, updates, uninstalling, and building from source.
- [App reference](docs/app.md): every page and setting in the app, including stacks, coding agents, and custom prompts.
- [Command-line reference](docs/cli.md): flags and exit codes for `baby-sitter`.
- [How baby-sitter works](docs/how-it-works.md): every rule, the reply markers, the conflict procedure, and crash recovery. [`design.html`](design.html) draws the flow.
- [Publish a release](docs/releasing.md): for maintainers.

## License

[MIT](LICENSE)
