#!/bin/sh
# Builds "CapsuleCreatures Studio.app" for Intel and Apple processors. Needs macOS with Xcode.
# Usage: packaging/make_app.sh [OUTPUT_FOLDER]   (default: dist, beside this folder)
set -eu

cd "$(dirname "$0")/.."
output="${1:-dist}"
app="$output/CapsuleCreatures Studio.app"

swift build -c release --product ProjectTurquoise --arch arm64 --arch x86_64
binaries="$(swift build -c release --product ProjectTurquoise --arch arm64 --arch x86_64 --show-bin-path)"

mkdir -p "$app/Contents/MacOS"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp "$binaries/ProjectTurquoise" "$app/Contents/MacOS/ProjectTurquoise"

# An ad-hoc signature: Apple processors run nothing unsigned. Releases need a Developer ID signature instead.
codesign --force --sign - "$app"
lipo -archs "$app/Contents/MacOS/ProjectTurquoise"
