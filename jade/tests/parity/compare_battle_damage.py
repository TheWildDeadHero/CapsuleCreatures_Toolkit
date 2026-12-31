#!/usr/bin/env python3
"""!Compares what the damage calculator works out, step by step (see parity.py for how to run it)."""
from __future__ import annotations

import sys
from typing import Any

import battle_data
import parity

## Hits per battle and round.
HITS = 60


def battler(both: parity.Both, compiled: dict[str, Any], whole: bool) -> dict[str, Any]:
   """!A random battler.
   @param both      both sides
   @param compiled  the battle
   @param whole     whether it has a passive, a status, an item and its own HP
   @return the battler
   """
   random, names = both.random, compiled["names"]

   def one(kind: str, chance: float = 0.5) -> str | None:
      """!A name of a list, or none."""
      return random.choice(names[kind]) if names.get(kind) and random.random() < chance else None

   def some(kind: str) -> list[str]:
      """!Some names of a list."""
      return random.sample(names.get(kind, []), random.randrange(min(3, len(names.get(kind, []))) + 1))

   made = {"species": random.choice(compiled["species"])["name"],
           "level": random.randint(1, compiled["rules"]["level_max"] + (random.random() < 0.02)),
           "trait": one("traits"), "stage": random.randrange(-7, 8), "volatiles": some("volatiles"),
           "side": some("side_conditions"), "active": random.choice([1, 1, 2, 3])}
   return {**made, "passive": one("passives"), "status": one("statuses"), "item": one("items"),
           "hp_pct": random.choice([1, 25, 50, 100])} if whole else made


def compare(both: parity.Both) -> None:
   """!Asks both sides for the same hits.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core import engine, pipelines
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.structure import record
   from capsule_studio.core.workspace import Workspace

   random, known = both.random, (DocumentError, engine.tool("battle_compiler").ManifestError)
   for path in battle_data.battle_files(both):
      project = core.BattleProject.open(path, Workspace())
      compiled = project.compile()[0]
      if compiled is None or not compiled["species"] or not compiled["moves"]:
         continue
      held = record.stat_inputs(project.battle)
      highest = {"genes": held.get("gene", 0), "training": held.get("training", 0)}
      harmful = [name for name, move in zip(compiled["names"]["moves"], compiled["moves"])
                 if compiled["categories"][move["category"]]["offense"] != 0xFF] or compiled["names"]["moves"]
      for _ in range(HITS * both.rounds):
         user, target = battler(both, compiled, True), battler(both, compiled, False)
         stats = {name: random.randint(0, most + (random.random() < 0.02)) for name, most in highest.items()}
         hit = {"move": random.choice(
            harmful if random.random() < 0.98 else compiled["names"]["moves"]), "roll": random.randrange(256),
                "crit": random.random() < 0.3, "spread": random.random() < 0.3,
                "weather": random.choice([None, *compiled["names"]["weathers"]])}

         def trace() -> dict[str, Any]:
            """!The hit as the editor works it out."""
            made = pipelines.damage_trace(
               project, user["species"], target["species"], level=user["level"], defender_level=target["level"],
               attacker_trait=user["trait"], defender_trait=target["trait"], passive=user["passive"],
               status=user["status"], item=user["item"], hp_pct=user["hp_pct"], offense_stage=user["stage"],
               defense_stage=target["stage"], attacker_volatiles=user["volatiles"],
               defender_volatiles=target["volatiles"], attacker_side=user["side"], defender_side=target["side"],
               attacker_active=user["active"], defender_active=target["active"], **stats, **hit)
            return {"damage": made.damage, "decisive": made.decisive, "hit_type": made.hit_type,
                    "own_type": made.own_type, "inputs": made.inputs,
                    "steps": [[index, var, before, value, text] for index, _k, var, before, value, text in made.trace]}

         battle_data.check(both, "battle.damage", trace, known, path=str(path), attacker={**user, **stats},
                           defender={**target, **stats}, **hit)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
