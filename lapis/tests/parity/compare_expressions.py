#!/usr/bin/env python3
"""!Compares how the Python editor and the native program read made up expressions: the parts they colour, the names
nothing has, the words they offer and what they say is wrong.

   python3 compare_expressions.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--count N] [--seed N]
"""
from __future__ import annotations

import argparse
import json
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

## The kinds of parts as the native program names them.
KINDS = {
   "number": "Number",
   "input": "Input",
   "species_field": "SpeciesField",
   "constant": "Constant",
   "function": "Function",
   "bit_operator": "BitOperator",
   "operator": "Operator",
   "unknown": "Unknown",
   "invalid": "Invalid"
}
## What expressions are made of.
PIECES = ("a", "level", "species.x", "species.y", "MAX", "min", "max", "own", "(", ")", ",", "+", "-", "~", "&", "&&",
          "|", "<<", ">=", "=", "==", "!", "!=", "@", "é", "12", "3x", "a.b", "a.", "a.5", ".", " ", "  ", "\n", "\t",
          "_x", "#", "//", "if")
## Most differences to show.
SHOWN = 10


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--count", type=int, default=6000)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine)
   sys.path.insert(0, str(args.toolkit / "editor"))
   from capsule_studio.core import expressions   # pylint: disable=import-outside-toplevel,import-error
   rng = random.Random(args.seed)
   names = expressions.Names(["a", "level", "species.x"], ["MAX", "K"], {**expressions.functions(), "own": 1})
   calls, wanted = [], []
   for _ in range(args.count):
      text = "".join(rng.choice(PIECES) + rng.choice(["", " ", ""]) for _ in range(rng.randrange(9)))
      calls.append({
         "call": "expression",
         "text": text,
         "inputs": names.inputs,
         "constants": names.constants,
         "functions": names.functions
      })
      parts, bare = ([[s.start, s.end, KINDS[s.kind]] for s in expressions.spans(text, known)]
                     for known in (names, None))
      wanted.append({
         "parts": parts,
         "bare": bare,
         "problem": expressions.check(text, names),
         "unknown": expressions.unknown_names(text, names),
         "words": expressions.completion_words(names)
      })
   with tempfile.TemporaryDirectory() as folder:
      file = Path(folder) / "calls.json"
      file.write_text(json.dumps(calls), encoding="utf-8")
      run = subprocess.run(
         [args.native, "developer", "compile-battle", str(file)], capture_output=True, text=True, check=True)
   found = [json.loads(line).get("ok") for line in run.stdout.splitlines()]
   differing = [(call["text"], want, got) for call, want, got in zip(calls, wanted, found, strict=True) if want != got]
   for text, want, got in differing[:SHOWN]:
      print(f"{text!r}\n   python: {want}\n   native: {got}")
   print(f"{len(calls) - len(differing)} of {len(calls)} expressions are read the same")
   return int(bool(differing))


if __name__ == "__main__":
   sys.exit(main())
