#!/usr/bin/env python3
"""!Builds the engine's bench for a battle with the native program, and compares what both editors make of made up
scenarios on it: every record, row and message, expected transcripts, and a build that fails.

   python3 compare_bench_runs.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM --work FOLDER [--rounds N]
      [--seed N]

FOLDER: an empty folder, or one of an earlier run (its build is used again).
"""
from __future__ import annotations

import argparse
import json
import random
import shutil
import sys
from pathlib import Path

import bench_scenarios as made
from command_runs import CommandRuns
from compare_battle_commands import Battle


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--work", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=20)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)
   game = args.work.resolve() / "game"
   if not game.is_dir():
      shutil.copytree(args.engine / "samples" / "starter", game)
   (game / "bench").mkdir(exist_ok=True)
   battle = Battle(game, "battle.json", rng)
   good = text = ""
   runs.native(game, ["battle", "battle.json", "bench", "build", "--jobs", "2"])
   count = same = went = 0
   for number in range(args.rounds):
      data = made.scenario(battle, 0.01)
      data["step_limit"] = 2000
      (game / "bench" / "made.json").write_text(json.dumps(data), encoding="utf-8")
      wanted = rng.choice(["", text, text.replace("turn", "Turn", 1), text + "more\n"])
      (game / "bench" / "x.expected.txt").write_text(wanted, encoding="utf-8")
      for words in (["run", "made",
                     "--json"], ["run", "made", "--trace",
                                 rng.choice(["rng", "vm,events",
                                             "rng,vm,events"])], ["check",
                                                                  "made"], ["run", "made",
                                                                            "--save-expected"], ["check", "made"]):
         line = ["battle", "battle.json", "bench", *words, "--jobs", "2"]
         saved = {p: p.read_bytes() for p in (game / "bench").iterdir()}
         first = runs.python(game, line)
         after = {p: p.read_bytes() for p in (game / "bench").iterdir()}
         for p in after:
            p.unlink()
         for p, content in saved.items():
            p.write_bytes(content)
         second = runs.native(game, line)
         first, second = ((s, "\n".join(
            sorted(l for l in t.split("\n") if not l.startswith("bench: [") and not l.startswith("bench: --"))))
                          for s, t in (first, second))
         own = {p: p.read_bytes() for p in (game / "bench").iterdir()}
         count += 1
         went += first[0] == 0
         if first == second and after == own:
            same += 1
         else:
            a, b = first[1].split("\n"), second[1].split("\n")
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            print(number, words, first[0], second[0], "files" if after != own else "",
                  f"\n   python: {a[at:at + 2]}\n   native: {b[at:at + 2]}"[:900])
         if words[-1] == "--save-expected" and first[0] == 0:
            path = game / "bench" / (data["expect"] if "expect" in data else "made.expected.txt")
            text = path.read_text(encoding="utf-8") if path.is_file() else good
   print(f"{same} of {count} commands do the same ({went} went through)")
   return int(same != count)


if __name__ == "__main__":
   sys.exit(main())
