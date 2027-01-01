#!/usr/bin/env python3
"""!Compares Jade's events, objects, encounters and locations with the Python editor's core modules of these names
(see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import re
import sys
from pathlib import Path
from typing import Any

import edits as runner
import parity
from worlds import Twins

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits of a map per round.
EDITS = 50
## Parts of messages that are failures of Python's compilers themselves.
FAILURES = ("unhashable type", "unsupported operand", "object has no attribute", "object is not", "indices must be",
            "not supported between", "does not compile: 'name'", "object of type")
## A missing file as Python names it: with the error's number and the path once more.
MISSING_FILE = r"\[Errno \d+\] ([^:]*): '.*'$"
## Damaged script and sequence files per round.
RUNS = 25
## Directions, and a word that is none.
DIRECTIONS = ["down", "up", "left", "right", "north"]
## Worlds compared, in the engine.
WORLDS = ["apps/sandbox_map/data", "tests/data/field", "tests/data/field_options", "tests/data/doors_overrides",
          "tests/data/cell_interactions", "tests/data/world_tree"]


class Values:
   """!Random values of a world's events and objects."""

   def __init__(self, both: parity.Both, twins: Twins) -> None:
      """!Starts with a world.
      @param both   both sides
      @param twins  the world's copies
      """
      from capsule_studio.core import events
      ## Random numbers.
      self.random = both.random
      ## The names of the scripts.
      self.names = events.names(twins.project)
      ## The world's maps.
      self.maps = twins.project.map_names()

   def cell(self) -> list[int]:
      """!A cell."""
      return [self.random.randrange(-1, 12), self.random.randrange(-1, 12)]

   def some(self, choices: dict[str, list[Any]], chance: float = .5) -> JsonDict:
      """!Some fields with a value each.
      @param choices  the values of each field
      @param chance   how likely each field is
      """
      return {k: self.random.choice(v) for k, v in choices.items() if self.random.random() < chance}

   def event(self, kind: str) -> JsonDict:
      """!Fields of an event."""
      elevation = [0, 3, 15, 16, None]
      scripts, flags = [*self.names["scripts"][:3], "nobody", None], [*self.names["flags"][:3], "nothing", None]
      return self.some({
         "warps": {"elevation": elevation, "to": [*self.maps, "dynamic", "nowhere"], "warp": [0, 1, 2],
                   "trigger": ["step", "press", "arrow", "door", "none", "jump", None], "direction": [*DIRECTIONS,
                                                                                                      None],
                   "transition": ["fade", "box", "spin", None], "door": ["door:A", "gate", None]},
         "triggers": {"elevation": elevation, "script": scripts, "var": [*self.names["vars"], "nothing", None],
                      "value": [0, 1, 300, None], "run": ["step", "immediate", "later", None]},
         "signs": {"elevation": elevation, "script": scripts, "facing": [*DIRECTIONS, "any", None], "flag": flags,
                   "size": [1]},
      }[kind], .4)

   def route(self) -> Any:
      """!A route."""
      steps = ["left 2", "wait 30", "random", "set SEEN", "face up", "fly", "speed 9", " right   1 ", "# nothing"]
      return self.random.choice([
         {"steps": self.random.choices(steps, k=self.random.randrange(4)), "repeat": self.random.choice([True, False]),
          "skip": self.random.random() < .5}, None, {"steps": ["wait 9"]}, {"steps": [], "loop": 1}, "left"])

   def page(self) -> JsonDict:
      """!Fields an object and a page have."""
      from capsule_studio.core import objects
      r = self.random
      return self.some({
         "sprite": ["sprite:NPC", "sprite:no such", "hero"], "facing": [*DIRECTIONS, None],
         "movement": [*objects.movements(), "schedule", None], "range": [[2, 3], [0, 0], [16, 1], None],
         "route": [self.route()], "speed": [1, 2, 4, 5, None], "frequency": [1, 3, 5, 6, None],
         "options": [{"through": True}, {"walk_anim": True, "on_top": False}, {"fly": True}, {"through": 1}, {}, None],
         "script": [*self.names["scripts"][:2], "nobody", "", None],
         "trigger": ["action", "autorun", "player_touch", "touch", None],
         "movement_args": [{"choices": ["up", "down"]}, {"choices": ["up"]}, {"delays": "short"}, {"clockwise": True},
                           {"legs": ["up", "left", "down", "right"]}, {"facing": "left", "keep_to": "surf"},
                           {"pace": "jog"}, {"wings": 2}, {}, None]}, r.choice([.1, .3]))

   def object(self) -> JsonDict:
      """!Fields of an object."""
      return {**self.page(), **self.some({
         "elevation": [0, 3, 16, None], "flag": [*self.names["flags"][:3], "", None], "self_switches": [True, False, 1],
         "sight": [0, 3, 9, None], "until": [*self.names["flags"][:3], None], "kind": ["bush", "", None], "size": [1]},
         .15)}

   def when(self) -> JsonDict:
      """!Conditions of a page."""
      return self.some({"flag": [*self.names["flags"][:3], "", None], "var": [*self.names["vars"], "V", None],
                        "value": [0, 5, 2**31, None], "equal": [True, False, 1, None],
                        "self": ["A", ["B", "A"], ["A"], "E", [], "", None], "moon": [1]}, .35)


