"""!Renames and removals of what the structure's expressions read: games with an expression in every place that takes
one, and commands that change a name those expressions have."""
from __future__ import annotations

import json
import random
from collections.abc import Callable, Iterator
from pathlib import Path
from typing import TYPE_CHECKING, Any

from battle_combine_commands import records
from battle_system_commands import names_of

if TYPE_CHECKING:
   from compare_battle_commands import Battle

## Expressions tried in a place before it is left as it was.
TRIES = 4
## How often a place gets an expression.
FILLED = 0.6
## The roles with a value for each stat.
PER_STAT = ("stat_genes", "stat_training")


def word(name: str) -> str:
   """!A name as expressions have it.
   @param name  the name
   @return the word
   """
   return name.lower().replace(" ", "_")


def own_roles(structure: dict[str, Any]) -> list[dict[str, Any]]:
   """!The record's roles of the game's own.
   @param structure  the structure
   @return them
   """
   layout = structure.get("monster_layout")
   return [
      r for r in records(layout.get("roles") if isinstance(layout, dict) else layout)
      if isinstance(r.get("custom"), str)
   ]


def member_words(battle: dict[str, Any], structure: dict[str, Any], rng: random.Random) -> list[str]:
   """!What a condition over one creature can read.
   @param battle     the content
   @param structure  the structure
   @param rng        random numbers
   @return conditions
   """
   def some(data: dict[str, Any], key: str) -> str:
      """!A name of a list.
      @param data  the manifest
      @param key   the list
      @return the name
      """
      return rng.choice(names_of(data.get(key)) or ["x"])
   stat, item = some(structure, "stats"), word(some(battle, "items"))
   found = [
      f"stat.{stat} > 3", f"{rng.choice(PER_STAT)}.{stat} > 3", f"item == item.{item}", f"held_item == {item}",
      f"passive.{word(some(battle, 'passives'))}", f"knows.{word(some(battle, 'moves'))}",
      f"species.{some(structure, 'species_fields')} > 1", "flag.gate_open", "var.tally > 2"
   ]
   roles = own_roles(structure)
   if roles:
      role = rng.choice(roles)
      name = role["custom"]
      found += [f"{name} > 1", f"{name}.0 > 1", f"{name}_lo == 2"] * 2
   return found


def places(structure: dict[str, Any]) -> Iterator[tuple[dict[str, Any], str, list[str]]]:
   """!The places that take an expression.
   @param structure  the structure
   @return for each what holds it, its key and the words that stand before a creature's in it (none: it is about one
           creature)
   """
   yield structure.setdefault("lead", {"when": "level > 1"}), "when", []
   yield structure["lead"], "hook_when", []
   for action in records(structure.get("field_actions")):
      yield action, "requires", []
   for method in records(structure.get("combine_methods")):
      slots = records((method.get("inputs") or {}).get("slots"))
      roles = [s["role"] for s in slots if "item" not in s]
      for slot in slots:
         if "item" not in slot:
            yield slot, "requires", []
      if roles:
         yield method, "level", roles
         yield method.setdefault("fee", {"value": "0"}), "value", roles
         yield method.setdefault("odds", {"value": "100"}), "value", roles
         for rule in records(method.get("results")):
            yield rule, "when", roles
            yield rule.setdefault("chance", {"value": "100"}), "value", roles
         for own in records(method.get("lists")):
            yield own, "amount", roles
   for nursery in [*records(structure.get("nurseries")), *records([structure.get("nursery")])]:
      for key in ("gain", "fee"):
         nursery[key] = {"value": "1"}
         yield nursery[key], "value", ["held"]
   calls = structure.get("calls") or {}
   for contacts in records(calls.get("lists")):
      yield contacts, "accepts", ["callee"]
   for method in records(calls.get("methods")):
      for holder, key in ((method, "requires"), (method["odds"], "value"), (method["fee"], "value")):
         yield holder, key, ["callee", "caller"]
      for row in records(method["changes"]["answered"]):
         yield row, "value", ["callee"]


