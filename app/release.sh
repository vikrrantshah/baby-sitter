#!/bin/sh
# Publishes the version in app/macos/Info.plist: builds the universal DMG, creates the
# GitHub release v<version> at origin/main, and points the Homebrew cask in
# vikrrantshah/homebrew-tap at it. Rerunning after a failure finishes the remaining steps.
# Usage: app/release.sh
set -eu
cd "$(dirname "$0")/.."
repo=vikrrantshah/baby-sitter
tap=vikrrantshah/homebrew-tap

version=$(plutil -extract CFBundleShortVersionString raw app/macos/Info.plist)
for manifest in Cargo.toml app/Cargo.toml; do
  grep -qx "version = \"$version\"" "$manifest" || {
    echo "$manifest does not match Info.plist version $version" >&2
    exit 1
  }
done
tag="v$version"
dmg="dist/Baby-Sitter-$version.dmg"

if gh release view "$tag" -R "$repo" >/dev/null 2>&1; then
  echo "$tag is already released; reusing its DMG"
  rm -f "$dmg"
  gh release download "$tag" -R "$repo" -p "$(basename "$dmg")" -D dist
else
  [ -z "$(git status --porcelain)" ] || { echo "commit or stash changes first" >&2; exit 1; }
  git fetch -q origin main
  [ "$(git rev-parse HEAD)" = "$(git rev-parse origin/main)" ] || {
    echo "HEAD must match origin/main" >&2
    exit 1
  }
  cp "$(app/bundle.sh --dist | tail -1)" "$dmg"
  gh release create "$tag" "$dmg" -R "$repo" --target "$(git rev-parse HEAD)" \
    --title "Baby Sitter $version" --generate-notes --notes "Install with Homebrew:

\`\`\`sh
brew install --cask $tap/baby-sitter
\`\`\`

Or download Baby-Sitter-$version.dmg below and drag Baby Sitter to Applications. It runs on Apple Silicon and Intel. The app is not signed with an Apple Developer ID, so macOS blocks its first launch until you allow it in System Settings > Privacy & Security."
fi
sha=$(shasum -a 256 "$dmg" | cut -d' ' -f1)

gh repo view "$tap" >/dev/null 2>&1 ||
  gh repo create "$tap" --public --description "Homebrew tap for Baby Sitter"
checkout=$(mktemp -d)
gh repo clone "$tap" "$checkout" -- -q
mkdir -p "$checkout/Casks"
sed -e "s/@VERSION@/$version/" -e "s/@SHA256@/$sha/" app/macos/baby-sitter.rb \
  >"$checkout/Casks/baby-sitter.rb"
git -C "$checkout" add Casks/baby-sitter.rb
if git -C "$checkout" diff --cached --quiet; then
  echo "cask already at $version"
else
  git -C "$checkout" commit -qm "baby-sitter $version"
  git -C "$checkout" push -q origin HEAD
fi
rm -rf "$checkout"
echo "released $tag: https://github.com/$repo/releases/tag/$tag"