def notices(found: list[Any]) -> list[Any]:
   """!Diagnostics as Jade's probes give them: a file that can't be read is told without the error's number and the path
   a second time."""
   return [[d.level, re.sub(MISSING_FILE, r"\1", d.message), None if d.at is None else list(d.at)]
           for d in found]


def compare_names(both: parity.Both, path: Path) -> None:
   """!Damages a world's script and sequence files and compares the names and problems of both editors.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import events, locations
   from capsule_studio.core.world import Project
   r = both.random
   with Twins(both, path) as twins:
      first, second = (p.parent for p in twins.paths)
      sources = sorted(p.relative_to(first) for p in first.rglob("*")
                       if p.suffix == ".cscript" or (p.suffix == ".json" and {"scripts", "sequences"} & set(p.parts)))
      for _ in range(RUNS):
         kept = {}
         for name in r.sample(sources, min(len(sources), r.choice([0, 1, 1, 2]))):
            kept[name] = (first / name).read_text(encoding="utf-8")
            damaged = damage(both, name, kept[name])
            for side in (first, second):
               if damaged is None:
                  (side / name).unlink()
               else:
                  (side / name).write_text(damaged, encoding="utf-8")

         project = Project.open(twins.paths[0])
         try:
            found = events.names(project)
            answer = [found[k] for k in ("scripts", "flags", "vars", "error", "waiting")]
            answer += [events.check(project), re.sub(MISSING_FILE, r"\1", locations.check(project) or "") or None]
         except (AttributeError, KeyError, TypeError):   # Python's compiler fails on it; Jade says what is wrong
            answer = None
         text = json.dumps(answer).replace(str(first), str(second))
         if answer is not None and not any(failure in text for failure in FAILURES):
            expected = json.loads(text)
            both.check("placed.names", lambda e=expected: e, note=f"{path} {[str(name) for name in kept]}",
                       path=str(twins.paths[1]))
         for name, text in kept.items():
            for side in (first, second):
               (side / name).write_text(text, encoding="utf-8")


def damage(both: parity.Both, name: Path, text: str) -> str | None:
   """!A changed text of a source file.
   @param both  both sides
   @param name  the file's name; JSON stays JSON, because the parsers word their errors differently
   @param text  the text
   @return the text, or None: the file is gone
   """
   random = both.random
   if name.suffix == ".json" and random.random() < .8:
      data = json.loads(text)
      both.damage(data)
      names = [data.get(key) for key in ("exits", "conditions", "lists")]
      # Python takes any value as a name of a sequence; Jade refuses it.
      return json.dumps(data) if all(isinstance(n, str) for given in names if isinstance(given, list) for n in given) \
         else text
   if name.suffix == ".json":
      return None
   lines = text.split("\n")
   at = random.randrange(len(lines))
   what = random.randrange(6)
   if what == 0:
      return None
   if what == 1:
      del lines[at]
   elif what == 2:
      lines.insert(at, random.choice(["nonsense", "flag NEW_ONE", "}", "\"", "{"]))
   elif what == 3:
      lines[at] = lines[at][:len(lines[at]) // 2]
   elif what == 4:
      lines.insert(at, "   wait 5")
   else:
      lines.append("flag ADDED")
   return "\n".join(lines)


def compare_events(both: parity.Both, path: Path) -> None:
   """!Edits a map's events in both editors.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import events
   r = both.random
   with Twins(both, path) as twins:
      project, values = twins.project, Values(both, twins)
      name = r.choice(project.map_names())
      doc = project.map(name)
      calls = {
         "add": lambda k, at, f: events.add_event(doc, k, *at, **f),
         "set": lambda k, i, f: events.set_event(doc, k, i, **f),
         "move": lambda k, i, at: events.move_event(doc, k, i, *at),
         "remove": lambda k, i: events.remove_event(project, name, k, i),
         "area": lambda root: events.set_area(doc, name, root),
         "unpainted": lambda on: events.set_unpainted_events(doc, on)}
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         kind = r.choice(list(events.KINDS))
         index = r.randrange(len(events.events(doc, kind)) + 1)
         edits.append(r.choice([
            ["add", kind, values.cell(), values.event(kind)], ["add", kind, values.cell(), {}],
            ["set", kind, index, values.event(kind)], ["set", kind, index, values.event(kind)],
            ["move", kind, index, values.cell()], ["remove", kind, index], ["area", r.choice([*values.maps, None])],
            ["unpainted", r.random() < .7]]))
         outcome += runner.run(doc, edits[-1:], calls)
      hook = {"add_hook": lambda *a: events.add_hook(project, *a),
              "remove_hook": lambda n: events.remove_hook(project, n)}
      hooks = [r.choice([["add_hook", r.choice(["steps", "eggs", "2x"]), r.choice([1, 16, 3, 65536]),
                          r.choice([None, 0, 16])],
                         ["remove_hook", r.choice(["steps", "eggs"])]]) for _ in range(6)]
      outcome += runner.run(project.world, hooks, hook)
      outcome.append([[events.describe(k, e), events.door_cell(e)] for k, _i, e in events.all_events(doc)])
      outcome.append(notices(events.diagnostics(project, name)))
      twins.check("placed.events", outcome, map=name, edits=edits, world_edits=hooks)


