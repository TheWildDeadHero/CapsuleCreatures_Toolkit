#!/usr/bin/env python3
"""!Compares what combinations, calls, nurseries and field actions come to (see parity.py for how to run it)."""
from __future__ import annotations

import sys
from random import Random
from typing import Any

import battle_data
import parity
from compare_battle_previews import record_values

## Tries per method and round.
TRIES = 12
## The game's flags and variables that a try sets.
GAME_CHANCE = 0.5


def member(both: parity.Both, compiled: dict[str, Any]) -> dict[str, Any]:
   """!A random creature.
   @param both      both sides
   @param compiled  the battle
   @return its record
   """
   random = both.random
   made = record_values(both, compiled) if random.random() < 0.6 else {}
   moves = compiled["names"]["moves"]
   made.pop("moves", None)
   if random.random() < 0.6 and moves:
      made["moves"] = random.sample(moves, min(len(moves), random.randrange(5)))
   for entry in compiled["layout"]["custom"]:
      if entry["count"] > 1:
         made.pop(entry["name"], None)
      if entry["count"] > 1 and random.random() < 0.7:
         made[entry["name"]] = [random.randrange(4) for _ in range(entry["count"])]
   made.pop("species_key", None)
   return {**made, "species": random.choice(compiled["species"])["name"], "level": random.randrange(1, 101)}


def item(random: Random, compiled: dict[str, Any], take: dict[str, Any]) -> dict[str, Any]:
   """!An item for an input.
   @param random    the draws
   @param compiled  the battle
   @param take      the input
   @return the given item
   """
   items = compiled["names"]["items"] or ["Nothing"]
   wanted = [items[k - 1] for k in take["items"]] or items
   return {"item": random.choice(wanted if random.random() < 0.8 else items), "held": random.choice([1, 5, 40, 999])}


def inputs(both: parity.Both, compiled: dict[str, Any], method: dict[str, Any]) -> list[dict[str, Any]]:
   """!Inputs for a method, mostly fitting ones.
   @param both      both sides
   @param compiled  the battle
   @param method    the method
   @return the inputs
   """
   random = both.random
   count = random.randint(method["min"], method["max"] + (random.random() < 0.05))
   takes = (method["takes"] + [method["takes"][-1]] * count)[:count]
   return [item(random, compiled, take) if (take["kind"] == "item") != (random.random() < 0.03)
           else member(both, compiled) for take in takes]


def compare(both: parity.Both) -> None:
   """!Asks both sides for the same outcomes.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core import engine
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.structure import calls, combination
   from capsule_studio.core.workspace import Workspace

   random, tool = both.random, engine.tool("battle_compiler")
   known = (DocumentError, tool.ManifestError)
   for path in battle_data.battle_files(both):
      project = core.BattleProject.open(path, Workspace())
      compiled = project.compile()[0]
      if compiled is None or not compiled["species"]:
         continue
      where = str(path)
      words = [f"{kind}.{name}" for kind, name in compiled["field"]["actions"]["refs"]]
      contexts = [one["name"] for one in compiled["transform"]["transformation"]["contexts"]]

      def game() -> dict[str, int]:
         """!Some of the game's flags and variables."""
         return {word: random.randrange(3) for word in words if random.random() < GAME_CHANCE}

      for method in compiled["combine"]["methods"]:
         for _ in range(TRIES * both.rounds):
            records = inputs(both, compiled, method)
            state = ", ".join(f"{k}={v}" for k, v in {
               **game(), **{name: random.randrange(4) for name in contexts if random.random() < GAME_CHANCE}}.items())

            def outcome() -> dict[str, Any]:
               """!What the method makes of the inputs."""
               made = combination.preview(project, method["name"], records, *combination.parse_state(state))
               return {"text": combination.preview_text(made, records), "status": made["status"],
                       "by_chance": made["chance"], "chances": made["chances"],
                       "options": [[o[key] for key in ("rule", "species", "group", "level", "fee", "weight", "chance")]
                                   for o in made["options"]]}

            battle_data.check(both, "battle.combine", outcome, known, path=where, name=method["name"],
                              records=records, state=state)
      for method in (compiled.get("calls") or {}).get("methods", []):
         for _ in range(TRIES * both.rounds):
            callee, caller = member(both, compiled), random.choice([None, member(both, compiled)])
            parts = {part: random.randrange(5) for part in ("calls", "contacts", "alike", "coming")}
            battle_data.check(both, "battle.call", lambda: calls.preview_text(
               tool.call_preview(compiled, method["name"], callee, caller, parts)), known, path=where,
                              name=method["name"], callee=callee, caller=caller, parts=parts)
      for _ in range(3 * both.rounds):
         members, now = [member(both, compiled) for _ in range(random.randrange(1, 7))], game()
         level, gained = random.randrange(1, 101), random.randrange(30)
         species = random.choice([None, random.choice(compiled["species"])["name"]])
         held = None if species is None else {"species": species, "level": level}
         nurseries = compiled["combine"].get("nurseries") or []

         def party() -> dict[str, Any]:
            """!Who uses each field action, and what the nurseries take and give."""
            return {"actions": {one["name"]: tool.action_member(compiled, members, one["name"], now)
                                for one in compiled["field"]["actions"]["actions"]},
                    "fees": [tool.nursery_fee_of(compiled, gained, level, 1, one["name"], held) for one in nurseries],
                    "gains": [tool.nursery_gain_of(compiled, level, 0, one["name"], held, 1) for one in nurseries]}

         battle_data.check(both, "battle.party", party, known, path=where, records=members, game=now, level=level,
                           gained=gained, species=species)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
