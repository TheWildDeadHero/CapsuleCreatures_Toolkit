#!/usr/bin/env python3
"""!Compares turning the stages, type charts and AI flags of older versions into today's (see parity.py for how to run
it)."""
from __future__ import annotations

import json
import shutil
import sys
import tempfile
from pathlib import Path
from random import Random
from typing import Any

import battle_data
import parity
from compare_battle_edits import flat

## What a cell of an old chart could say.
MULTIPLIERS = (0, 0.25, 0.5, 1, 1.0, 2, 4, "ko", 3, True)
## The former flags, and one that never was.
FLAGS = ("damage", "avoid_useless", "status", "save_resources")


def make_old(random: Random, battle: dict[str, Any], structure: dict[str, Any]) -> None:
   """!Writes a battle's stages, chart and foes as older versions did.
   @param random     the draws
   @param battle     the content, changed in place
   @param structure  the structure, changed in place
   @return None
   """
   def owner(key: str) -> dict[str, Any]:
      """!The file that states something."""
      return battle if key in battle else structure

   stats = [s for s in owner("stats").get("stats") or [] if isinstance(s, dict)]
   if random.random() < 0.8:
      listed = owner("stages").pop("stages", None)
      if random.random() < 0.3 and listed:
         structure["stages"] = random.sample(listed, 1)
      rules = structure.setdefault("rules", {}) if "rules" not in battle else battle["rules"]
      for key in ("stat_stages", "accuracy_stages", "crit_odds"):
         if random.random() < 0.6:
            rules[key] = random.choice([[[1, 2], [2, 2]], [1, 2, 3], "broken"])
      if random.random() < 0.6:
         battle["stage_names"] = random.choice(   # Python overlooks them in the structure's file
            [{"accuracy": "Aim", "critical": 3}, {"evasion": "Dodge", "critical": "Luck"}, []])
      for stat in stats:
         if random.random() < 0.4:
            stat["stage"] = random.choice([True, False, 1])
   if random.random() < 0.8:
      types = [t["name"] if isinstance(t, dict) else t for t in owner("types").get("types") or []] or ["A", "B"]
      owner("chart")["chart"] = {
         a: {d: random.choice(MULTIPLIERS) for d in random.sample(types, random.randrange(min(4, len(types)) + 1))}
         for a in random.sample(types, random.randrange(len(types) + 1))}
   if random.random() < 0.8:
      battle.pop("ai_profiles", None)
   for party in battle.get("parties") or []:
      party.pop("ai", None)
      if random.random() < 0.7:
         party["ai"] = random.sample(FLAGS, random.randrange(4)) + (["mean"] if random.random() < 0.05 else [])


def compare(both: parity.Both) -> None:
   """!Migrates battles on both sides.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import ai, engine
   from capsule_studio.core import battle as core
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.structure import stages
   from capsule_studio.core.workspace import Workspace

   known = (DocumentError, engine.tool("battle_compiler").ManifestError)

   def taken(project: Any, name: str, change: Any) -> Any:
      """!What a migration says, or its refusal."""
      made: list[str] = []
      try:
         with project.battle.edit(name):
            made = change(project.battle)
         return made
      except known as error:
         return {"refused": str(error)}

   for path in battle_data.battle_files(both):
      for _ in range(3 * both.rounds):
         with tempfile.TemporaryDirectory() as folder:
            for side in ("python", "jasper"):
               shutil.copytree(path.parent, Path(folder) / side / "game")
            battle = json.loads(path.read_text(encoding="utf-8"))
            beside = path.parent / str(battle.get("structure", ""))
            if not beside.is_file():
               continue
            structure = json.loads(beside.read_text(encoding="utf-8"))
            make_old(both.random, battle, structure)
            for side in ("python", "jasper"):
               game = Path(folder) / side / "game"
               (game / path.name).write_text(json.dumps(battle), encoding="utf-8")
               (game / beside.name).write_text(json.dumps(structure), encoding="utf-8")
            try:
               project = core.BattleProject.open(Path(folder) / "python" / "game" / path.name, Workspace())
            except DocumentError:
               continue
            results = [taken(project, "forms", stages.migrate_all), taken(project, "flags", ai.migrate_flags)]
            final = {"results": results, "battle": flat(project.battle.data),
                     "structure": flat(core.structure_doc(project.battle).data)}
            theirs = both.probe.ask("battle.steps", {
               "engine": str(both.engine), "path": str(Path(folder) / "jasper" / "game" / path.name),
               "steps": [["battle.migrate_forms"], ["battle.migrate_flags"]]})
            theirs = {key: theirs.get("result", theirs)[key] for key in final if "result" in theirs} or theirs
            if final == theirs:
               both.counts["battle.steps results"] = both.counts.get("battle.steps results", 0) + 1
            else:
               both.failures.append(f"battle.steps\n  given:  {json.dumps({'path': str(path), 'steps': []})}\n"
                                    f"  python: {json.dumps(final)}\n  jasper:   {json.dumps(theirs)}")


if __name__ == "__main__":
   sys.exit(parity.main(compare))