def compare_objects(both: parity.Both, path: Path) -> None:
   """!Edits a map's objects in both editors.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import objects
   r = both.random
   with Twins(both, path) as twins:
      project, values = twins.project, Values(both, twins)
      name = r.choice(project.map_names())
      doc = project.map(name)
      calls = {
         "add": lambda at, n, f: objects.add_object(doc, *at, n, **f), "set": lambda i, f: objects.set_object(doc, i,
                                                                                                              **f),
         "rename": lambda i, n: objects.rename_object(doc, i, n), "move": lambda i, at: objects.move_object(doc, i,
                                                                                                            *at),
         "remove": lambda i: objects.remove_object(doc, i), "set_route": lambda *a: objects.set_route(doc, *a),
         "set_option": lambda *a: objects.set_option(doc, *a),
         "add_page": lambda i, w, f: objects.add_page(doc, i, w, **f),
         "set_page": lambda i, j, w, f: objects.set_page(doc, i, j, w, **f),
         "move_page": lambda *a: objects.move_page(doc, *a), "remove_page": lambda *a: objects.remove_page(doc, *a),
         "view": lambda v: objects.set_object_view(doc, v), "stacked": lambda on: objects.set_stacked(doc, on)}
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         items = objects.objects(doc)
         i = r.randrange(len(items) + 1)
         pages = len(items[i].get("pages", [])) if i < len(items) else 0
         page = r.randrange(pages + 1)
         text = r.choice(["left 2\nwait 5", "", "# rest\n  turn  left \nwait 1", "fly", None])
         edits.append(r.choice([
            ["add", values.cell(), r.choice([None, "npc_1", "guard", "2x"]), values.object()], ["add", values.cell(),
                                                                                                None, {}],
            ["set", i, values.object()], ["set", i, values.object()], ["set", i, values.object()],
            ["rename", i, r.choice(["guard", "a b", "maid"])], ["move", i, values.cell()], ["remove", i],
            ["set_route", i, text, r.choice([None, True, False]), r.choice([None, True]), r.choice([None, None, page])],
            ["set_option", i, r.choice([*objects.OPTIONS, "fly"]), r.choice([True, False, None]),
             r.choice([None, page])],
            ["add_page", i, values.when(), values.page()], ["add_page", i, {"self": "B"}, {}],
            ["set_page", i, page, r.choice([None, values.when()]),
             {**values.page(), **values.some({"hidden": [True, False]}, .2)}],
            ["set_page", i, page, r.choice([None, values.when()]), values.page()],
            ["move_page", i, page, r.randrange(3)], ["remove_page", i, page],
            ["view", r.choice([None, [9, 10, 7, 9], [0, 0, 0, 0], [200, 0, 0, 0]])], ["stacked", r.random() < .8]]))
         outcome += runner.run(doc, edits[-1:], calls)
      outcome.append([[objects.describe(o), [objects.describe_page(p) for p in o.get("pages", [])],
                       objects.sight_cells(o)]
                      for o in objects.objects(doc)])
      outcome.append(notices(objects.diagnostics(project, name)))
      data = copy.deepcopy(doc.data)
      twins.check("placed.objects", outcome, map=name, edits=edits)
      for o in data.get("objects", []):
         if r.random() < .3:
            o["overrides"] = [{"flag": r.choice([*values.names["flags"], "F"]), "facing": "up"}, {"facing": "up"}]
      for known in (True, False):
         given = json.loads(json.dumps(data))

         def imported() -> list[Any]:
            left = objects.import_objects(given, values.names if known else None)
            return [left, given]
         both.check("placed.import", imported, note=str(path), path=str(path), map=data, known=known)


def compare_encounters(both: parity.Both, path: Path) -> None:
   """!Edits a world's encounter tables in both editors.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import encounters
   r = both.random
   with Twins(both, path) as twins:
      project = twins.project
      world = project.world
      names = {"species": "species_name"}

      def file(owner: str | None) -> Any:
         return encounters.map_doc(project, owner, True) if owner else encounters.shared_doc(project, True)

      def set_entry(owner: str | None, i: int, j: int, key: str, value: Any) -> None:
         value = encounters.parse_modifiers(value) if key == "modifiers" else value
         encounters.set_entry(file(owner), i, j, **{names.get(key, key): value})

      def set_rate(owner: str | None, i: int, rate: Any) -> None:
         table = encounters.table(file(owner), i)
         if rate is None:
            if "table" not in table:
               raise encounters.DocumentError("a table with its own entries needs a rate")
            table.pop("rate", None)
         else:
            table["rate"] = encounters.check_rate(rate)

      calls = {
         "add_method": lambda *a: encounters.add_method(world,
                                                        *a), "set_method": lambda *a: encounters.set_method(world, *a),
         "add_condition": lambda n: encounters.add_condition(world, n), "rename": lambda *a: encounters.rename(project,
                                                                                                               *a),
         "remove": lambda *a: encounters.remove(project, *a),
         "add_table": lambda o, slot, method: encounters.add_table(file(o), slot, method),
         "add_shared": lambda o, n: encounters.add_shared(file(o), n),
         "remove_table": lambda o, i: encounters.remove_table(file(o), i),
         "set_table": lambda o, i, slot, method, label: encounters.set_table(file(o), i, slot, method, False, label),
         "set_rate": set_rate, "link": lambda o, i, n: encounters.link_shared(file(o), i, n),
         "unlink": lambda o, i: encounters.unlink_shared(project, file(o), i),
         "add_entry": lambda o, *a: encounters.add_entry(file(o), *a), "set_entry": set_entry,
         "remove_entry": lambda o, *a: encounters.remove_entry(file(o), *a),
         "move_entry": lambda o, *a: encounters.move_entry(file(o), *a)}
      maps = r.sample(project.map_names(), min(2, len(project.map_names())))
      species = encounters.species(project)[0][:4] or ["MOTH"]
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         owner = r.choice([*maps, None])
         doc = next((d for n, d in encounters.encounter_docs(project) if n == owner), None)
         tables = encounters.tables(doc) if doc else []
         i = r.randrange(len(tables) + 1)
         j = r.randrange(len(tables[i].get("entries", [])) + 1) if i < len(tables) else 0
         shared = encounters.shared_doc(project)
         pools = {"method": encounters.method_names(project), "condition": encounters.conditions(project),
                  "shared": [t["name"] for t in encounters.tables(shared)] if shared else []}
         kind = r.choice(list(pools))
         old = r.choice([*pools[kind], *pools[kind], "nothing"])
         method, rate = r.choice(pools["method"]), r.choice(["1/10", "12.5%", 0.3, 1, "x", "3/2", [1, 7], None])
         some = list(dict.fromkeys(r.choice([*pools["condition"], "dusk"]) for _ in range(r.randrange(3))))
         key, value = r.choice([
            ("species", r.choice([*species, " ", "NOBODY"])), ("levels", r.choice([3, [4, 9], [5, 5], [9, 4], 0])),
            ("weight", r.choice([1, 30, 0, 70000])), ("requires", some), ("excludes", some),
            ("modifiers",
             r.choice(["", "night x2", "rain x0, night x1/2", "night*0.3", "night", "rain x200", "rain xx"]))])
         table = ["add_table", owner, r.randrange(-1, 17), method] if owner else ["add_shared", None,
                                                                                  r.choice(["pond", "sea"])]
         edits.append(r.choice([
            ["add_method", r.choice(["surf", "lure", " ", method]), r.choice(["step", "script", "x"]),
             r.choice([None, ["foot"], ["x"]])],
            ["set_method", old, r.choice(["step", "script"]), r.choice([None, ["foot"]])],
            ["add_condition", r.choice(["night", "rain", "", "fog"])], ["add_condition",
                                                                        r.choice(["night", "rain", "fog"])],
            ["rename", kind, old, r.choice(["dusk", "rod", "", *pools[kind]])], ["remove", kind, old], table, table,
            ["remove_table", owner, i], ["set_table", owner, i, r.randrange(5), method,
                                         r.choice(["", "Grass"])] if owner
            else table, ["set_rate", owner, i, rate], ["link", owner, i,
                                                       r.choice([*pools["shared"], "nowhere"])] if owner
            else table, ["unlink", owner, i], ["add_entry", owner, i, r.choice(species), 5, 10],
            ["add_entry", owner, i, r.choice(species), 5, 10], ["set_entry", owner, i, j, key, value],
            ["set_entry", owner, i, j, key, value], ["set_entry", owner, i, j, key, value],
            ["remove_entry", owner, i, j], ["move_entry", owner, i, j, r.choice([-1, 1])]]))
         outcome += runner.run(world, edits[-1:], calls)
      for n in project.map_names():
         cells = encounters.slot_cells(project.map(n).data)
         outcome.append([[s, cells[s]] for s in sorted(cells)])
         outcome.append([encounters.describe_slot(project, n, s) for s in range(4)])
         outcome.append(notices(encounters.diagnostics(project, n)))
      outcome.append(notices(encounters.diagnostics(project)))
      active = r.sample(encounters.conditions(project), min(2, len(encounters.conditions(project))))
      for owner, doc in encounters.encounter_docs(project):
         outcome.append([owner, [[encounters.format_rate(encounters.resolved(project, t)[0]),
                                  [[w, share, encounters.format_modifiers(e.get("modifiers"))]
                                   for e, w, share in encounters.shares(project, t, active)]]
                                 for t in encounters.tables(doc)]])
      twins.check("placed.encounters", outcome, edits=edits, active=active)


