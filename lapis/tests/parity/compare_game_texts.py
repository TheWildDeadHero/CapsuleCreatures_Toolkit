#!/usr/bin/env python3
"""!Compares `text codepage check` of the native program with the Python editor's on the engine's and the toolkit's
games, with letters of their texts replaced by ones their code page lacks.

   compare_game_texts.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import random
import re
import shutil
import sys
from pathlib import Path

from command_runs import CommandRuns

## What stands for some letters.
STRANGE = "éß日’öŽ\u0301"
## Data files with texts.
TEXT_SUFFIXES = {".json", ".cap", ".script", ".txt", ".cscript"}


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=3)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)
   games = sorted(p.parent.parent for root in (args.engine, args.toolkit)
                  for p in root.glob("**/reference/project.json"))
   game = [games[0]]

   def prepare(folder: Path) -> None:
      """!Copies the game.
      @param folder  where
      @return nothing
      """
      shutil.copytree(game[0], folder, dirs_exist_ok=True, ignore=shutil.ignore_patterns("build", ".git"))
      for path in sorted(folder.rglob("*")):
         if not path.is_file() or path.suffix not in TEXT_SUFFIXES or "reference" in path.parts:
            continue
         text = path.read_text(encoding="utf-8", errors="replace")
         # A letter inside a text with a space in it: names of things keep their letters.
         text = re.sub(r'(?<=[A-Za-z] )[a-z](?=[a-z ]*[.!"])', lambda m: rng.choice(STRANGE)
                       if rng.random() < 0.05 else m.group(0), text)
         path.write_text(text, encoding="utf-8")

   for chosen in games:
      game[0] = chosen
      for _ in range(args.rounds):
         runs.series(prepare, lambda _rng, _folder: ["text", "codepage", "check", "."], rng, 1)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
