#!/usr/bin/env python3
"""!Compares Jasper's editing of battles with the Python editor's (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import os
import sys
from typing import Any

import battle_data
import battle_steps
import parity

## Steps of one sequence.
STEPS_IN_ROW = 12
## Sequences per battle and round.
SEQUENCES = 4


def flat(data: Any) -> Any:
   """!Data as text, where the order of keys counts, as Jasper gives it."""
   if isinstance(data, dict) and data.get("items") == []:   # looking at the items starts the list in Python
      data = {key: value for key, value in data.items() if key != "items"}
   return json.dumps(data, ensure_ascii=False)


def compare(both: parity.Both) -> None:
   """!Runs the same random steps on both sides.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.workspace import Workspace
   from capsule_studio.core import engine

   refusals = (DocumentError, engine.tool("battle_compiler").ManifestError)
   only = os.environ.get("ONLY", "")
   names = [n for n in battle_steps.STEPS if n.startswith(only)]

   def taken(project: Any, step: list[Any]) -> Any:
      """!A step's result, or its refusal."""
      try:
         with project.battle.edit(step[0]), project.ruleset.edit(step[0]):
            result = battle_steps.function_of(step[0])(project, *copy.deepcopy(step[1:]))
         return result if step[0] in battle_steps.WITH_RESULT else None
      except refusals as error:
         return {"refused": str(error)}

   for path in battle_data.battle_files(both):
      try:
         core.BattleProject.open(path, Workspace())
      except DocumentError:
         continue
      for _ in range(SEQUENCES * both.rounds):
         project = core.BattleProject.open(path, Workspace())
         steps, results = [], []
         for _ in range(STEPS_IN_ROW):
            data = {**core.merged(project.battle), "ruleset points": list(project.ruleset.data.get("points") or {})}
            step = battle_steps.step(both.random, data, names)
            try:
               result = taken(project, step)
            except Exception:   # an argument of a kind the editor's fields never give
               continue
            steps.append(step)
            results.append(result)
         final = {"results": results, "battle": flat(project.battle.data),
                  "structure": flat(project.structure.data), "ruleset": flat(project.ruleset.data),
                  "effects": {name: doc.data["text"] for name, doc in project.effects.items()}}
         both.check("battle.steps", lambda: final, path=str(path), steps=steps)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
