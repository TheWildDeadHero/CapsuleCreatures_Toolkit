#!/usr/bin/env python3
"""!Builds the bench with both sides and compares what the engine's scenarios do in it. The builds take some minutes
(see parity.py for how to run it)."""
from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## The battle the engine's scenarios are for.
BATTLE = Path("samples") / "starter" / "battle.json"


def compare(both: parity.Both) -> None:
   """!Runs the same scenarios with both sides.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core import bench
   from capsule_studio.core.workspace import Workspace

   battle = both.engine / BATTLE
   project = core.BattleProject.open(battle, Workspace())
   with tempfile.TemporaryDirectory() as folder:
      runner = bench.Runner()
      program = runner.build(project, cache=Path(folder) / "python")
      for path in sorted((both.engine / "tests" / "bench" / "starter").glob("*.json")):
         scenario = json.loads(path.read_text(encoding="utf-8"))
         for traces in ([], ["rng", "vm", "events"]):

            def run() -> dict[str, Any]:
               """!The run as the editor shows it."""
               made = runner.run(program, scenario, traces)
               return {"transcript": made.transcript(), "errors": made.errors(), "ok": made.ok(),
                       "events": [[one.index, one.kind, one.turn, one.text, one.draws]
                                  for one in made.events(set(bench.RECORD_KINDS) - {"bench"})],
                       "places": [[one.owner, one.hook, one.pc, one.file, one.line, one.col, one.template]
                                  for one in made.trace_positions()]}

            both.check("bench.run", run, path=str(battle), engine=str(both.engine),
                       cache=str(Path(folder) / "jasper"), scenario=scenario, traces=traces)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
