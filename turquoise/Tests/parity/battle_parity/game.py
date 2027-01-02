"""!A small game around a copied battle manifest: test battles in its bench folder, and scripts that name the battle
data's entries, so renames have something to follow into."""
from __future__ import annotations

import json
import random
from pathlib import Path
from typing import Any

SCENARIO_CHANCE, SCRIPTS_CHANCE = 0.4, 0.4
UNKNOWN_CHANCE = 0.05
U32_MAX = 0xFFFFFFFF
SEED_MAX = 99
SCRIPTS_FILE, SOURCE_FILE, ASSETS_FILE = "scripts.json", "game.cscript", "game_assets.json"
BESTIARY_FILE, WORLD_FILE = "bestiary.json", "game_world.json"
BESTIARY_CHANCE, FROM_WORLD_CHANCE = 0.7, 0.2
## Statements of the scripts, with the list each names an entry of ({0}).
STATEMENTS = (("field_effects", "field_effect start {0} 5 -> var(n);"),
              ("field_effects", "field_effect remaining {0} -> var(n);"),
              ("field_effects", "var(field_effect_{0}) = 0;"), ("step_effects", "var(step_effect_{0}) = 1;"),
              ("calls.lists", "contact pick {0} -> var(n);"), ("calls.lists", "contact add {0} 1 -> var(n);"),
              ("calls.methods", "contact answer {0} -> var(n);"), ("calls.methods", "contact call {0} 0 -> var(n);"),
              ("combine_methods", "combine open {0} -> var(n);"),
              ("combine_methods", "combine status {0} (0, 1) -> var(n);"),
              ("nurseries", "nursery count in {0} -> var(n);"), ("nurseries", "nursery deposit 1 in {0} -> var(n);"),
              ("field_actions", "field_action available {0} -> var(n);"))
## Statements that use a role of the creatures' record by name or by its number.
ROLE_STATEMENTS = ("role_get(0, {0}) -> var(n);", "role_get(var(n), {0}, 1) -> var(n);", "role_set(0, {0}, 0, 1);",
                   "role_get ((1), {0}) -> var(n);")
ROLE_NUMBERS = ("128", "129", "130", "0x82", "007")

HALF = 0.5
## How often older data keeps a stage of the new form.
WRONG_KEPT = 0.2

def _names(data: dict[str, Any], key: str) -> list[str]:
   """!The entries' names of a list.
   @param data  both manifests' keys
   @param key   the list, "section.list" inside a section
   @return the names
   """
   for part in key.split("."):
      data = data.get(part) if isinstance(data, dict) else None
   if isinstance(data, dict):
      return [k for k in data if isinstance(k, str)]
   return [e["name"] for e in data or [] if isinstance(e, dict) and isinstance(e.get("name"), str)]


def _role_names(data: dict[str, Any]) -> list[str]:
   """!The roles the creatures' record lists.
   @param data  both manifests' keys
   @return the names
   """
   record = data.get("record")
   roles = record.get("roles") if isinstance(record, dict) else record
   given = [r.get("role", r.get("name")) if isinstance(r, dict) else r for r in roles or []]
   return [r for r in given if isinstance(r, str)]


