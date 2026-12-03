# Command-line reference

`baby-sitter` babysits one pull request until it merges, stops, or reaches its deadline. Run it inside the PR's checkout. Without a PR number, it uses the PR for the current branch.

```sh
gh pr checkout 123
baby-sitter --dry-run    # print what every rule decides, change nothing
baby-sitter              # drive the PR to merged
baby-sitter 123 --merge-method rebase --timeout 4h --interval 30s
```

## Arguments

| Argument | Meaning |
|---|---|
| `PR` | A PR number or URL. Defaults to the PR for the current branch. |

## Flags

| Flag | Default | Meaning |
|---|---|---|
| `--dry-run` | off | Print every rule's verdict for the current state of the PR, then exit. |
| `--merge-method` | `squash` | `squash`, `merge`, or `rebase` for direct merges. A merge queue uses its own method. |
| `--stack` | `bottom-up` | How a stacked PR lands. `bottom-up` merges each PR on its own after the PR below it. `top-down` merges each PR into the PR below it, and the bottom PR lands once. |
| `--timeout` | `2h` | Deadline for the whole run, including every `gh`, `git`, and coding agent call, for example `90s`, `10m`, or `2h`. |
| `--interval` | `10s` | Time between checks while the run waits. |
| `--agent` | `codex` | Coding agent: `codex`, `claude` (Claude Code), `pi`, or `omp`. Every agent but Codex runs inside the macOS sandbox described in the [app reference](app.md#coding-agent-sandboxes). |
| `--model` | none | A model for the agent, such as `sonnet` for Claude Code. Without it, the agent uses its own default. |
| `--gates` | off | Print each phase's state before every decision, for example `[gates] reviews=met checks=waiting branch=met merge=pending`. `reviews` is the Comments phase. |
| `--prompts` | none | A JSON file that replaces the instructions for some prompts, for example `{"ci": "…"}`. Keys are `review`, `ci`, and `conflicts`. A missing file means the defaults. The binary reads the file again before each agent call. |
| `--print-default-prompts` | off | Print the default instructions as JSON, then exit. |
| `-h`, `--help` | | Print help. |

## Exit codes

| Exit code | Meaning |
|---|---|
| 0 | The PR is merged. A dry run exits 0 unless its first verdict is a stop. |
| 1 | The run stopped. The last line gives the reason. |
| 2 | The deadline passed. |