def fill(folder: Path, file: str, rng: random.Random) -> None:
   """!Writes expressions the engine accepts in many places of a game's structure.
   @param folder  the game
   @param file    its battle manifest in there
   @param rng     random numbers
   @return nothing
   """
   import battle_compiler   # pylint: disable=import-outside-toplevel
   path = folder / file
   battle = json.loads(path.read_text(encoding="utf-8"))
   if not isinstance(battle.get("structure"), str):
      return
   own = path.parent / battle["structure"]
   structure = json.loads(own.read_text(encoding="utf-8"))
   script = next((s["script"] for s in records(structure.get("field_actions")) if "script" in s), None)
   roles = [r["custom"] for r in own_roles(structure)]
   if roles and "calls" not in structure:
      structure["calls"] = {
         "lists": [{
            "name": "book",
            "capacity": 3,
            "accepts": "level > 1"
         }],
         "methods": [{
            "name": "phone",
            "list": "book",
            "requires": "1",
            "odds": {
               "value": "100"
            },
            "fee": {
               "value": "0"
            },
            "changes": {
               "answered": [{
                  "role": rng.choice(roles),
                  "value": "1"
               }]
            }
         }]
      }
      if script:
         structure["calls"]["events"] = {"incoming": script}

   def is_fine() -> bool:
      """!Whether the engine takes the structure.
      @return true when it does
      """
      own.write_text(json.dumps(structure, indent=2), encoding="utf-8")
      try:
         battle_compiler.compile_battle(path)
      except Exception:   # pylint: disable=broad-exception-caught
         return False
      return True
   base = json.dumps(structure)
   if not is_fine() and "calls" in structure:
      structure = json.loads(base)
      del structure["calls"]
   for holder, key, heads in list(places(structure)):
      if rng.random() > FILLED:
         continue
      had, before = key in holder, holder.get(key)
      for _ in range(TRIES):
         condition = " && ".join(rng.sample(member_words(battle, structure, rng), 2)) if not heads else " + ".join(
            f"{rng.choice(heads)}.{w}" for w in rng.sample(member_words(battle, structure, rng), 2))
         holder[key] = condition if not heads else condition.replace(" > 1", "").replace(" > 2", "").replace(" > 3", "")
         if is_fine():
            break
         if had:
            holder[key] = before
         else:
            del holder[key]
   own.write_text(json.dumps(structure, indent=2), encoding="utf-8")


def followers(battle: Battle) -> list[str]:
   """!Renames and removals of what expressions read.
   @param battle  the battle
   @return a command line
   """
   pick, rng = battle.rng.choice, battle.rng
   text = json.dumps(battle.structure)
   roles = [r["custom"] for r in own_roles(battle.structure)] or ["x"]

   def used(names: list[str]) -> str:
      """!A name, mostly one an expression has.
      @param names  the names
      @return one
      """
      read = [n for n in names if f".{word(n)}" in text or f"{word(n)}_lo" in text]
      return pick(read if read and rng.random() < 0.9 else names or ["x"])
   new = pick(["renamed", "fresh", "other_one", "Third Name"])
   kind = pick(["moves", "passives", "items"])
   entry = used(battle.names(kind))
   field, stat, role = used(names_of(battle.structure.get("species_fields"))), used(
      names_of(battle.structure.get("stats"))), used(roles)
   return pick([
      *[["rename", kind, entry, new]] * 4, ["remove", kind, entry], ["species-field", "rename", field, new],
      ["species-field", "rename", field, new], ["species-field", "remove", field], ["stat", "rename", stat, new],
      ["stat", "rename", stat, new], ["stat", "remove", stat], ["role", "rename", role, new],
      ["role", "rename", role, new], ["role", "remove", role],
      ["combine", "show", pick(names_of(battle.structure.get("combine_methods")) or ["x"])]
   ])


## The groups of commands.
GROUPS: dict[str, Callable[[Battle], list[str]]] = {"followers": followers}
