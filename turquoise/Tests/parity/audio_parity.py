"""!What the comparisons of ProjectTurquoise's audio with the Python editor and the engine's tools share.

A comparison is a file compare_*.py with a function `compare(both: Both) -> None`. It runs the same call on both sides
with both.check(): the Python side is a callable, the other side a call of TurquoiseProbe
(Sources/TurquoiseProbe/Audio*.swift).

   python3 turquoise/Tests/parity/compare_audio.py --engine ENGINE --probe .build/debug/TurquoiseProbe
      [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import TracebackType
from typing import Any

## The toolkit's folder with the Python editor (this file is in turquoise/Tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
## A parsed JSON value.
Json = Any
## Disagreements shown before the rest is only counted.
MAX_SHOWN = 20
## Characters of a value shown in a disagreement.
MAX_VALUE = 600
## Values put into a damaged manifest.
BROKEN_VALUES = (None, True, -1, 0, 3, 99999, 1.5, "", "nothing", "a:b", [], [1], {}, {"x": 1})


class Probe:
   """!A running TurquoiseProbe."""

   def __init__(self, program: Path) -> None:
      """!Starts it.
      @param program  the built TurquoiseProbe
      """
      ## The process.
      self.process = subprocess.Popen([str(program)], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                      text=True, encoding="utf-8")

   def ask(self, call: str, arguments: dict[str, Json]) -> dict[str, Json]:
      """!Makes a call.
      @param call       its name
      @param arguments  its arguments
      @return {"ok": value} or {"error": text}
      """
      assert self.process.stdin is not None and self.process.stdout is not None
      self.process.stdin.write(json.dumps({"call": call, **arguments}) + "\n")
      self.process.stdin.flush()
      line = self.process.stdout.readline()
      if not line:
         raise RuntimeError(f"the probe ended during {call}")
      answer: dict[str, Json] = json.loads(line)
      return answer

   def __enter__(self) -> Probe:
      """!@return itself"""
      return self

   def __exit__(self, kind: type[BaseException] | None, error: BaseException | None,
                trace: TracebackType | None) -> None:
      """!Ends the process."""
      assert self.process.stdin is not None
      self.process.stdin.close()
      self.process.wait()


def difference(ours: Json, theirs: Json, place: str = "") -> str:
   """!Where two values differ first.
   @param ours    the Python side's
   @param theirs  the other side's
   @param place   the place of both in the whole answer
   @return the place and both values there, or an empty text
   """
   if isinstance(ours, dict) and isinstance(theirs, dict) and list(ours) == list(theirs):
      pairs = [(f"{place}.{key}", ours[key], theirs[key]) for key in ours]
   elif isinstance(ours, list) and isinstance(theirs, list) and len(ours) == len(theirs):
      pairs = [(f"{place}[{i}]", a, b) for i, (a, b) in enumerate(zip(ours, theirs))]
   else:
      return "" if ours == theirs else \
         f"{place}\n  python: {json.dumps(ours)[:MAX_VALUE]}\n  swift:  {json.dumps(theirs)[:MAX_VALUE]}"
   return next((found for at, a, b in pairs if (found := difference(a, b, at))), "")


class Both:
   """!Runs calls on both sides and counts where they agree."""

   def __init__(self, engine: Path, probe: Probe, rounds: int, seed: int) -> None:
      """!Makes the Python editor importable.
      @param engine   engine checkout
      @param probe    the running probe
      @param rounds   how often random parts repeat
      @param seed     random seed
      """
      ## Engine checkout.
      self.engine = engine
      ## The probe.
      self.probe = probe
      ## How often random parts repeat.
      self.rounds = rounds
      ## Random numbers.
      self.random = random.Random(seed)
      ## Calls that agreed, by name and outcome.
      self.counts: dict[str, int] = {}
      ## Disagreements.
      self.failures: list[str] = []
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      sys.path.insert(0, str(engine / "tools"))

   def check(self, call: str, python: Callable[[], Json], *, exact_errors: bool = True, note: str = "",
             **arguments: Json) -> None:
      """!Compares one call.
      @param call          the call's name
      @param python        the same call on the Python side; an exception is its refusal
      @param exact_errors  whether refusals must use the same words (else both must refuse)
      @param note          what is compared, for a disagreement
      @param arguments     the call's arguments
      @return None
      """
      try:
         ours: dict[str, Json] = {"ok": json.loads(json.dumps(python()))}
      except Exception as e:   # the tools' own errors, and Python's on input they do not expect
         ours = {"error": str(e)}
      theirs = self.probe.ask(call, json.loads(json.dumps(arguments)))
      if ours == theirs or (not exact_errors and "error" in ours and "error" in theirs):
         outcome = "refusals" if "error" in ours else "results"
         self.counts[f"{call} {outcome}"] = self.counts.get(f"{call} {outcome}", 0) + 1
         return
      given = {name: value for name, value in arguments.items() if name != "manifest"}
      self.failures.append(f"{call} {note}\n  given:  {json.dumps(given)[:MAX_VALUE]}\n"
                           f"  answer{difference(ours, theirs)}")

   def damage(self, value: Json) -> Json:
      """!Replaces one value somewhere in a manifest, in place.
      @param value  the manifest
      @return it
      """
      node = value
      while True:
         keys = list(node) if isinstance(node, dict) else list(range(len(node)))
         if not keys:
            return value
         key = self.random.choice(keys)
         if not isinstance(node[key], (dict, list)) or not node[key] or self.random.random() < 0.3:
            node[key] = copy.deepcopy(self.random.choice(BROKEN_VALUES))
            return value
         node = node[key]


def main(compare: Callable[[Both], None]) -> int:
   """!Runs a comparison from the command line.
   @param compare  the comparison
   @return exit status
   """
   parser = argparse.ArgumentParser()
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=2)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   with Probe(args.probe.resolve()) as probe:
      both = Both(args.engine.resolve(), probe, args.rounds, args.seed)
      compare(both)
   print(", ".join(f"{n} {what}" for what, n in both.counts.items()))
   for text in both.failures[:MAX_SHOWN]:
      print(f"MISMATCH {text}")
   print(f"{len(both.failures)} mismatches")
   return 1 if both.failures else 0
