#!/bin/sh
# Builds "CapsuleCreatures Studio.app" for Intel and Apple processors. Needs macOS with Xcode.
# Usage: packaging/make_app.sh [OUTPUT_FOLDER]   (default: dist, beside this folder)
# The engine goes into the application too: the checkout CAPSULE_ENGINE names, or the one beside the toolkit. So does a
# Python of its own, which is downloaded. That needs Python 3.12 or later here.
set -eu

cd "$(dirname "$0")/.."
output="${1:-dist}"
app="$output/CapsuleCreatures Studio.app"

swift build -c release --product ProjectTurquoise --arch arm64 --arch x86_64
binaries="$(swift build -c release --product ProjectTurquoise --arch arm64 --arch x86_64 --show-bin-path)"

mkdir -p "$app/Contents/MacOS"
cp packaging/Info.plist "$app/Contents/Info.plist"
cp "$binaries/ProjectTurquoise" "$app/Contents/MacOS/ProjectTurquoise"

# What the program reads besides its own code: the toolkit's templates and its Python code, which runs plugins, and the
# engine. They keep the places they have in their checkouts.
resources="$app/Contents/Resources"
rm -rf "$resources"
mkdir -p "$resources/toolkit/editor" "$resources/toolkit/turquoise"

copy()
{
   rsync -a --exclude __pycache__ --exclude .git --exclude .venv --exclude "/tests" --exclude "/build*" "$1" "$2"
}

copy ../editor/capsule_studio "$resources/toolkit/editor/"
copy ../toolkit "$resources/toolkit/"
copy ../peridot "$resources/toolkit/"
copy python "$resources/toolkit/turquoise/"

for engine in "${CAPSULE_ENGINE:-}" ../../engine ../../CapsuleCreatures_Engine
do
   if [ -n "$engine" ] && [ -f "$engine/tools/connectors.py" ]
   then
      copy "$engine/" "$resources/engine/"
      break
   fi
done

if [ ! -d "$resources/engine" ]
then
   echo "warning: no engine found, so the application has none inside; name one in CAPSULE_ENGINE" >&2
fi

python3 ../packaging/complete_editor.py macos-universal "$resources" --python-only

# An ad-hoc signature: Apple processors run nothing unsigned. Releases need a Developer ID signature instead.
codesign --force --sign - "$app"
lipo -archs "$app/Contents/MacOS/ProjectTurquoise"
