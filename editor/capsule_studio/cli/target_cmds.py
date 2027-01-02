"""!`capsule-studio target ...`: the build targets of this computer's editors, and importing more of them
(core.targets; the format is in peridot/README.md).

    target list                          every target a game can choose, and where it comes from
    target import PACKAGE                checks a target package (its folder, its target.json or a .zip file) and adds
                                         it for every game; nothing of it runs
    target import PACKAGE --replace      ... in place of an older or another one with the same id
    target remove ID                     removes an imported one (a built-in one it replaced is used again)
"""
from __future__ import annotations

import argparse
from pathlib import Path

from ..core import targets
from .main import CommandError


def register(sub: argparse._SubParsersAction) -> None:
   """!Adds the command group.
   @param sub  argparse subparsers
   @return None
   """
   actions = sub.add_parser("target", help="build targets: list, import and remove them").add_subparsers(
      dest="action", required=True)
   actions.add_parser("list", help="every target and where it comes from").set_defaults(run=cmd_list)
   p = actions.add_parser("import", help="check a target package and add it for every game")
   p.add_argument("package", type=Path, help="its folder, its target.json or a .zip file")
   p.add_argument("--replace", action="store_true", help="take the place of a package with the same id")
   p.set_defaults(run=cmd_import)
   p = actions.add_parser("remove", help="remove an imported target package")
   p.add_argument("target", metavar="ID", help="its id")
   p.set_defaults(run=cmd_remove)


def cmd_list(_args: argparse.Namespace) -> int:
   """!Lists the targets, and the imported packages that can't be used.
   @param _args  parsed arguments
   @return 0
   """
   for package in targets.installed().games():
      source = f"imported: {package.folder}" if package.imported else "built-in"
      print(f"{package.target_id}: {package.name}, version {package.data['version']} ({source})")
   for problem in targets.imported().problems:
      print(f"not used: {problem}")
   return 0


def cmd_import(args: argparse.Namespace) -> int:
   """!Imports a package.
   @param args  parsed arguments
   @return 0
   """
   try:
      package = targets.import_package(args.package, args.replace)
   except targets.imports.AlreadyThere as e:
      raise CommandError(f"{e} (--replace puts it there)") from None
   except targets.library.PackageError as e:
      raise CommandError(str(e)) from None
   print(f"imported {package.name} ({package.target_id}), version {package.data['version']}: {package.folder}")
   return 0


def cmd_remove(args: argparse.Namespace) -> int:
   """!Removes an imported package.
   @param args  parsed arguments
   @return 0
   """
   try:
      print(f"removed {targets.remove_package(args.target)}")
   except targets.library.PackageError as e:
      raise CommandError(str(e)) from None
   return 0
