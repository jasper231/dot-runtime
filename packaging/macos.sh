#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
[ "$(uname -s)" = Darwin ] || { echo "Build on a Mac." >&2; exit 1; }
cargo build --release --locked --bins "$@"
out="${DR_DIST_DIR:-$PWD/dist}"
mkdir -p "$out"
dest="$out/Dot Runtime.app"
[ ! -e "$dest" ] || { echo "Refusing to overwrite $dest; move the old test build first." >&2; exit 1; }
staged="$(mktemp -d "$out/.dr-bundle.XXXXXX")"
trap 'rm -rf "$staged"' EXIT HUP INT TERM
app="$staged/Dot Runtime.app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp target/release/dot-runtime target/release/dot-runtime-report "$app/Contents/MacOS/"
cp CONNECT-DESKTOP.md LICENSE packaging/DR.icns "$app/Contents/Resources/"
cp packaging/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - "$app"
codesign --verify --strict "$app"
mv "$app" "$dest"
printf 'Desktop application: %s\n' "$dest"