def scenario(rng: random.Random, data: dict[str, Any], stages: list[str], volatiles: list[str]) -> dict[str, Any]:
   """!A test battle, now and then with a name the data does not have.
   @param rng        the source of randomness
   @param data       both manifests' keys
   @param stages     the stages' names
   @param volatiles  the volatile conditions' names
   @return the scenario
   """
   def one(key: str) -> str:
      """!A name of a list."""
      found = _names(data, key)
      return "nobody" if not found or rng.random() < UNKNOWN_CHANCE else rng.choice(found)

   def some(make: Any, most: int = 3) -> list[Any]:
      """!Some of what a function makes."""
      return [make() for _ in range(rng.randint(0, most))]

   def sometimes(**values: Any) -> dict[str, Any]:
      """!Some of some values; each is made by a function."""
      return {k: make() for k, make in values.items() if rng.random() < 0.4}

   def pools() -> dict[str, Any]:
      """!Values of resources."""
      return {one("resources"): rng.choice((3, 200, [1, 2, 3], [300])) for _ in range(rng.randint(0, 2))}

   def member() -> dict[str, Any]:
      """!A creature."""
      return {"species": one("species"), "level": rng.randint(1, 60), **sometimes(
         moves=lambda: some(lambda: one("moves")), item=lambda: rng.choice((None, one("items"))),
         trait=lambda: one("traits"),
         status=lambda: rng.choice((None, one("statuses"))), resources=pools, passive_slot=lambda: rng.randint(0, 3),
         hp=lambda: rng.randint(0, 40), seed=lambda: rng.randint(0, U32_MAX))}

   def party(side: int) -> dict[str, Any]:
      """!A side's party."""
      known = _names(data, "parties")
      who = {"data": one("parties")} if known and rng.random() < 0.4 else {"members": [member()] + some(member, 2)}
      return {"side": side, **who,
              **sometimes(controller=lambda: rng.choice(("ai", "human")), ai=lambda: one("ai_profiles"),
                                               flags=lambda: some(lambda: rng.choice(("unowned", "no_escape")), 2),
                                               bag=lambda: {one("items"): 2}, rank=lambda: 3)}

   def name_of(found: list[str]) -> str:
      """!A name of some."""
      return rng.choice(found) if found else "nobody"

   def poke() -> dict[str, Any]:
      """!A change before the battle starts."""
      return {"party": rng.randint(0, 1), "member": 0, **sometimes(
         status=lambda: one("statuses"), item=lambda: one("items"), hp=lambda: 12,
         volatiles=lambda: some(lambda: name_of(volatiles), 2),
         counters=lambda: {name_of(volatiles): 2}, stages=lambda: {name_of(stages): rng.randint(-7, 7)},
         resources=pools,
         status_turns=lambda: 2, escalation=lambda: 1, status_aux=lambda: 3)}

   def choice() -> Any:
      """!What a side does."""
      return rng.choice(("first", "run", {"move": one("moves")}, {"move": 1, "target": 1}, {"switch": 1},
                         {"item": one("items")}))

   return {"schema": "capsule.bench/1", "seed": rng.randint(0, SEED_MAX), "parties": [party(0), party(1)], **sometimes(
      format=lambda: one("formats"), field=lambda: {"weather": one("weathers"),
                                                    "weather_turns": 3}, pokes=lambda: some(poke),
      choices=lambda: some(lambda: rng.choice((choice(),
                                               [choice(), choice()]))), answers=lambda: some(lambda: {"choice": 1}),
      stop=lambda: rng.choice(("end", {"turns": 3})), trace=lambda: {"rng": True, "vm": False}, rng=lambda: "default",
      expect=lambda: "x.expected.txt", owner_texts=lambda: True)}


def bestiary(rng: random.Random, data: dict[str, Any]) -> dict[str, Any]:
   """!A bestiary that names species and moves in every place it can, now and then with something else there.
   @param rng   the source of randomness
   @param data  both manifests' keys
   @return the manifest
   """
   def one(key: str) -> Any:
      """!A name of a list."""
      found = _names(data, key)
      return rng.choice(("nobody", None, 7)) if not found or rng.random() < UNKNOWN_CHANCE else rng.choice(found)

   kinds = ({"kind": "species"}, {"kind": "list", "of": "species"}, {"kind": "list", "of": "text"}, {"kind": "text"})
   parameters = [{"name": f"p{i}", **rng.choice(kinds)} for i in range(rng.randint(0, 4))]

   def value() -> Any:
      """!A species or several."""
      return one("species") if rng.random() < HALF else [one("species") for _ in range(rng.randint(0, 3))]

   for parameter in parameters:
      if rng.random() < HALF:
         parameter["default"] = value()
   keys = [f"k{i}" for i in range(rng.randint(0, 4))]
   tasks = [{"name": f"t{i}", "move": one("moves")} for i in range(rng.randint(0, 3))]
   return {"schema": "capsule.bestiary/1", "parameters": parameters,
           "entries": [{"key": k, "species": one("species")} for k in keys],
           "values": {k: {p["name"]: value() for p in parameters if rng.random() < HALF} for k in keys},
           "functions": [{"name": "study", "kind": rng.choice(("research", "research", "reveal")), "tasks": tasks}]}


