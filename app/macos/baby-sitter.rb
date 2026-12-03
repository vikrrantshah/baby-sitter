cask "baby-sitter" do
  version "@VERSION@"
  sha256 "@SHA256@"

  url "https://github.com/vikrrantshah/baby-sitter/releases/download/v#{version}/Baby-Sitter-#{version}.dmg"
  name "Baby Sitter"
  desc "Babysits GitHub pull requests until they merge"
  homepage "https://github.com/vikrrantshah/baby-sitter"

  auto_updates true
  depends_on formula: "gh"
  depends_on :macos

  app "Baby Sitter.app"
  binary "#{appdir}/Baby Sitter.app/Contents/MacOS/baby-sitter"

  uninstall quit: "com.github.vikrrantshah.baby-sitter"

  zap trash: "~/Library/Application Support/baby-sitter"

  caveats <<~EOS
    Baby Sitter is not signed with an Apple Developer ID, so macOS blocks its
    first launch. Allow it once in System Settings > Privacy & Security.

    The app also needs a coding agent such as codex. Its Status page lists
    anything missing.
  EOS
end
