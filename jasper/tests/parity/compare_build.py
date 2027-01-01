#!/usr/bin/env python3
"""!Compares how a game is built with core/game_build.py (see parity.py for how to run it)."""
from __future__ import annotations

import itertools
import json
import shlex
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## Commands split into words and joined again.
COMMANDS = ("mgba -f", "'C:/Program Files/x' a", '"a b" c', r"a\ b", r'"a\"b" \x', "", "a''b", "é ü", "$x `y`", "a'b'c",
            r"'a\b'", "x=1,2:3/4@5%+-._")


def compare(both: parity.Both) -> None:
   """!Runs the comparison.
   @param both  both sides
   """
   from capsule_studio.core import game_build
   for text in COMMANDS:
      both.check("build.command", lambda t=text: shlex.join(shlex.split(t)), text=text)

   def step(s: Any) -> Any:
      return None if s is None else [s.title, s.argv, str(s.cwd), list(s.env.values()), s.shown()]

   def plans(path: Path, debug: bool, starter: list[str] | None) -> list[Any]:
      found = []
      for plan in game_build.plans(path, None, debug, True, None):
         run = plan.run if starter is None else game_build.run_step(
            plan.target, plan.out, plan.name, game_build.starter(plan.target, starter))
         output = plan.output()
         found.append([plan.target.title, str(plan.out), plan.problems, [step(s) for s in plan.steps],
                       str(output) if output else None, step(run)])
      return found

   for debug, starter, made in itertools.product([True, False], [None, ["wine", "/x/no gba.exe"]],
                                                 [None, "", "deep", ".elf"]):
      with tempfile.TemporaryDirectory() as folder:
         path = Path(folder).resolve() / "reference" / "project.json"
         path.parent.mkdir()
         path.write_text(json.dumps({"schema": "capsule.project/1", "name": "my game"}))
         if made is not None:
            for preset, ending in (("desktop-debug", ""), ("gba-release", ".gba"), ("dc-debug", ".cdi")):
               out = path.parent.parent / "build" / preset / made
               out.mkdir(parents=True)
               (out / f"capsule_my game{'.elf' if made == '.elf' else ending}").write_text("")
         both.check("build.plans", lambda p=path, d=debug, s=starter: plans(p, d, s), path=str(path), debug=debug,
                    starter=starter, engine=str(both.engine))


if __name__ == "__main__":
   sys.exit(parity.main(compare))