def compare_locations(both: parity.Both, path: Path) -> None:
   """!Edits a world's locations in both editors.
   @param both  both sides
   @param path  the world file
   @return None
   """
   from capsule_studio.core import encounters, locations
   r = both.random
   with Twins(both, path) as twins:
      project = twins.project
      world = project.world

      def set_map(name: str, key: str | None) -> None:
         with project.map(name).edit("set_map"):
            locations.set_map_location(project, project.map(name), key)

      calls = {
         "transition": lambda n: locations.set_transition(project,
                                                          n), "add_style": lambda n: locations.add_style(project, n),
         "set_style": lambda n, f: locations.set_style(project, n, **f),
         "rename_style": lambda *a: locations.rename_style(project, *a),
         "remove_style": lambda n: locations.remove_style(project,
                                                          n), "add": lambda *a: locations.add_location(project, *a),
         "set_name": lambda k, n: locations.set_location(project, k, n),
         "set_banner": lambda k, b: locations.set_location(project, k, None, b),
         "rename": lambda *a: locations.rename_location(project,
                                                        *a), "remove": lambda k: locations.remove_location(project, k),
         "set_map": set_map, "preview": lambda *a: locations.set_preview(project, *a),
         "add_sequence": lambda *a: locations.add_sequence(project, *a),
         "set_sequence": lambda k, i, s: locations.set_sequence(project, k, i, s),
         "set_when": lambda k, i, w: locations.set_sequence(project, k, i, None, w),
         "remove_sequence": lambda *a: locations.remove_sequence(project, *a)}
      settings = [("ink", ["#ABCDEF", "red", None]), ("fill", ["#102030", "#10203", None]),
                  ("frames", [1, 60, 0, 70000, None]),
                  ("slide", [3, 65, None]), ("frame", ["banner.png", "../x/frame.png", "", None]), ("size", [1])]
      with world.edit("conditions"):
         world.data.setdefault("encounter_conditions", ["night", "rain"])
      conditions = encounters.conditions(project)
      edits: list[runner.Edit] = [["add_style", "plain"], ["add", "home", "HOME", "plain"]]
      outcome = runner.run(world, edits, calls)
      for _ in range(EDITS):
         style = r.choice([*locations.styles(project), "nothing"])
         key = r.choice([*locations.locations(project), "nowhere"])
         when = r.choice([None, [], [r.choice(conditions)], ["dusk"]])
         i = r.randrange(3)
         edits.append(r.choice([
            ["transition", r.choice(["fade", "none", "swirl", None])], ["add_style",
                                                                        r.choice(["wood", "stone", " ", style])],
            ["set_style", style, {k: r.choice(v) for k, v in r.sample(settings, 1 + (r.random() < .3))}],
            ["set_style", style, {k: r.choice(v) for k, v in r.sample(settings[:5], 1)}],
            ["rename_style", style, r.choice(["oak", "", "wood"])], ["remove_style", style],
            ["add", r.choice(["cave", "lake", "", key]), r.choice(["CAVE", " ", "A" * 29, "LAKE 2"]),
             r.choice([None, style])],
            ["set_name", key, r.choice(["TOWN", "", "B" * 28])], ["set_banner", key, r.choice([None, style])],
            ["rename", key, r.choice(["village", "", "cave"])], ["remove", key] if r.random() < .3 else ["preview",
                                                                                                         key, "always"],
            ["set_map", r.choice(project.map_names()), r.choice([None, key])], ["set_map", project.map_names()[0], key],
            ["preview", key, r.choice(["always", "first", "never",
                                       None])], ["add_sequence", key, r.choice(["a.json", "b/c.json", ""]), when],
            ["add_sequence", key, "intro.json", when], ["set_sequence", key, i, "d.json"], ["set_when", key, i, when],
            ["remove_sequence", key, i]]))
         outcome += runner.run(world, edits[-1:], calls)
      outcome.append([locations.describe_style(s) for s in locations.styles(project).values()])
      outcome.append([[locations.describe(v), [locations.describe_entry(e) for e in locations.sequences(project, k)]]
                      for k, v in locations.locations(project).items()])
      outcome.append(notices(locations.diagnostics(project)))
      outcome.append(notices(locations.diagnostics(project, project.map_names()[0])))
      twins.check("placed.locations", outcome, edits=edits, conditions=conditions)


def compare(both: parity.Both) -> None:
   """!Compares the sample worlds.
   @param both  both sides
   @return None
   """
   for folder in WORLDS:
      path = both.engine / folder / "world.json"
      for _ in range(both.rounds):
         compare_names(both, path)
         compare_events(both, path)
         compare_objects(both, path)
         compare_encounters(both, path)
         compare_locations(both, path)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
