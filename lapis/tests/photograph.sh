#!/bin/sh
# Starts an application on a screen nobody sees and keeps a picture of it and what it printed:
#    photograph.sh FOLDER PROGRAM ARGUMENT...
# Fails when the program ended, or said that something went wrong, before the picture was taken.
set -eu

# Seconds until the window shows its game.
WAIT=${WAIT:-20}
SCREEN=1500x940x24

folder=$1
shift
mkdir -p "$folder"

xvfb-run -a -s "-screen 0 $SCREEN" sh -c '
   folder=$1 wait=$2
   shift 2
   openbox > /dev/null 2>&1 &
   "$@" > "$folder/output.txt" 2>&1 &
   program=$!
   sleep "$wait"
   import -window root "$folder/window.png"

   if ! kill -0 "$program" 2> /dev/null; then
      echo "the application ended" >> "$folder/output.txt"
      exit
   fi

   kill "$program"
' _ "$folder" "$WAIT" "$@"

cat "$folder/output.txt"

if grep -E "panicked|CRITICAL|ASSERT|the application ended" "$folder/output.txt"; then
   exit 1
fi
