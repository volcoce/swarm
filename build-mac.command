#!/bin/bash
# Build the same test app on an Apple Silicon Mac and in GitHub Actions.
set -euo pipefail
cd "$(dirname "$0")"
if [[ "$(uname -s)" != Darwin || "$(uname -m)" != arm64 ]]; then
    echo "Run this script in a native Apple Silicon terminal." >&2
    exit 1
fi
if ! command -v cargo >/dev/null; then
    echo "Install Rust with rustup before building Swarm." >&2
    exit 1
fi

export CARGO_TARGET_DIR="$PWD/target"
cargo build --release --locked --target aarch64-apple-darwin
mkdir -p dist
stage="$(mktemp -d "$PWD/dist/build.XXXXXX")"
app="$stage/Swarm.app"
mkdir -p "$app/Contents/MacOS"
cp macos/Info.plist "$app/Contents/Info.plist"
plutil -lint "$app/Contents/Info.plist"
install -m 755 target/aarch64-apple-darwin/release/swarm "$app/Contents/MacOS/Swarm"
lipo "$app/Contents/MacOS/Swarm" -verify_arch arm64
codesign --force --sign - "$app"
codesign --verify --strict --verbose "$app"
ditto -c -k --keepParent "$app" "$stage/Swarm-macOS-arm64.zip"
unzip -t "$stage/Swarm-macOS-arm64.zip"
mv -f "$stage/Swarm-macOS-arm64.zip" dist/Swarm-macOS-arm64.zip
echo "App: $app"
echo "ZIP: $PWD/dist/Swarm-macOS-arm64.zip"
if [[ "${GITHUB_ACTIONS:-}" == true ]]; then
    echo "SWARM_APP=$app" >> "$GITHUB_ENV"
else
    open -R "$app"
fi
