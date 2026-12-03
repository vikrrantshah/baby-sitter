# Install Baby Sitter

This guide installs the Baby Sitter app and the `baby-sitter` command on a Mac, signs in the tools they use, and gets the app ready to babysit its first pull request.

## Check the requirements

Baby Sitter needs the following:

- macOS on Apple Silicon or Intel. The command-line tool builds from source on other systems, but this guide covers macOS.
- `gh`, the GitHub CLI, version 2.97.0 or later. Sign it in as the account that should reply to reviews and merge. Its token needs the `repo` scope.
- `git`. Install it with `xcode-select --install` if your Mac does not have it.
- One coding agent, installed and signed in. Codex is the default.

| Agent | Install | Sign in |
|---|---|---|
| Codex | `brew install --cask codex` | `codex login` |
| Claude Code | `brew install --cask claude-code` | `claude auth login` |
| pi | `npm install -g @earendil-works/pi-coding-agent` | `pi auth login anthropic` |
| omp | See [omp.sh](https://omp.sh) | Set up a provider in omp. **Status** does not check it. |

## Install the app

Choose Homebrew or the disk image. Homebrew also installs `gh` and puts the `baby-sitter` command on your `PATH`.

### With Homebrew

```sh
brew trust --tap vikrrantshah/tap
brew install --cask vikrrantshah/tap/baby-sitter
```

`brew trust` lets Homebrew install casks from this third-party tap. You run it once.

### With the disk image

1. Download `Baby-Sitter-<version>.dmg` from the [latest release](https://github.com/vikrrantshah/baby-sitter/releases/latest).
2. Open the disk image and drag **Baby Sitter** to **Applications**.
3. Install `gh` with `brew install gh`, or from [cli.github.com](https://cli.github.com).

The app bundle contains the `baby-sitter` command. To run it from a terminal, link it into a folder on your `PATH`:

```sh
sudo ln -s "/Applications/Baby Sitter.app/Contents/MacOS/baby-sitter" /usr/local/bin/baby-sitter
```

## Open the app the first time

Baby Sitter is not signed with an Apple Developer ID, so macOS blocks its first launch. You allow it once.

1. Open **Baby Sitter** from **Applications**. macOS says it cannot verify the app. Click **Done**.
2. Open **System Settings > Privacy & Security**.
3. Scroll to **Security** and click **Open Anyway** next to the message about Baby Sitter.
4. Confirm with your password or Touch ID. The app opens.

Instead of steps 1 to 4, you can clear the quarantine flag from a terminal:

```sh
xattr -dr com.apple.quarantine "/Applications/Baby Sitter.app"
```

## Sign in and check the status

1. Sign in to GitHub:

	```sh
	gh auth login
	```

2. Install and sign in to your coding agent with the commands in the [requirements table](#check-the-requirements).
3. In Baby Sitter, open **Settings** with Cmd+, and select **Status**. Every required check should be green. A red check names the command that fixes it. If `gh` reports that the token lacks the `repo` scope, run `gh auth refresh -s repo`.
4. Under **Permissions**, allow notifications so you hear when a babysit merges or needs you. Baby Sitter needs no other macOS permission.

![Settings > Status with every required check green: GitHub CLI, GitHub sign-in, Git, Codex CLI, and Codex sign-in. Under Permissions, notifications have not been requested yet.](images/status.png)

While a required check fails, the **Pull requests** page shows a banner that links to **Status**.

The app finds `gh`, `git`, and the coding agents through the `PATH` your shell sets up in a terminal. If **Status** reports a tool as not installed although it runs in your terminal, set its folder on `PATH` in `~/.zprofile` or `~/.zshrc`, then quit and reopen the app.

## Keep Baby Sitter up to date

**Settings > App > Updates** shows the installed version. **Check for updates** looks for a newer release on GitHub, and **Install and restart** installs it. The app menu's **Check for Updates…** does the same.

![The Updates section of Settings > App: the installed version, a Check for updates button, and the Install updates automatically switch, turned off.](images/updates.png)

To install updates without asking, turn on **Install updates automatically**. Baby Sitter then checks at launch and every 6 hours, and installs a new release once no babysit is in the middle of a change. Updates are off until you turn them on.

To install an update, Baby Sitter downloads the release's disk image with `gh` and compares it with the checksum GitHub publishes. It then replaces its own app bundle and restarts. Running babysits stop for the restart and resume after it. An update installed from inside the app does not trigger the first-launch block again.

A copy installed with Homebrew updates itself the same way. `brew upgrade` installs a release only when the app has not already installed it. Updates never replace a build from source.

Version 0.1.0 has no updater. To leave it, run `brew upgrade --cask baby-sitter` or install the disk image of a later release once.

## Uninstall

Quitting the app stops every babysit, so wait until none is running.

If you installed with Homebrew, remove the app and the `baby-sitter` command:

```sh
brew uninstall --cask baby-sitter
```

To also delete your settings, the repository clones, and the PR worktrees, add `--zap`.

If you installed from the disk image, drag **Baby Sitter** from **Applications** to the Trash, and delete the command link if you made one. Your data stays in `~/Library/Application Support/baby-sitter` until you delete that folder.

## Build from source

Building needs Rust and Xcode's command line tools.

Install the command-line tool:

```sh
cargo install --path .
```

Build the app bundle, which contains both binaries, then drag it to `/Applications`:

```sh
app/bundle.sh
open "target/release/Baby Sitter.app"
```

For development, `cargo build --workspace && target/debug/baby-sitter-app` runs the app without a bundle.

To install a build on other Macs, make a disk image that runs on both Apple Silicon and Intel:

```sh
rustup target add x86_64-apple-darwin  # once
app/bundle.sh --dist
```

Copy `dist/Baby-Sitter-<version>-<commit>.dmg` to the other Mac and install it as in [With the disk image](#with-the-disk-image). Each Mac needs its own `gh` login and coding agent.
