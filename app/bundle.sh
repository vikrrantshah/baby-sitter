#!/bin/sh
# Builds Baby Sitter.app with both binaries, the bundle Info.plist, and an icon rendered
# from app/assets/icon.svg. Prints the bundle path.
#
# --dist builds for Apple Silicon and Intel, merges the binaries, and wraps the app in
# dist/Baby-Sitter-<version>-<commit>.dmg for installing on other Macs. Prints the DMG path.
set -eu
cd "$(dirname "$0")/.."

case "${1-}" in
  --dist) dist=true ;;
  "") dist=false ;;
  *) echo "usage: app/bundle.sh [--dist]" >&2; exit 2 ;;
esac

if $dist; then
  bin=target/universal
  mkdir -p "$bin"
  for target in aarch64-apple-darwin x86_64-apple-darwin; do
    cargo build --release --workspace --target "$target"
  done
  for binary in baby-sitter baby-sitter-app; do
    lipo -create -output "$bin/$binary" \
      "target/aarch64-apple-darwin/release/$binary" \
      "target/x86_64-apple-darwin/release/$binary"
  done
else
  bin=target/release
  cargo build --release --workspace
fi

app="$bin/Baby Sitter.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
# The app starts the CLI from its own directory, so both live in Contents/MacOS.
cp "$bin/baby-sitter" "$bin/baby-sitter-app" "$app/Contents/MacOS/"
cp app/macos/Info.plist "$app/Contents/Info.plist"

iconset="$(mktemp -d)/AppIcon.iconset"
mkdir "$iconset"
for size in 16 32 128 256 512; do
  double=$((size * 2))
  sips -s format png -z "$size" "$size" app/assets/icon.svg \
    --out "$iconset/icon_${size}x${size}.png" >/dev/null
  sips -s format png -z "$double" "$double" app/assets/icon.svg \
    --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$iconset" -o "$app/Contents/Resources/AppIcon.icns"
rm -rf "$(dirname "$iconset")"

# Sign the inner binaries first, then the bundle that seals them.
codesign --force --sign - "$app/Contents/MacOS/baby-sitter"
codesign --force --sign - "$app"

if ! $dist; then
  echo "$app"
  exit 0
fi

version=$(plutil -extract CFBundleShortVersionString raw app/macos/Info.plist)
dmg="dist/Baby-Sitter-$version-$(git rev-parse --short HEAD).dmg"
stage=$(mktemp -d)
ditto "$app" "$stage/Baby Sitter.app"
ln -s /Applications "$stage/Applications"
mkdir -p dist
hdiutil create -volname "Baby Sitter" -srcfolder "$stage" -format UDZO -ov "$dmg" >/dev/null
rm -rf "$stage"
echo "$dmg"
