#!/usr/bin/env python3
"""!Compares Jade's rules of a world with the Python editor's core modules behaviors, field_rules, draw_order,
interactions, doors and override_sets (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import sys
from pathlib import Path
from typing import Any

import edits as runner
import parity
from worlds import Twins

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits per world and round.
EDITS = 60
## Edits of a map's override sets per round.
OVERRIDE_EDITS = 30
## Sprites sorted per world and round.
SPRITES = 12
## Directions, and a word that is none.
DIRECTIONS = ["down", "up", "left", "right", "north"]
## Worlds compared, in the engine.
WORLDS = ["apps/sandbox_map/data", "apps/sandbox_bestiary/data", "tests/data/field", "tests/data/field_options",
          "tests/data/doors_overrides", "tests/data/cell_interactions", "tests/data/maps"]


class Edits:
   """!Makes random edits of a world file."""

   def __init__(self, both: parity.Both, data: JsonDict) -> None:
      """!Starts with a world.
      @param both  both sides
      @param data  the world file; edited in place by the caller
      """
      ## Random numbers.
      self.random = both.random
      ## The world file.
      self.data = data

   def name(self, key: str) -> str:
      """!A name of a list of the world, or a new one."""
      known = [e if isinstance(e, str) else e.get("name", "") for e in self.data.get(key, [])]
      return self.random.choice([*known, *known, "foot", "normal", "fresh", " fresh2 ", ""])

   def some(self, key: str) -> list[str]:
      """!Some names of a list."""
      return list({self.name(key) for _ in range(self.random.randrange(3))} - {""})

   def rule(self) -> JsonDict:
      """!An interaction rule, or parts of one."""
      r = self.random
      full = {"behavior": self.name("behaviors"), "script": r.choice(["talk", "", "look"]),
              "facing": r.choice(DIRECTIONS + [None]), "vehicle": r.choice([None, self.name("vehicle_classes")]),
              "flag": r.choice([None, "seen", ""]), "same_level": r.choice([True, False, None, 1]),
              "after_actions": r.choice([True, False])}
      return {k: v for k, v in full.items() if r.random() < .7}

   def make(self) -> runner.Edit:
      """!A random edit."""
      r = self.random
      behavior, mode, level = self.name("behaviors"), self.name("vehicle_classes"), r.randrange(-1, 17)
      meets = r.choice(["all", "same", "some", [3, 4], ["level 3", "any"], [16], ["nowhere"]])
      value = {"walk": r.choice([1, 2, 3, None]), "run": r.choice([4, 8, None]), "can_run": r.choice([True, False, 2]),
               "first_animation": r.choice([0, 4, 5, None]), "passable": r.choice([None, self.some("behaviors"), "x"]),
               "dismount": r.choice([True, None]), "turn_frames": r.choice([6, 256]), "bumps": r.choice([True, False]),
               "keeps_moving": True, "wings": 2}
      key = r.choice(list(value))
      number = r.choice([0, 8, 16, 100, 256, 300, -200])
      door = ["*", self.name("behaviors"), r.choice(["door:A", "door:B", "sprite:A", "door:"])]
      return r.choice([
         ["add_behavior", behavior], ["add_behavior", r.choice(["a", "b", "c"])],
         ["set_kind", behavior, r.choice(["none", "slide", "ledge", "push", "counter", "jump"]),
          r.choice(DIRECTIONS + [None])],
         ["set_walls", behavior, [r.choice(DIRECTIONS) for _ in range(r.randrange(3))]],
         ["set_solid", behavior, r.random() < .5], ["set_passable", behavior,
                                                    r.choice([None, self.some("vehicle_classes")])],
         ["set_level", level, "meets", meets], ["set_level", level, "on_arrive", r.choice(["take", "keep", "x"])],
         ["set_level", level, r.choice(["priority", "name"]), r.choice([0, 3, 4])],
         ["rename_level", level, r.choice(["roof", "level 3", "", "all"])], ["reset_levels"],
         ["add_mode", mode], ["add_mode", r.choice(["bike", "surf"])], ["rename_mode", mode,
                                                                        r.choice(["bike", "raft", ""])],
         ["remove_mode", mode], ["move_mode", mode, r.choice([-1, 1])], ["set_mode", mode, key, value[key]],
         ["set_order", r.choice(["bias", "rows", "row_step", "add", "row_pixels", "wrap", "other"]), number],
         ["set_base", level, number], ["reset_order"], ["add_rule", self.rule(), r.choice([None, 0, 1, 50])],
         ["set_rule", r.randrange(4), self.rule()], ["set_rule", 0, {"nothing": 1}], ["remove_rule", r.randrange(4)],
         ["move_rule", r.randrange(4), r.choice([-2, 1])], ["add_binding", *door], ["set_binding", r.randrange(3),
                                                                                    *door],
         ["remove_binding", r.randrange(3)]])


def quiet(_result: Any) -> None:
   """!Drops a result Jade does not give."""


def world_calls(doc: Any) -> dict[str, Any]:
   """!What makes each edit of a world file in Python.
   @param doc  the world Document
   @return per edit its callable
   """
   from capsule_studio.core import behaviors, doors, draw_order, field_rules, interactions

   def add_rule(rule: JsonDict, at: int | None) -> int:
      return interactions.add_rule(doc, rule.pop("behavior", ""), rule.pop("script", ""), at, **rule)

   return {
      "add_behavior": lambda n: quiet(behaviors.add_behavior(doc, n)), "set_kind": lambda *a: behaviors.set_kind(doc,
                                                                                                                 *a),
      "set_walls": lambda *a: behaviors.set_walls(doc, *a), "set_solid": lambda *a: behaviors.set_solid(doc, *a),
      "set_passable": lambda *a: behaviors.set_passable(doc, *a), "set_level": lambda *a: field_rules.set_level(doc,
                                                                                                                *a),
      "rename_level": lambda *a: field_rules.rename_level(doc,
                                                          *a), "reset_levels": lambda: field_rules.reset_levels(doc),
      "add_mode": lambda n: quiet(field_rules.add_mode(doc, n)), "rename_mode": lambda *a: field_rules.rename_mode(doc,
                                                                                                                   *a),
      "remove_mode": lambda n: field_rules.remove_mode(doc, n), "move_mode": lambda *a: field_rules.move_mode(doc, *a),
      "set_mode": lambda *a: field_rules.set_mode(doc, *a), "set_order": lambda *a: draw_order.set_field(doc, *a),
      "set_base": lambda *a: draw_order.set_base(doc, *a), "reset_order": lambda: draw_order.reset(doc),
      "add_rule": add_rule, "set_rule": lambda i, f: interactions.set_rule(doc, i, **f),
      "remove_rule": lambda i: interactions.remove_rule(doc, i), "move_rule": lambda *a: interactions.move_rule(doc,
                                                                                                                *a),
      "add_binding": lambda *a: doors.add_binding(doc, *a),
      "set_binding": lambda i, t, m, d: doors.set_binding(doc, i, tileset=t, metatile=m, door=d),
      "remove_binding": lambda i: doors.remove_binding(doc, i)}


def rows(doc: Any) -> list[Any]:
   """!The tables of a world's rules.
   @param doc  the world Document
   @return them, and what is wrong with levels and modes
   """
   from capsule_studio.core import behaviors, draw_order, field_rules, interactions
   order = ("index", "name", "walk", "run", "can_run", "first_animation", "passable", "enters", "dismount",
            "turn_frames",
            "bumps", "keeps_moving")
   return [[
      [[b["index"], b["name"] or "", b["solid"], b["passable"], b["kind"], b["direction"], b["walls"]]
       for b in behaviors.rows(doc)],
      [[v["index"], v["name"], v["meets"], v["on_arrive"], v["priority"], v["met"]]
       for v in field_rules.level_rows(doc)],
      [[m[k] for k in order] for m in field_rules.mode_rows(doc)],
      draw_order.is_set(doc), draw_order.rule(doc), [interactions.describe(r) for r in interactions.rules(doc)]],
      field_rules.check(doc)]


def compare_world(both: parity.Both, path: Path) -> None:
   """!Edits a world file and compares its rules.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import draw_order
   from capsule_studio.core.document import Document
   data = json.loads(path.read_text(encoding="utf-8"))
   doc = Document(copy.deepcopy(data), schema="capsule.world/1")
   maker = Edits(both, doc.data)
   edits: list[runner.Edit] = []
   outcome: list[Any] = []
   for _ in range(EDITS):
      maker.data = doc.data
      edits.append(json.loads(json.dumps(maker.make())))
      outcome += runner.run(doc, edits[-1:], world_calls(doc))
   both.check("rules.edits", lambda: [*outcome, doc.data], note=str(path), data=data, edits=edits)
   both.check("rules.rows", lambda: rows(doc), note=str(path), data=doc.data)
   sprites = [[both.random.randrange(-40, 200), both.random.randrange(16)] for _ in range(SPRITES)]
   made = [draw_order.Sprite(str(i), y, e, draw_order.level_priority(doc, e)) for i, (y, e) in enumerate(sprites)]
   both.check("rules.order", lambda: [[s.name, s.key(), s.sub] for s in draw_order.order(draw_order.rule(doc), made)],
              note=str(path), data=doc.data, sprites=sprites)


