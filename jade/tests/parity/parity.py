"""!What the comparisons of Jade with the Python editor and the engine's tools share.

A comparison is a file compare_*.py with a function `compare(both: Both) -> None`. It runs the same call on both sides
with both.check(): the Python side is a callable, Jade's side a probe of `jade serve` (src/Jade.Cli/Probes).

   python3 compare_text.py --engine ENGINE --toolkit TOOLKIT --jade "dotnet path/to/jade.dll" [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import re
import shlex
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


class Jade:
   """!A running `jade serve`."""

   def __init__(self, command: str) -> None:
      """!Starts it.
      @param command  command line that starts Jade
      """
      ## The command line that starts it.
      self.command = command
      ## The process.
      self.process = subprocess.Popen([*shlex.split(command), "serve"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                      text=True, encoding="utf-8")

   def ask(self, call: str, arguments: dict[str, Json]) -> dict[str, Json]:
      """!Calls a probe.
      @param call       its name
      @param arguments  its arguments
      @return {"result": value}, {"error": text} or {"crash": text}
      """
      assert self.process.stdin is not None and self.process.stdout is not None
      self.process.stdin.write(json.dumps({"call": call, **arguments}) + "\n")
      self.process.stdin.flush()
      line = self.process.stdout.readline()
      if not line:
         raise RuntimeError(f"jade ended during {call}")
      answer: dict[str, Json] = json.loads(line)
      return answer

   def __enter__(self) -> Jade:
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

   def __init__(self, engine: Path, toolkit: Path, jade: Jade, rounds: int, seed: int) -> None:
      """!Makes the Python editor importable.
      @param engine   engine checkout
      @param toolkit  toolkit checkout
      @param jade     the running Jade
      @param rounds   how often random parts repeat
      @param seed     random seed
      """
      ## Engine checkout.
      self.engine = engine
      ## Toolkit checkout.
      self.toolkit = toolkit
      ## Jade.
      self.jade = jade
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
      1 and 0 as Jade does, but shows them as "[True, 255]".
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
      theirs = self.jade.ask(call, json.loads(json.dumps(arguments)))
      if ours == theirs or (not exact_errors and "error" in ours and "error" in theirs):
         outcome = "refusals" if "error" in ours else "results"
         self.counts[f"{call} {outcome}"] = self.counts.get(f"{call} {outcome}", 0) + 1
         return
      self.failures.append(f"{call} {note}\n  given:  {json.dumps(arguments)[:MAX_VALUE]}\n"
                           f"  python: {json.dumps(ours)[:MAX_VALUE]}\n  jade:   {json.dumps(theirs)[:MAX_VALUE]}")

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
   parser.add_argument("--jade", required=True)
   parser.add_argument("--rounds", type=int, default=2)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine.resolve())
   with Jade(args.jade) as jade:
      both = Both(args.engine.resolve(), args.toolkit.resolve(), jade, args.rounds, args.seed)
      compare(both)
   print(", ".join(f"{n} {what}" for what, n in both.counts.items()))
   for text in both.failures[:MAX_SHOWN]:
      print(f"MISMATCH {text}")
   print(f"{len(both.failures)} mismatches")
   return 1 if both.failures else 0
