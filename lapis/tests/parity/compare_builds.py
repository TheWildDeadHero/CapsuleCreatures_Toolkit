#!/usr/bin/env python3
"""!Compares the plans of `build` of the native program with the Python editor's, on made-up computers: each has some of
the toolchains and emulators and sets some variables. They are those of ProjectTurquoise's comparison.

   compare_builds.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import os
import random
import sys
from pathlib import Path
from unittest import mock

from command_runs import CommandRuns

## Made-up computers in a round.
COMPUTERS = 50


class ComputerRuns(CommandRuns):
   """!Commands on a made-up computer, whose folders and variables lie in the folder they run in."""

   ## The computer's variables; `@/` starts a path in its folder.
   environment: dict[str, str] = {}

   def computer(self, folder: Path) -> mock._patch_dict:
      """!The computer's variables in place of this one's.
      @param folder  its folder
      @return what sets them while it is entered
      """
      from project_checks import case   # pylint: disable=import-outside-toplevel
      variables = {"CAPSULE_ENGINE": os.environ["CAPSULE_ENGINE"], **case.placed(self.environment, folder)}
      return mock.patch.dict(os.environ, variables, clear=True)

   def python(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!Runs a command with the Python editor.
      @param folder  the computer
      @param words   the command line
      @return the exit status and what it printed
      """
      with self.computer(folder):
         return super().python(folder, words)

   def native(self, folder: Path, words: list[str]) -> tuple[int, str]:
      """!Runs a command with the native program.
      @param folder  the computer
      @param words   the command line
      @return the exit status and what it printed
      """
      with self.computer(folder):
         return super().native(folder, words)


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=4)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   sys.path.insert(0, str(args.toolkit.resolve() / "turquoise" / "Tests" / "parity"))
   runs = ComputerRuns(args.engine.resolve(), args.toolkit.resolve(), str(Path(args.native).resolve()))
   from project_checks import builds, case   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)

   for made in builds.cases(rng, COMPUTERS * args.rounds, args.engine):
      values = made.values
      runs.environment = values["environment"]
      game = values["path"].removeprefix(case.HERE)
      plan = ["build", game, "--dry-run", "--target", values["target"],
              *(["--debug"] if values["debug"] else []), *(["--run"] if values["run"] else [])]
      commands = iter([plan, ["build", game, "--list"]])

      def prepare(folder: Path, files: dict[str, str | bytes] = made.files) -> None:
         """!Puts the computer's files into its folder.
         @param folder  where
         @param files   the files
         @return nothing
         """
         case.write_files(folder, files)
         for program in (folder / "bin").iterdir():
            program.chmod(0o755)

      runs.series(prepare, lambda _rng, _folder, left=commands: next(left), rng, 2)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
