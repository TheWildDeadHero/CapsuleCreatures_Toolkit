#!/usr/bin/env python3
"""!Compares what Jade does with a world's worlds tree and its levels' rules with the Python editor's core module
world_regions: random edits of the tree, of rules, labels and maps' own rules, and renames of what rules name; after
each edit the tree, every level's rules and a map's resolved rules (see parity.py for how to run it)."""
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any

import edits as runner
import parity
from worlds import Twins

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits of a world per run.
EDITS = 30
## Worlds compared, in the engine; those without a worlds tree get one from their map groups.
WORLDS = ["apps/sandbox_map/data", "apps/sandbox_bestiary/data", "tests/data/maps", "tests/data/field"]
## Names given to levels.
NAMES = ["north", "south", "deep_2", "2nd", "two words", "", "Island"]
## Labels given to levels.
LABELS = ["The North", "The North", "  ", None, "Deep", " Hills "]
## Map tags, map kinds and locations rules may name; some worlds get them.
TAGS, KINDS = ["dark", "wet", "quiet"], ["town", "cave"]
## Values of a level's rules; some fit the worlds, some the engine refuses.
RULES: dict[str, list[Any]] = {
   "can_run": [True, False, "yes"],
   "darkness": [0, 1, 3, 99],
   "tags": [["dark"], ["wet", "quiet"], ["dark", "wet"], ["odd"], {"replace": ["quiet"]}, {"replace": []}],
   "escape_point": [True, False],
   "flight_menu": ["all", "world", "region", "subregion", "galaxy"],
   "encounters": ["wild.json", "/wild.json"],
   "rule_modules": [["night"], ["night", "rain"], ["night", "night"], {"replace": ["rain"]}],
   "location": ["park", "cave", "nowhere"],
   "kind": ["town", "cave", "sea"],
   "transition": ["fade", "white", "spin"],
   "fade_rules": [[{"to": "cave", "out": "white"}], [{"from": "town", "in": "white"}, {"to": "town"}],
                  [{"to": "sea"}], [], "x"],
   "music": ["town"],
}
## The rules that may name something, as the comparison asks for a name's users.
NAME_RULES = ("tags", "kind", "fade_rules", "location")


def prepare(both: parity.Both, twins: Twins) -> None:
   """!Gives both copies of a world lists its rules can name, and map groups.
   @param both   both sides
   @param twins  the copies
   """
   r = both.random
   data = json.loads(twins.paths[0].read_text(encoding="utf-8"))
   names = list(data["maps"])
   data["map_tags"] = [*data.get("map_tags", []), *(t for t in TAGS if t not in data.get("map_tags", []))]
   data.setdefault("map_kinds", KINDS)
   if r.random() < .5:
      data.pop("worlds", None)
   if "worlds" not in data:
      r.shuffle(names)
      cut = sorted(r.randrange(len(names) + 1) for _ in range(4))
      data["map_groups"] = [
         {"name": "Out side", "maps": names[:cut[0]], "groups": [
            {"name": r.choice(["Park", "Out side", "9 lives"]), "maps": names[cut[0]:cut[1]],
             "groups": [{"name": "Inner", "maps": names[cut[1]:cut[2]]}]}]},
         {"name": r.choice(["Out_side", "\u00e9t\u00e9", "_x"]), "maps": names[cut[2]:cut[3]]},
         {"name": "empty", "maps": []}]
   for path in twins.paths:
      path.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")


def an_edit(both: parity.Both, data: JsonDict, number: int) -> runner.Edit:
   """!A random edit.
   @param both    both sides
   @param data    the world
   @param number  the edit's number
   """
   from capsule_studio.core import world_regions as model
   r = both.random
   if not model.has_tree(data) and r.random() < .8:
      return ["from_groups"]

   def name(kind: str) -> str:
      """!A level's name, or another."""
      return r.choice([*[lv["name"] for lv, _ in model.levels(data, kind)] * 3, *NAMES])
   kind = r.choice(model.KINDS)
   above = {"world": "world", "region": "world", "subregion": "region"}[kind]
   rule = r.choice([*RULES])
   level = [kind, name(kind)]
   some_map = r.choice([*data["maps"], "ghost"])
   own = r.choice([*["flight_menu", "transition", "fade_rules"] * 3, "darkness"])
   key = r.choice(["map_tags", "map_kinds"])
   word = r.choice([*data.get(key, []), "odd"])
   place = r.choice([*data.get("locations", {}), "nowhere"])
   return r.choice([
      ["add", kind, r.choice(NAMES), None if kind == "world" else name(above)], ["rename", *level, r.choice(NAMES)],
      ["remove", *level], ["remove", *level], ["move", some_map, name("subregion"), r.choice([None, 0, 1, 9, -1])],
      ["move", some_map, name("subregion"), None], ["set_label", *level, r.choice(LABELS)],
      *[["set_rule", *level, rule, r.choice([*RULES[rule], None])] for _ in range(6)], ["duplicates", r.random() < .5],
      *[["set_map_rule", own, r.choice([*RULES[own], None])] for _ in range(3)], ["from_groups"],
      ["new_map", f"new_{number}", r.choice([None, None, name("subregion")])],
      ["rename_name", key, word, r.choice([f"word_{number}", "dark"])], ["remove_name", key, word],
      ["rename_location", place, f"place_{number}"], ["remove_location", place]])


