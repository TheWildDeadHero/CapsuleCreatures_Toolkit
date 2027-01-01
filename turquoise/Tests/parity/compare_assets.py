#!/usr/bin/env python3
"""!Compares ProjectTurquoise's Assets page with the Python editor's (editor/capsule_studio/core/).

Both do the same to copies of the engine's sample manifests: random changes, fitting or not, compiling, drawing previews,
saving. The manifests after it, the refusals, the pictures and the saved bytes have to be the same.

   python3 turquoise/Tests/parity/compare_assets.py --engine ENGINE --probe .build/debug/TurquoiseProbe [--only PART]
"""
from __future__ import annotations

import argparse
import json
import random
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path

from assets import boxes, compiler, doors, machines, motion, plans, screens, sprites, texts
from assets.common import Case, Json, Samples, same

## The parts: how each makes its cases, and how an answer is judged.
PARTS: dict[str, tuple[Callable[[Samples], object], Callable[[Json, Json], bool]]] = {
   "compiler": (compiler.Compiler, compiler.agrees),
   "sprites": (sprites.Sprites, same),
   "texts": (texts.Texts, same),
   "boxes": (boxes.Boxes, same),
   "screens": (screens.Screens, same),
   "doors": (doors.Doors, same),
   "plans": (plans.Plans, plans.agrees),
   "machines": (machines.Machines, machines.agrees),
   "motion": (motion.Motion, motion.agrees),
}
MAX_SHOWN = 6
## Characters shown before the first difference, and in all.
SHOWN_BEFORE, SHOWN = 80, 400


def answers(probe: Path, asked: list[Case]) -> list[Json]:
   """!Turquoise's answers.
   @param probe  the probe
   @param asked  the cases
   @return an answer for each, fewer when the probe stopped
   """
   lines = "".join(json.dumps(request) + "\n" for request, _answer in asked)
   done = subprocess.run([str(probe)], input=lines, capture_output=True, text=True, encoding="utf-8", check=False)
   found = [a.get("ok", a) for a in map(json.loads, filter(None, done.stdout.split("\n")))]
   if len(found) != len(asked):
      print(f"the probe stopped after {len(found)} answers\n{done.stderr[:2000]}\n{asked[len(found)][0]}")
   return found


def difference(theirs: Json, ours: Json, judge: Callable[[Json, Json], bool], case: Json = None) -> str:
   """!The innermost place where two answers differ.
   @param theirs  the Python editor's
   @param ours    Turquoise's answer
   @param judge   tells whether two answers agree
   @param case    the request, for a list of changes
   @return it in words
   """
   steps = case.get("steps") if isinstance(case, dict) else None
   if isinstance(theirs, list) and isinstance(ours, list) and len(theirs) == len(ours):
      for i, (a, b) in enumerate(zip(theirs, ours)):
         if not judge(b, a):
            before = f"step {i} {json.dumps(steps[i])[:SHOWN * 2]}\n   " if steps else ""
            return before + difference(a, b, judge)
   a, b = json.dumps(theirs), json.dumps(ours)
   start = max(0, next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b))) - SHOWN_BEFORE)
   return f"python:    {a[start:start + SHOWN]}\n   turquoise: {b[start:start + SHOWN]}"


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Turquoise's Assets page with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--only", choices=list(PARTS), action="append")
   parser.add_argument("--rounds", type=int, default=1)
   parser.add_argument("--seed", type=int, default=1)
   options = parser.parse_args()
   failed = False
   for name in options.only or PARTS:
      # Each part changes the samples, so each gets its own copies.
      with tempfile.TemporaryDirectory() as folder:
         samples = Samples(options.engine.resolve(), Path(folder).resolve())
         make, judge = PARTS[name]
         asked = [(request, samples.without_roots(answer))
                  for request, answer in make(samples).cases(random.Random(options.seed), options.rounds)]
         found = [samples.without_roots(a) for a in answers(options.probe.resolve(), asked)]
         bad = [(case, ours) for case, ours in zip(asked, found) if not judge(ours, case[1])]
         files = samples.differing_files()
         steps = sum(len(q["steps"]) if "steps" in q else 1 for q, _a in asked)
         refused = json.dumps([a for _q, a in asked]).count('"kind": "')
         print(f"{name}: {steps} asked, {refused} refused, {len(bad)} mismatches, {len(files)} files differ", flush=True)
         for case, ours in bad[:MAX_SHOWN]:
            print(f"   {json.dumps(case[0])[:SHOWN]}\n   {difference(case[1], ours, judge, case[0])}")
         print("".join(f"   {name}\n" for name in files[:MAX_SHOWN]), end="")
         failed = failed or bool(bad) or bool(files) or len(found) != len(asked)
   return 1 if failed else 0


if __name__ == "__main__":
   sys.exit(main())
