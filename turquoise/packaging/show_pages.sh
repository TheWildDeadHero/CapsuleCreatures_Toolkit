#!/bin/sh
# Starts the application on every page of the engine's sample games and keeps a picture of each. Needs macOS.
# Usage: packaging/show_pages.sh PROGRAM ENGINE_FOLDER PICTURE_FOLDER VIEW [--parts]
# VIEW is the layout: native or python. With --parts, each tab of each page gets a picture too.
# Fails when a page does not open. The first one that stops the program is started again in the debugger, which says
# where it stopped.
set -u

program="$1"
engine="$2"
pictures="$3"
view="$4"
parts="${5:-}"
failed=""
is_traced=no

mkdir -p "$pictures"

show()
{
   page="$1"
   game="$engine/apps/$2/reference/project.json"

   if "$program" --view "$view" --snapshot "$pictures/$page.png" --page "$page" ${parts:+"$parts"} "$game"
   then
      return
   fi

   failed="$failed $page"

   if [ "$is_traced" = no ]
   then
      is_traced=yes
      # It stops where a system library reports an error ("po" shows its text), or where the program breaks off.
      lldb --batch --one-line "breakpoint set --name objc_exception_throw" --one-line run \
         --one-line "thread backtrace" --one-line 'po $arg1' --one-line-on-crash "thread backtrace" \
         -- "$program" --view "$view" --snapshot "$pictures/$page.png" --page "$page" ${parts:+"$parts"} "$game" \
         < /dev/null
   fi
}

for page in world assets scripts battle bestiary project plugins
do
   show "$page" sandbox_map
done

show audio sandbox_audio
ls -l "$pictures"

if [ -n "$failed" ]
then
   echo "These pages did not open:$failed" >&2
   exit 1
fi
