"""!What the comparisons of Jasper's pages with the Python editor and the engine's tools share.

A comparison is a file compare_*.py with a function `compare(both: Both) -> None`. It runs the same call on both sides
with both.check(): the Python side is a callable, Jasper's side a call of its test helper (tests/probe).

   python3 compare_assets.py --engine ENGINE --toolkit TOOLKIT --probe BUILD/jasper_probe [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import re
import subprocess
import sys
from collections.abc import Callable
from pathlib import Path
from types import TracebackType
from typing import Any

## A parsed JSON value.
Json = Any
## Disagreements shown before the rest is only counted.
MAX_SHOWN = 20
## Characters of a value shown in a disagreement.
MAX_VALUE = int(os.environ.get("PARITY_SHOWN", "600"))
## Values put into a damaged manifest.
BROKEN_VALUES = (None, True, -1, 0, 3, 99999, 1.5, "", "nothing", "a:b", [], [1], {}, {"x": 1})


class Probe:
   """!A running test helper of Jasper (tests/probe)."""

   def __init__(self, program: Path) -> None:
      """!Starts it.
      @param program  the helper's program file
      """
      ## The process.
      self.process = subprocess.Popen([str(program)], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True,
                                      encoding="utf-8")

   def ask(self, call: str, arguments: dict[str, Json]) -> dict[str, Json]:
      """!Makes a call.
      @param call       its name
      @param arguments  its arguments
      @return {"result": value} or {"error": text}
      """
      assert self.process.stdin is not None and self.process.stdout is not None
      self.process.stdin.write(json.dumps({"call": call, **arguments}) + "\n")
      self.process.stdin.flush()
      line = self.process.stdout.readline()
      if not line:
         raise RuntimeError(f"the probe ended during {call}: {json.dumps(arguments)[:MAX_VALUE]}")
      answer: dict[str, Json] = json.loads(line)
      return {"result": answer["ok"]} if "ok" in answer else answer

   def __enter__(self) -> Probe:
      """!@return itself"""
      return self

   def __exit__(self, kind: type[BaseException] | None, error: BaseException | None,
                trace: TracebackType | None) -> None:
      """!Ends the process."""
      assert self.process.stdin is not None
      self.process.stdin.close()
      self.process.wait()


class Both:
   """!Runs calls on both sides and counts where they agree."""

   def __init__(self, engine: Path, toolkit: Path, probe: Probe, rounds: int, seed: int) -> None:
      """!Makes the Python editor importable.
      @param engine   engine checkout
      @param toolkit  toolkit checkout
      @param probe    the running test helper
      @param rounds   how often random parts repeat
      @param seed     random seed
      """
      ## Engine checkout.
      self.engine = engine
      ## Toolkit checkout.
      self.toolkit = toolkit
      ## The test helper.
      self.probe = probe
      ## How often random parts repeat.
      self.rounds = rounds
      ## Random numbers.
      self.random = random.Random(seed)
      ## Calls that agreed, by name and outcome.
      self.counts: dict[str, int] = {}
      ## Disagreements.
      self.failures: list[str] = []
      sys.path.insert(0, str(toolkit / "editor"))
      sys.path.insert(0, str(engine / "tools"))

   @staticmethod
   def plain_ranges(words: str) -> str:
      """!Writes the bounds of ranges as numbers. A damaged file may give true or false for one; Python takes them for
      1 and 0 as Jasper does, but shows them as "[True, 255]".
      @param words  a refusal
      @return it with "[1, 255]"
      """
      return re.sub(r"\[(\w+), (\w+)\]", lambda found: found[0].replace("True", "1").replace("False", "0"), words)

   def check(self, call: str, python: Callable[[], Json], *, exact_errors: bool = True, note: str = "",
             **arguments: Json) -> None:
      """!Compares one call.
      @param call          the probe's name
      @param python        the same call on the Python side; an exception is its refusal
      @param exact_errors  whether refusals must use the same words (else both must refuse)
      @param note          what is compared, for a disagreement
      @param arguments     the probe's arguments
      @return None
      """
      try:
         ours: dict[str, Json] = {"result": json.loads(json.dumps(python()))}
      except Exception as e:   # the tools' own errors, and Python's on input they do not expect
         ours = {"error": self.plain_ranges(str(e))}
      theirs = self.probe.ask(call, json.loads(json.dumps({"engine": str(self.engine), **arguments})))
      if ours == theirs or (not exact_errors and "error" in ours and "error" in theirs):
         outcome = "refusals" if "error" in ours else "results"
         self.counts[f"{call} {outcome}"] = self.counts.get(f"{call} {outcome}", 0) + 1
         return
      self.failures.append(f"{call} {note}\n  given:  {json.dumps(arguments)[:MAX_VALUE]}\n"
                           f"  python: {json.dumps(ours)[:MAX_VALUE]}\n  jasper: {json.dumps(theirs)[:MAX_VALUE]}")

   def check_known(self, call: str, python: Callable[[], Json], known: tuple[type[Exception], ...],
                   **arguments: Json) -> None:
      """!Compares one call; a refusal the tools make themselves must use the same words, while an exception Python
      raises on input its tools do not expect only has to be a refusal in Jasper too.
      @param call       the probe's name
      @param python     the same on the Python side
      @param known      the tools' own errors
      @param arguments  the probe's arguments
      @return None
      """
      error: Exception | None = None
      result: Json = None
      try:
         result = python()
      except Exception as e:   # reported to check() as it is
         error = e

      def answer() -> Json:
         """!Gives the result, or raises the error again."""
         if error is not None:
            raise error
         return result

      self.check(call, answer, exact_errors=error is None or isinstance(error, known), **arguments)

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
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=2)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine.resolve())
   with Probe(args.probe.resolve()) as probe:
      both = Both(args.engine.resolve(), args.toolkit.resolve(), probe, args.rounds, args.seed)
      compare(both)
   print(", ".join(f"{n} {what}" for what, n in both.counts.items()))
   for text in both.failures[:MAX_SHOWN]:
      print(f"MISMATCH {text}")
   print(f"{len(both.failures)} mismatches")
   return 1 if both.failures else 0
