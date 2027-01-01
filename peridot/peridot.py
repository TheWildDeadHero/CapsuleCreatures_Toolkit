#!/usr/bin/env python3
"""!Target packages on the command line (ProjectPeridot, D-1; README.md beside this file).

   peridot.py list [--game FOLDER]              the targets, and what this computer lacks for each
   peridot.py check [FOLDER...]                 checks the built-in packages, and the packages in the folders given
   peridot.py show ID [--game FOLDER]           one package as JSON, with `extends` applied
   peridot.py profile ID... [--game FOLDER]     the strictest limits over some targets, and which targets set them

--game adds the packages a game lists in its reference/project.json ("target_packages"). Nothing here builds a game
or runs a file of a package.
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from target_packages import hosts, library, manifest

## Spaces per level of the JSON `show` prints.
JSON_INDENT = 3


def _list(known: library.Library, host: hosts.Host) -> None:
   """!Prints every target, what is missing to build it, and the emulators found.
   @param known  the packages
   @param host   this computer
   @return None
   """
   for package in known.games():
      print(f"{package.target_id}: {package.name}{' (from the game)' if package.external else ''}")
      if not package.builds_on(host.system):
         print(f"   cannot be built on {host.system}")
         continue
      missing = host.missing_tools(package)
      print(f"   toolchain: {'missing ' + '; '.join(missing) if missing else 'ready'}")
      if package.run_kind == manifest.RUN_EMULATOR:
         found = host.emulators(package)
         for emulator in found:
            needs = f" (needs {'; '.join(emulator.missing_firmware)})" if emulator.missing_firmware else ""
            print(f"   emulator: {' '.join(emulator.command)}{needs}")
         if not found:
            print(f"   {hosts.wanted(package)}")


def main(argv: list[str] | None = None) -> int:
   """!Runs the command line.
   @param argv  arguments, or None for the program's own
   @return exit status: 0, or 1 when a package does not fit
   """
   parser = argparse.ArgumentParser(prog="peridot.py", description="Target packages: list, check and show them.")
   commands = parser.add_subparsers(dest="command", required=True)
   commands.add_parser("list", help="the targets, and what this computer lacks for each")
   commands.add_parser("check", help="check packages").add_argument("folders", nargs="*", type=Path)
   commands.add_parser("show", help="one package as JSON").add_argument("target")
   commands.add_parser("profile", help="the strictest limits over some targets").add_argument("targets", nargs="+")
   for name in ("list", "show", "profile"):
      commands.choices[name].add_argument("--game", type=Path, help="a game's folder, for the packages it lists")
   args = parser.parse_args(argv)
   try:
      if args.command == "check":
         known = library.Library(external=args.folders)
         print(f"{len(known.packages)} package(s) fit the format")
         return 0
      known = library.Library(external=library.game_packages(args.game) if args.game is not None else ())
      if args.command == "list":
         _list(known, hosts.Host())
      elif args.command == "show":
         # Paths became absolute Path objects when the package was read.
         print(json.dumps(known.game(args.target).data, indent=JSON_INDENT, default=lambda p: p.as_posix()))
      else:
         profile = known.profile(args.targets)
         for key, value in profile.values.items():
            print(f"{key}: {json.dumps(value)} ({', '.join(profile.sources[key]) or 'all together'})")
   except manifest.PackageError as e:
      print(f"error: {e}", file=sys.stderr)
      return 1
   return 0


if __name__ == "__main__":
   sys.exit(main())
