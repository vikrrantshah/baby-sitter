# Publish a release

`app/release.sh` builds the universal disk image, creates the GitHub release, and updates the Homebrew cask in `vikrrantshah/homebrew-tap`. Copies of the app with **Install updates automatically** turned on install the release within 6 hours.

1. Set the same version in `Cargo.toml`, `app/Cargo.toml`, and both version strings in `app/macos/Info.plist`.
2. Commit and push to `main`. The script refuses a dirty tree or a `HEAD` that differs from `origin/main`.
3. Run the script:

	```sh
	rustup target add x86_64-apple-darwin  # once
	app/release.sh
	```

The script is safe to run again after a failure. If the release already exists, the script reuses its disk image and refreshes its notes. It pushes the cask only when the cask changed.

The release notes list the `feat`, `fix`, and `perf` commit subjects since the previous tag, followed by the install steps.

The cask comes from the template `app/macos/baby-sitter.rb`. The script fills in the version and the disk image's SHA-256.
