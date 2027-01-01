#!/usr/bin/env python3
"""!Compares ProjectTurquoise's battle compiler and battle editing with the Python ones: compiled values, the words of
every refusal and check, and saved files, on the engine's samples and on random damage and edits of them.

   python3 turquoise/Tests/parity/compare_battle.py --engine ENGINE --probe .build/debug/TurquoiseProbe
"""
from __future__ import annotations

import argparse
import os
import random
import sys
from pathlib import Path

from battle_parity.compiling import Compiling
from battle_parity.editing import Editing

## The toolkit's folder with the Python editor (this file is in turquoise/Tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
MAX_SHOWN = 12


def main() -> int:
   """!Runs the comparisons.
   @return 0 when nothing differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, default=os.environ.get("CAPSULE_ENGINE"))
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--compiles", type=int, default=300, help="damaged manifests to compile")
   parser.add_argument("--edits", type=int, default=200, help="battle data to edit, some edits each")
   parser.add_argument("--only", default="", help="the start of the edit functions to compare")
   parser.add_argument("--with", dest="having", default="",
                       help="edit only samples with this text in one of their files")
   parser.add_argument("--words", action="store_true", help="also show the edits' refusals and how often each came")
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine)
   sys.path[:0] = [str(EDITOR), str(args.engine / "tools")]
   rng = random.Random(args.seed)

   compiling = Compiling(args.engine, args.probe)
   wrong = compiling.run(rng, args.compiles) if args.compiles else []
   print(f"compiling: {len(compiling.samples)} samples and {args.compiles} damaged ones, {compiling.refused} refused, "
         f"{sum(compiling.crashes.values())} stop the engine's compiler {compiling.crashes}: {len(wrong)} mismatches")
   for line in wrong[:MAX_SHOWN]:
      print("  ", line)
   editing = Editing(compiling.samples, args.probe, compiling.page, args.only, args.having)
   different = editing.run(rng, args.edits)
   print(f"editing: {args.edits} battles, {editing.done.total()} edits of {len(editing.done)} functions, "
         f"{editing.refused.total()} refused, {editing.stopped.total()} stop the Python core {dict(editing.stopped)}: "
         f"{len(different)} mismatches")
   if args.words:
      print("\n".join(f"   {count} {words}" for words, count in editing.words.most_common()))
   wrong += different
   for line in different[:MAX_SHOWN]:
      print("  ", line)
   return 1 if wrong else 0


if __name__ == "__main__":
   sys.exit(main())