def compare_doors(both: parity.Both, path: Path) -> None:
   """!Compares the cells with doors and the checks of the interactions.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import doors, interactions
   from capsule_studio.core.world import Project

   def found() -> list[Any]:
      project = Project.open(path)
      keys = doors.door_keys(project)
      return [{n: doors.bound_cells(project, n) for n in project.map_names()}, keys,
              [doors.find_anchor(project, k) for k in keys], interactions.problems(project)]
   both.check("rules.doors", found, note=str(path), path=str(path))


def picture(image: Any) -> Any:
   """!A picture as Jade's probes give it."""
   return None if image is None else [image[0], image[1], bytes(image[2]).hex()]


def compare_overrides(both: parity.Both, path: Path) -> None:
   """!Edits the override sets of a map in both editors and compares the files saved.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import events
   from capsule_studio.core import override_sets as sets
   r = both.random
   with Twins(both, path) as twins:
      project = twins.project
      # The Python editor doesn't compile maps with a kind (it leaves the world's kinds out); Jade does.
      name = r.choice([n for n in project.map_names() if "kind" not in project.map(n).data])
      doc = project.map(name)
      calls = {
         "add_set": lambda n, c, k, m: quiet(sets.add_set(project, name, n, c, k, m)),
         "remove_set": lambda n: sets.remove_set(project, name, n),
         "rename_set": lambda a, b: sets.rename_set(project, name, a, b),
         "set_persist": lambda *a: sets.set_persist(doc, *a),
         "paint": lambda n, at, k, m, e: quiet(sets.paint(doc, n, at, k, m, e)),
         "erase": lambda *a: sets.erase(doc, *a)}
      metatiles = list(doc.data["metatiles"]) if isinstance(doc.data.get("metatiles"), list) else []
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(OVERRIDE_EDITS):
         own = r.choice([*sets.set_names(doc), *sets.set_names(doc), "gate", "bridge"])
         cells = [[r.randrange(12), r.randrange(12)] for _ in range(r.randint(1, 4))]
         metatile, layer = r.choice([*metatiles, None]), r.randrange(len(doc.data["layers"]))
         edits.append(r.choice([
            ["add_set", r.choice(["gate", "bridge", "2x", *sets.world_names(project)]), cells[0], layer, metatile],
            ["remove_set", own], ["rename_set", own, r.choice(["gate", "door_a", "a b"])],
            ["set_persist", own, r.choice(["map", "flag", "var", "x"]), r.choice(["seen", None, "LEVER"]),
             r.choice([None, 0, 5, 40000])],
            ["paint", own, cells, layer, metatile, None], ["paint", own, cells, layer, None, [1, 2, 0x1003, 4]],
            ["erase", own, cells, layer]]))
         outcome += runner.run(doc, edits[-1:], calls)
      # Only the script compiler knows that a script no longer compiles; without names nothing persists.
      names = events.names(project)["error"] is None or events.scripts_path(project) is None
      outcome.append([f"{d.level == 'error'} {d.message}" for d in sets.diagnostics(project, name)
                      if names or d.level == "error"])
      outcome += [[picture(sets.render(project, name, n)), picture(sets.render(project, name, n, applied=False))]
                  for n in sets.set_names(doc)]
      twins.check("rules.overrides", outcome, map=name, edits=edits, names=names)


def compare(both: parity.Both) -> None:
   """!Compares the rules of the sample worlds, then edits of their override sets.
   @param both  both sides
   @return None
   """
   for folder in WORLDS:
      path = both.engine / folder / "world.json"
      compare_doors(both, path)
      for _ in range(both.rounds):
         compare_world(both, path)
         if folder != "tests/data/field":
            compare_overrides(both, path)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