def add(rng: random.Random, folder: Path, manifest: str, data: dict[str, Any], with_bestiary: bool) -> None:
   """!Writes test battles and scripts beside a battle manifest, each only now and then.
   @param rng       the source of randomness
   @param folder    the manifest's folder
   @param manifest  its file name
   @param data      both manifests' keys
   @param with_bestiary  whether the game may have a bestiary: the port doesn't compile scripts of such a game yet
   """
   if rng.random() < SCENARIO_CHANCE:
      (folder / "bench").mkdir(exist_ok=True)
      rows = data.get("stages") if isinstance(data.get("stages"), list) else []
      stages = [s.get("name") or s.get("stat") for s in rows if isinstance(s, dict)]
      volatiles = _names(data.get("conditions") or data, "volatiles")
      for name in ("one", "two")[:rng.randint(1, 2)]:
         made = scenario(rng, data, [s for s in stages if isinstance(s, str)], volatiles)
         (folder / "bench" / f"{name}.json").write_text(json.dumps(made, indent=3), encoding="utf-8")
      (folder / "bench" / "other.json").write_text('{"schema": "capsule.other/1"}', encoding="utf-8")
      (folder / "bench" / "x.expected.txt").write_text("a\nb\n", encoding="utf-8")
   if rng.random() < SCRIPTS_CHANCE:
      (folder / "reference").mkdir(exist_ok=True)
      project = {"schema": "capsule.project/1", "name": "game", "battle": manifest, "scripts": SCRIPTS_FILE,
                 "assets": ASSETS_FILE}
      if with_bestiary and rng.random() < BESTIARY_CHANCE:
         project["bestiary"] = BESTIARY_FILE
         (folder / BESTIARY_FILE).write_text(json.dumps(bestiary(rng, data)), encoding="utf-8")
         if rng.random() < FROM_WORLD_CHANCE:   # the world names the battle data
            del project["battle"]
            project["maps"] = WORLD_FILE
            (folder / WORLD_FILE).write_text(json.dumps({"schema": "capsule.world/1",
                                                "id": "game", "battle": manifest}),
                                             encoding="utf-8")
      (folder / "reference" / "project.json").write_text(json.dumps(project), encoding="utf-8")
      if not (folder / ASSETS_FILE).exists():
         assets = [{"key": f"sprite_{i}", "kind": rng.choice(("sprite", "sprite", "image", None)),
                    "width": rng.choice((8, 9, 32, 64, 80, "8")), "height": rng.choice((1, 16, 48, 64, 65))}
                   for i in range(8)]
         (folder / ASSETS_FILE).write_text(json.dumps({"schema": "capsule.assets/1", "assets": assets}),
                                           encoding="utf-8")
      if not (folder / SCRIPTS_FILE).exists():
         lines = []
         for key, text in rng.choices(STATEMENTS, k=12):
            found = _names(data, key)
            lines += ["   " + text.format(rng.choice(found))] if found else []
         roles = [*ROLE_NUMBERS, "level", *_role_names(data)]
         lines += ["   " + text.format(rng.choice(roles)) for text in rng.choices(ROLE_STATEMENTS, k=4)
                   if rng.random() < HALF]
         (folder / SOURCE_FILE).write_text("var n : u16;\nflag seen;\nscript act_run {\n" + "\n".join(lines) + "\n}\n",
                                           encoding="utf-8")
         (folder / SCRIPTS_FILE).write_text(json.dumps({"schema": "capsule.scripts/1", "sources": [SOURCE_FILE],
                                                        "battle": manifest},
                                                       indent=2), encoding="utf-8")


def make_older(rng: random.Random, battle: dict[str, Any], structure: dict[str, Any]) -> None:
   """!Gives a structure the form older engines read: fixed stages with tables in the rules, a chart of multipliers.
   @param rng        the source of randomness
   @param battle     the battle manifest; changed in place, as it keeps the names (the Python core never takes them
                     out of the structure)
   @param structure  the structure manifest; changed in place
   @return None
   """
   if rng.random() < HALF:
      rules = structure.setdefault("rules", {})
      kept = [s for s in structure.get("stages", []) if isinstance(s, dict) and rng.random() < WRONG_KEPT]
      structure["stages"] = kept
      battle["stage_names"] = {"accuracy": "accuracy", "critical": "critical hits"}
      rules["stat_stages"] = [[2, 3], [1, 1], [3, 2]]
      if rng.random() < HALF:
         rules["crit_odds"] = [[1, 16], [1, 8]]
      for stat in structure.get("stats", []):
         if isinstance(stat, dict) and rng.random() < HALF:
            stat["stage"] = rng.random() < HALF
   if rng.random() < HALF:
      types = _names(structure, "types")
      structure["type_chart"] = {a: {d: rng.choice((0, 0.25, 0.5, 1, 2, 4, 2.0, 3, "ko")) for d in types
                                     if rng.random() < HALF}
                                 for a in types if rng.random() < HALF}