def nodes(found: list[Any]) -> list[Any]:
   """!A map tree as JSON has it.
   @param found  world_regions.map_tree() nodes
   @return [kind, name, children] or ["map", name] each
   """
   return [["map", n[1]] if n[0] == "map" else [n[0], n[1], nodes(n[2])] for n in found]


def shown(project: Any, map_name: str, names: list[str]) -> list[Any]:
   """!What the panel shows of the tree.
   @param project   the Python editor's world
   @param map_name  the map whose rules are resolved
   @param names     names whose users are asked for
   """
   from capsule_studio.core import world_regions as model
   data = project.world.data

   def map_rows() -> Any:
      """!The map's rules, or why there are none."""
      try:
         return [[group, key, source, "-" if value is None else model.shown_value(key, value)]
                 for group, key, value, source in model.map_rows(project, map_name)]
      except ValueError as e:
         return str(e)

   def level_rows(kind: str, name: str) -> list[Any]:
      """!A level's rules; the Python editor can't show the fade rules of a level."""
      return [[group, key, value, source,
               None if key == "fade_rules" else "-" if value is None else model.shown_value(key, value)]
              for group, key, value, source in model.level_rows(data, kind, name)]
   return [nodes(model.map_tree(data, project.map_names())) if model.has_tree(data) else None,
           [model.chain(data, n) for n in project.map_names()],
           [[kind, model.label_of(lv), level_rows(kind, lv["name"])] for kind in model.KINDS
            for lv, _ in model.levels(data, kind)],
           map_rows(), model.duplicates_allowed(data), [model.rule_users(data, NAME_RULES, n) for n in names]]


def compare_world(both: parity.Both, path: Path) -> None:
   """!Edits a world's tree in both editors and compares each step and the files saved.
   @param both  both sides
   @param path  the world file
   """
   from capsule_studio.core import locations, map_field, world_regions as model
   from capsule_studio.core.world import Project
   with Twins(both, path) as twins:
      prepare(both, twins)
      project = twins.project = Project.open(twins.paths[0])
      world, name = project.world, both.random.choice(project.map_names())
      own = project.map(name)

      def new_map(map_name: str, subregion: str | None) -> None:
         """!Adds a map."""
         project.add_map(map_name, subregion=subregion)

      def rename_name(*given: str) -> None:
         """!Renames a tag or a map kind."""
         map_field.rename_name(project, *given)

      def remove_location(key: str) -> None:
         """!Removes a location."""
         locations.remove_location(project, key)
      calls = {
         "add": lambda kind, n, above: quiet(model.add_level(world, kind, n, above)),
         "rename": lambda *a: model.rename_level(world, *a), "remove": lambda *a: model.remove_level(world, *a),
         "move": lambda *a: model.move_map(world, *a), "set_rule": lambda *a: model.set_rule(world, *a),
         "set_label": lambda *a: model.set_label(world, *a),
         "duplicates": lambda on: model.set_duplicates_allowed(world, on),
         "set_map_rule": lambda *a: model.set_map_rule(own, *a),
         "from_groups": lambda: quiet(model.from_map_groups(world)), "new_map": new_map, "rename_name": rename_name,
         "remove_name": lambda *a: map_field.remove_name(project, *a),
         "rename_location": lambda *a: locations.rename_location(project, *a), "remove_location": remove_location}
      names = [*TAGS, *KINDS, *list(world.data.get("locations", {}))[:2]]
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for number in range(EDITS):
         edits.append(an_edit(both, world.data, number))
         outcome += runner.run(own if edits[-1][0] == "set_map_rule" else world, edits[-1:], calls)
         outcome.append(json.loads(json.dumps(shown(project, name, names))))
      outcome.append(project.validate())
      twins.check("regions.edit", outcome, map=name, names=names, edits=edits)


def quiet(_result: Any) -> None:
   """!Drops a result Jade does not give."""


def compare(both: parity.Both) -> None:
   """!Compares the sample worlds.
   @param both  both sides
   """
   for _ in range(both.rounds):
      for folder in WORLDS:
         compare_world(both, both.engine / folder / "world.json")


if __name__ == "__main__":
   sys.exit(parity.main(compare))
