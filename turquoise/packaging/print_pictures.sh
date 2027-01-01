#!/bin/sh
# Prints small copies of a folder's pictures as text, each between "picture NAME" and "end NAME". Needs macOS.
# Usage: packaging/print_pictures.sh PICTURE_FOLDER
set -eu

small="$(mktemp -d)"
trap 'rm -rf "$small"' EXIT
WIDTH=1000
QUALITY=50
LINE=1000

for picture in "$1"/*.png
do
   [ -f "$picture" ] || continue
   name="$(basename "$picture" .png)"
   sips --resampleWidth "$WIDTH" -s format jpeg -s formatOptions "$QUALITY" "$picture" --out "$small/$name.jpg" > /dev/null
   echo "picture $name"
   base64 -i "$small/$name.jpg" | fold -w "$LINE"
   echo "end $name"
done
