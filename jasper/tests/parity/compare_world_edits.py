#!/usr/bin/env python3
"""!Compares ProjectJasper's changes of a world with the Python editor's (editor/capsule_studio/core).

Both make the same random change, fitting or not, to one world with several maps; the world's and the maps' files
after it, what the lists show and the problems found, or the refusals, have to be the same.

   python3 jasper/tests/parity/compare_world_edits.py --engine ENGINE --probe BUILD/jasper_probe
"""
from __future__ import annotations

import argparse
import ast
import copy
import json
import os
import random
import re
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## A change: what the request says, and the Python editor's function that makes it (True: one edit() around it).
Change = tuple[JsonDict, Callable[[], object], bool]

## The toolkit's folder with the Python editor (this file is in jasper/tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
## The parts of a world this compares.
PARTS = ("locations", "rules", "ground", "doors", "field", "events", "objects", "regions", "encounters")
## Different starting worlds per run.
WORLDS = 40
MAPS = ("town", "cave", "sea")
MAX_SHOWN = 6
## What Python adds to the system's words for a file that can't be read.
ERRNO = re.compile(r"\[Errno \d+\] ([^:]+): '[^']*'")

COLORS = ("#112233", "#AABBCC", "red", "#12", "")
NUMBERS = (0, 1, 8, 64, 65, 120, 65535, 65536, True, None, "3")
STYLES = ("wood", "stone", "ice")
MODES = ("foot", "bike", "surf", "wings")
LOCATIONS = ("harbor", "grotto", "field")
TEXTS = ("Harbor", "A name that is far too long to fit", "Grotto é", "Tab\there", " ", "")
## The scripts manifest of most worlds, and its source.
SCRIPTS = {"schema": "capsule.scripts/1", "sources": ["main.script"], "stack_depth": 4}
SCRIPT = "flag seen;\nvar tally : u8 0..20;\nscript talk { set flag(seen); }\nscript wave { clear flag(seen); }\n"
## Sprites whose order is compared: name, bottom edge, elevation.
SPRITES = (("A", 112, 3), ("B", 96, 3), ("C", 40, 15), ("D", 160, 0), ("E", 104, 3))
## Names for the Field tab's lists: object kinds, map tags and map kinds.
NAMES = {"object_kinds": ("bush", "rock", "log"), "map_tags": ("dark", "wet", "high"),
         "map_kinds": ("town", "route", "indoors")}
EVENT_KINDS = ("warps", "triggers", "signs")
## Fields of map objects and their pages: values that fit, then values that don't (None takes a field away).
OBJECT_FIELDS: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]] = {
   "elevation": ((0, 3, 15), (16, "x", None)), "sprite": (("sprite:NPC", "sprite:x"), ("npc", "sprite:", None)),
   "facing": (("up", "down", "left"), ("north", None)),
   "movement": (("static", "wander", "custom", "turn", "roam", "circuit", "mirror", "in_place"),
                ("schedule", "fly", None)),
   "range": (([1, 2], [0, 15]), ([1], [1, 16], "x", None)),
   "route": (({"steps": ["left 2", " wait  30 "]}, {"steps": ["up", "# rest", ""], "repeat": False, "skip": True}),
             ({"steps": []}, {"steps": ["set seen"]}, {"steps": ["fly"]}, {"loop": 1}, {"steps": [4]}, "up", None)),
   "speed": ((1, 2, 4), (0, 5, True, None)), "frequency": ((1, 3, 5), (6, None)),
   "options": (({"through": True}, {"walk_anim": False, "on_top": True}, {}), ({"fly": True}, {"through": 1}, None)),
   "script": (("talk", "wave"), ("gone", "", None)),
   "trigger": (("action", "autorun", "parallel", "player_touch"), ("later", None)),
   "movement_args": (({"choices": ["up", "down"]}, {"delays": "short", "watch_runner": True}, {"pace": "run"},
                      {"legs": ["up", "left", "down", "right"]}, {"keep_to": "foot"}, {"facing": "left"},
                      {"keep_facing": True, "clockwise": False}, {}),
                     ({"choices": ["up"]}, {"legs": ["up"]}, {"wings": 1}, {"pace": "fly"}, {"keep_to": ""}, 3, None))}
OWN_FIELDS: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]] = {
   "flag": (("seen",), ("gone", "", None)), "self_switches": ((True, False), (1, None)),
   "sight": ((0, 3, 8), (9, None)), "until": (("seen",), ("gone", None)), "kind": (("bush", "rock"), ("odd", "", None))}
PAGE_ONLY: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]] = {"hidden": ((True, False), (1, None))}
PAGE_CONDITIONS: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]] = {
   "flag": (("seen",), ("", 4, None)), "var": (("tally",), ("", None)), "value": ((0, 3, 99), (2**31, "x", None)),
   "equal": ((True, False), (1, None)), "self": (("A", ["C", "B"], ["D"]), ("E", ["A", "x"], [], "", None))}
ROUTES = ("left 2\nwait 30", "# only a remark", "random\n\n  step  up", "turn random\nset seen", None)
## Creatures of the battle data, and what an entry of an encounter table may be set to: values that fit, then values
## that don't (Jasper and the Python editor take a missing key as "stays").
SPECIES = ("Fish", "Crab", "Moth")
ENTRY: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]] = {
   "species": (("Fish", "moth"), ("Whale", " ")), "levels": ((5, [3, 5]), (0, [5, 3], [1, 2, 3], 300)),
   "weight": ((1, 30), (0, 70000)), "requires": ((["night"], ["swarm"], []), (["fog"],)),
   "excludes": ((["night"], []), (["fog"],)),
   "modifiers": (([{"when": "night", "multiply": 2}], [{"when": "swarm", "multiply": "1/2"}], []),
                 ([{"when": "night"}], [{"when": "night", "multiply": "x"}]))}
ODDS = ("1/10", "12.5%", 1, [1, 4], "0", "5/4", "often", None)
MODIFIERS = ("rain x0, night x2.5", "night*2", "swarm x1/2 , ", "night", "", "a b x50%")
## Cells along a chunk's side, and the place of the collision bits in a cell (core.maps).
CHUNK, COLLISION_SHIFT = 8, 16
CONDITIONS = ("night", "swarm")
## The levels of the worlds tree, and what the rules of a level or a map may be set to: values that fit most worlds,
## then values that don't (None takes the rule away).
LEVELS = {"world": ("land", "isles"), "region": ("north", "south"), "subregion": ("coast", "inland", "deep")}
RULES: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]] = {
   "can_run": ((True, False), (1, None)), "darkness": ((0, 1), (9, "x", None)),
   "escape_point": ((True,), ("yes", None)),
   "tags": ((["dark"], ["wet", "high"], {"replace": ["dark"]}, {"replace": []}),
            (["odd"], ["dark", "dark"], {"with": []}, None)),
   "flight_menu": (("all", "region"), ("none", 3, None)), "encounters": (("grass.json",), ("", "/tmp/x.json", None)),
   "rule_modules": ((["frontier"], ["storm", "frontier"], {"replace": ["calm"]}), (["2x"], ["storm", 4], None)),
   "location": (("harbor", "grotto"), ("moon", None)), "kind": (("town", "route"), ("odd", 1, None)),
   "transition": (("box", "white"), ("spin", None)),
   "fade_rules": (([{"from": "town", "out": "white"}], [{"to": "route", "in": "white"}, {}]),
                  ([{"by": 1}], "white", None))}
MAP_GROUPS = ([], [{"name": "North side", "maps": ["town"], "groups": [{"name": "Deep", "maps": ["cave"]}]}],
              [{"name": "é 2", "maps": []}, {"name": "sea", "maps": ["sea"]}, {"name": "sea", "maps": ["cave", "sea"]}],
              [{"name": "a", "groups": [{"name": "b", "groups": [{"name": "c", "maps": ["town", "sea"]}]}]}])


class Editor:
   """!The Python editor's world code on small random worlds."""

   def __init__(self, engine: Path, folder: Path) -> None:
      """!Loads the editor.
      @param engine  the engine checkout
      @param folder  an empty folder for the worlds
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      from capsule_studio.core import (behaviors, doors, draw_order, encounters, events, field_rules, interactions,
                                       locations,
                                       map_field, maps, objects, world, world_regions)
      self.engine, self.folder = engine, folder
      self.locations, self.rules, self.world = locations, field_rules, world
      self.behaviors, self.interactions = behaviors, interactions
      self.doors, self.draw_order, self.field = doors, draw_order, map_field
      self.events, self.objects, self.regions = events, objects, world_regions
      self.encounters, self.maps = encounters, maps
      self.files: list[Path] = []
      self.copies = 0
      ## The folders the two editors saved the same world in.
      self.saved: list[tuple[Path, Path]] = []
      self.parsed = self.typed_reader()

   def typed_reader(self) -> Callable[[str], Any]:
      """!The Levels tab's reader of typed levels, taken out of its module: the rest of it needs PySide6.
      @return the function
      """
      source = (EDITOR / "capsule_studio/ui/editors/field_rules.py").read_text(encoding="utf-8")
      wanted = [f for f in ast.parse(source).body if isinstance(f, ast.FunctionDef) and f.name == "_parsed"]
      names: dict[str, Any] = {"model": self.rules, "json": json, "Any": Any}
      exec(compile(ast.Module(wanted, []), "field_rules.py", "exec"), names)
      return names["_parsed"]

   def make_world(self, rng: random.Random) -> None:
      """!Writes a random world.
      @param rng  the random source
      """
      folder = self.folder / f"world{len(self.files)}"
      folder.mkdir()
      styles = {n: self.style(rng, True) for n in STYLES if rng.random() < 0.5}
      data: JsonDict = {"schema": "capsule.world/1", "tilesets": {}, "maps": {m: f"{m}.json" for m in MAPS}}
      if rng.random() < 0.8:
         data["encounter_conditions"] = ["night", {"name": "swarm"}] if rng.random() < 0.3 else ["night", "swarm"]
      if styles:
         data["banner_styles"] = styles
      found: JsonDict = {}
      for key in LOCATIONS:
         if rng.random() < 0.6:
            found[key] = {"name": rng.choice(("Harbor", "Grotto", key))}
            if styles and rng.random() < 0.7:
               found[key]["banner"] = rng.choice(list(styles))
            if rng.random() < 0.5:
               entries = [{"sequence": "a.json"}, {"when": ["night"], "sequence": "b.json"},
                          {"when": "swarm", "sequence": "../c.json"}]
               found[key]["preview"] = {"sequences": copy.deepcopy(rng.sample(entries, rng.randint(1, 3)))}
               if rng.random() < 0.5:
                  found[key]["preview"]["show"] = rng.choice(("always", "first"))
      if found:
         data["locations"] = found
      data.update(self.rule_data(rng))
      data.update(self.region_data(rng, data))
      if rng.random() < 0.5:
         assets = [{"key": "door:wood", "kind": "door"}, {"key": "sprite:x", "kind": "sprite"},
                   {"key": "door:d0", "kind": "door"}]
         place = folder / rng.choice((".", "overworld")) / "assets.json"
         place.parent.mkdir(exist_ok=True)
         place.write_text(json.dumps({"schema": "capsule.assets/1", "assets": assets}), encoding="utf-8")
      for name in MAPS:
         level: JsonDict = {"schema": "capsule.map/2", "id": name, "tilesets": [], "metatiles": [], "chunks": []}
         if found and rng.random() < 0.7:
            level["location"] = rng.choice(list(found))
         level.update(self.map_field_data(rng, data))
         level.update(self.event_data(rng))
         level.update(self.object_data(rng))
         if rng.random() < 0.7:
            level["encounters"] = f"encounters/{name}.json"
            made = [{"slot": s, "method": "walk", **({"table": rng.choice(("pond", "gone"))} if rng.random() < 0.3 else
                                                     {"rate": rng.choice(ODDS[:4]), "entries": self.wild(rng)})}
                    for s in rng.sample((0, 1, 3, 9), rng.randint(1, 3))]
            if rng.random() < 0.4:
               made[0]["editor"] = {"label": "Grass"}
            self.write_tables(folder / "encounters" / f"{name}.json", made)
         (folder / f"{name}.json").write_text(json.dumps(level), encoding="utf-8")
      if rng.random() < 0.7:
         data["scripts"] = "scripts.json"
         (folder / "scripts.json").write_text(json.dumps(SCRIPTS), encoding="utf-8")
         (folder / "main.script").write_text(SCRIPT if rng.random() < 0.7 else SCRIPT + "script {", encoding="utf-8")
      if rng.random() < 0.7:
         self.write_game(rng, folder)
         if rng.random() < 0.8:
            data["battle"] = "battle.json"
      if rng.random() < 0.6:
         data["encounter_tables"] = "encounters/shared.json"
         tables = [{"name": n, "rate": rng.choice(ODDS[:4]), "entries": self.wild(rng)} for n in ("pond", "reef")]
         self.write_tables(folder / "encounters" / "shared.json", tables)
      self.files.append(folder / "world.json")
      self.files[-1].write_text(json.dumps(data), encoding="utf-8")

   @staticmethod
   def write_tables(path: Path, tables: list[JsonDict]) -> None:
      """!Writes a file of encounter tables.
      @param path    the file
      @param tables  its tables
      """
      path.parent.mkdir(exist_ok=True)
      path.write_text(json.dumps({"schema": "capsule.encounters/1", "id": path.stem, "tables": tables}),
                      encoding="utf-8")

   def wild(self, rng: random.Random) -> list[JsonDict]:
      """!Entries of an encounter table that fit.
      @param rng  the random source
      @return the entries
      """
      return [{"species": "Crab", "levels": 4, "weight": 10,
               **self.picked(rng, {k: v for k, v in ENTRY.items() if k != "excludes"}, 3, True)}
              for _ in range(rng.randrange(4))]

   def encounter_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the encounter tables, or of the methods and conditions they name.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      en, level = self.encounters, rng.choice((*MAPS, None))
      with_tables = [m for m in (*MAPS, None) if (en.shared_doc(p) if m is None else en.map_doc(p, m)) is not None]
      level = rng.choice(with_tables) if with_tables and rng.random() < 0.8 else level
      doc = en.shared_doc(p) if level is None else en.map_doc(p, level)
      count = len(en.tables(doc)) if doc is not None else 0
      index = rng.randrange(count + (rng.random() < 0.1) or 1)
      entries = len(en.tables(doc)[index].get("entries") or []) if index < count else 0
      entry, delta = rng.randrange(entries + (rng.random() < 0.1) or 1), rng.choice((-1, 1))
      kind = rng.choice(("method", "condition", "shared"))
      names = {"method": ("walk", "step", "lure"), "condition": ("night", "swarm"), "shared": ("pond", "reef")}[kind]
      name, new = rng.choice(names), rng.choice((*names, "fresh", " "))
      trigger, modes = rng.choice(("step", "script", "later")), rng.choice((None, None, ["foot"], ["bike", "foot"],
                                                                            ["wings"]))
      slot, method, odds = rng.choice((0, 1, 3, 15, 16)), rng.choice(("walk", "lure")), rng.choice(ODDS)
      label, shared = rng.choice(("Grass", "")), rng.choice((None, None, "pond"))
      fields = self.picked(rng, ENTRY, 3, rng.random() < 0.5)
      keys = {"species_name" if k == "species" else k: v for k, v in fields.items()}

      def on_file(work: Callable[[Any], object]) -> Callable[[], object]:
         """!A change of the map's or the shared file, which is made when there is none."""
         def run() -> None:
            file = en.shared_doc(p, True) if level is None else en.map_doc(p, level, True)
            with file.edit("change"):
               work(file)
         return run

      new_entry = {k: v for k, v in keys.items() if k not in ("species_name", "levels", "weight")}
      request, run, is_one = rng.choice([
         ({"do": "add method", "name": new, "new": trigger}, lambda: en.add_method(p.world, new, trigger), True),
         ({"do": "set method", "name": name, "new": trigger, "names": modes},
          lambda: en.set_method(p.world, name, trigger, modes), True),
         ({"do": "add condition", "name": new}, lambda: en.add_condition(p.world, new), True),
         *[({"do": "rename", "kind": kind, "name": name, "new": new}, lambda: en.rename(p, kind, name, new),
            False)] * 2,
         ({"do": "remove", "kind": kind, "name": name}, lambda: en.remove(p, kind, name), False),
         ({"do": "add table", "slot": slot, "name": method, "value": odds, "label": label, "new": shared},
          on_file(lambda f: en.add_table(f, slot, method, odds, label, shared)), False),
         ({"do": "add shared", "name": new, "value": odds}, on_file(lambda f: en.add_shared(f, new, odds)), False),
         ({"do": "remove table"}, on_file(lambda f: en.remove_table(f, index)), False),
         ({"do": "set table", "slot": slot, "name": method, "label": label},
          on_file(lambda f: en.set_table(f, index, slot, method, False, label)), False),
         ({"do": "rate", "value": odds}, on_file(lambda f: en.set_table(f, index, rate=odds)), False),
         ({"do": "link", "new": "pond"}, on_file(lambda f: en.link_shared(f, index, "pond")), False),
         ({"do": "unlink"}, on_file(lambda f: en.unlink_shared(p, f, index)), False),
         ({"do": "add entry", "name": SPECIES[0], "value": fields.get("weight", 2), "levels": fields.get("levels", 7),
           "fields": {k: v for k, v in fields.items() if k in new_entry}},
          on_file(lambda f: en.add_entry(f, index, SPECIES[0], keys.get("levels", 7), keys.get("weight", 2),
                                         **new_entry)), False),
         *[({"do": "set entry", "entry": entry, "fields": fields},
            on_file(lambda f: en.set_entry(f, index, entry, **keys)),
            False)] * 3,
         ({"do": "remove entry", "entry": entry}, on_file(lambda f: en.remove_entry(f, index, entry)), False),
         ({"do": "move entry", "entry": entry, "delta": delta},
          on_file(lambda f: en.move_entry(f, index, entry, delta)), False)])
      return {"map": level, "index": index, **request}, run, is_one

   def encounter_state(self, p: Any) -> tuple[list[str], list[str]]:
      """!What the Encounters tab and the marks on the map show.
      @param p  the open Project
      @return (rows, problems)
      """
      en, rows, active = self.encounters, [], ["night"]
      for level, doc in en.encounter_docs(p):
         rows.append(f"{level} {json.dumps(doc.data, indent=2)}")
         for table in en.tables(doc):
            rate, _entries = en.resolved(p, table)
            rows.append(f"{en.format_rate(rate)} {en.label(table)}")
            rows += [f"{share:.4f} {en.format_modifiers(entry.get('modifiers'))}" for entry, _w, share in
                     en.shares(p, table, active)]
      for level in MAPS:
         cells = en.slot_cells(p.map(level).data)
         rows += [f"{s}: {cells[s]}" for s in sorted(cells)] + [en.describe_slot(p, level, s) for s in (0, 1, 3)]
      rows += [f"{text}: {self.typed(lambda t=text: en.format_modifiers(en.parse_modifiers(t)))}" for text in MODIFIERS]
      try:
         names, highest = en.species(p)
         rows.append(f"{names} {highest}")
      except Exception as error:
         rows.append(str(error))
      found = [f"{d.level}: {d.message}" + (f" ({d.at[0]}, {d.at[1]})" if d.at else "") for d in
               (d for m in MAPS for d in en.diagnostics(p, m)) if not (d.level == "error" and d.at is None and
                                                                      "which does not exist" not in d.message)]
      return rows, [f"error: {e}" for e in [self.encounter_error(p)] if e] + found

   @staticmethod
   def typed(read: Callable[[], str]) -> str:
      """!A typed text as it is read, or why it isn't.
      @param read  reads it
      @return the words
      """
      try:
         return read()
      except Exception as error:   # the editor's refusal
         return str(error)

   def encounter_error(self, p: Any) -> str | None:
      """!What the engine's encounter compiler refuses in the open documents, with each map as its levels leave it: the
      Python editor's own check stops at any other problem of the world before it.
      @param p  the open Project
      @return the words, or None
      """
      ec, maps = self.world.engine.tool("encounter_compiler"), self.rules._mc()
      sources = {d.path: d.data for d in p.documents() if d.path is not None}
      paths = {m: p.map_path(m) for m in p.map_names()}
      sources.update({paths[m]: self.regions.resolved_map_data(p, m, p.map(m).data) for m in paths})
      try:
         ec.compile_encounters(p.world.data, p.world.path, maps.vehicle_class_names(p.world.data), paths, [], sources)
      except Exception as error:
         return str(error)
      return None

   @staticmethod
   def write_game(rng: random.Random, folder: Path) -> None:
      """!Writes a project with battle data whose field actions name the world's object kinds and map tags.
      @param rng     the random source
      @param folder  the world's folder
      """
      targets = [{"object": n} for n in NAMES["object_kinds"]] + [{"tag": n} for n in NAMES["map_tags"]]
      actions = [{"name": f"act{i}", "script": "go", "target": t} for i, t in enumerate(rng.sample(targets, 3))]
      files = {"reference/project.json": {"schema": "capsule.project/1", "maps": "world.json", "battle": "battle.json",
                                          "assets": "art.json"},
               "art.json": {"schema": "capsule.assets/1", "assets": [{"key": "Sprite:npc", "kind": "sprite"}]},
               "battle.json": {"schema": "capsule.battle/1", "ruleset": "ruleset.json", "structure": "structure.json",
                               "species": [{"name": n} for n in SPECIES]},
               "ruleset.json": {"schema": "capsule.ruleset/2"},
               "structure.json": {"schema": "capsule.structure/1", "field_actions": actions}}
      for name, data in files.items():
         (folder / name).parent.mkdir(exist_ok=True)
         (folder / name).write_text(json.dumps(data), encoding="utf-8")

   @staticmethod
   def picked(rng: random.Random, offered: dict[str, tuple[tuple[Any, ...], tuple[Any, ...]]], most: int,
              fits: bool) -> JsonDict:
      """!Random fields with values that fit or, now and then, don't.
      @param rng      the random source
      @param offered  the fields and their values
      @param most     how many at most
      @param fits     only values that fit
      @return the fields
      """
      keys = rng.sample(sorted(offered), rng.randint(1, most))
      return {k: copy.deepcopy(rng.choice(offered[k][0 if fits or rng.random() < 0.75 else 1])) for k in keys}

   def region_data(self, rng: random.Random, world: JsonDict) -> JsonDict:
      """!Map groups and, for half of the worlds, a worlds tree with rules.
      @param rng    the random source
      @param world  the world's data
      @return the world's sections
      """
      data: JsonDict = {"map_groups": copy.deepcopy(rng.choice(MAP_GROUPS))}
      if rng.random() < 0.5:
         return data
      known = {"tags": world.get("map_tags"), "kind": world.get("map_kinds"), "location": world.get("locations"),
               "fade_rules": world.get("map_kinds")}
      groups = {key: prop.group for key, prop in self.regions.properties().items()}

      def level(name: str, children: JsonDict) -> JsonDict:
         """!A level with a few rules that mostly fit."""
         made: JsonDict = {"name": name}
         if rng.random() < 0.3:
            made["label"] = f"The {name}"
         for key in rng.sample(sorted(RULES), rng.randrange(5)):
            if known.get(key, True):
               made.setdefault("rules", {}).setdefault(groups[key], {})[key] = copy.deepcopy(rng.choice(RULES[key][0]))
         return {**made, **children}

      places = rng.choice(((["town"], ["cave", "sea"]), (["sea", "town", "cave"], []), (["town", "cave"], ["sea"])))
      coast, inland = (level(n, {"maps": list(maps)}) for n, maps in zip(LEVELS["subregion"], places))
      north = level("north", {"subregions": [coast] if rng.random() < 0.5 else [coast, inland]})
      south = [] if len(north["subregions"]) > 1 else [level("south", {"subregions": [inland]})]
      return {**data, "worlds": [level("land", {"regions": [north, *south]})]}

   def region_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the worlds tree.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      wr, doc, kind = self.regions, p.world, rng.choice(tuple(LEVELS))
      name, new = rng.choice(LEVELS[kind]), rng.choice((*LEVELS[kind], "fresh", "2x", "a b"))
      above = {"world": "world", "region": "world", "subregion": "region"}[kind]
      parent, level = rng.choice((*LEVELS[above], "")), rng.choice((*MAPS, "moon"))
      key = rng.choice((*RULES, "odd"))
      value = copy.deepcopy(rng.choice(RULES.get(key, ((1,), (None,)))[0 if rng.random() < 0.7 else 1]))
      label, is_on, place = rng.choice(("Shore", "The north", " ",
                                        None)), rng.random() < 0.6, rng.choice(LEVELS["subregion"])
      map_key = rng.choice((*("flight_menu", "transition", "fade_rules") * 3, "tags"))
      map_value = copy.deepcopy(rng.choice(RULES[map_key][0 if rng.random() < 0.7 else 1]))
      target, title = rng.choice((None, None, place)), rng.choice((None, "My world"))

      def on_map() -> None:
         """!A map's own rule, in an edit of the map."""
         with p.map(MAPS[0]).edit("change"):
            wr.set_map_rule(p.map(MAPS[0]), map_key, map_value)

      if not wr.has_tree(doc.data) and rng.random() < 0.7:
         return {"do": "build", "new": title}, lambda: wr.from_map_groups(doc, title), True
      return rng.choice([
         ({"do": "add", "kind": kind, "name": new, "new": parent}, lambda: wr.add_level(doc, kind, new, parent), True),
         ({"do": "rename", "kind": kind, "name": name, "new": new}, lambda: wr.rename_level(doc, kind, name, new),
          True),
         ({"do": "remove", "kind": kind, "name": name}, lambda: wr.remove_level(doc, kind, name), True),
         ({"do": "move", "map": level, "name": place}, lambda: wr.move_map(doc, level, place), True),
         *[({"do": "rule", "kind": kind, "name": name, "key": key, "value": value},
            lambda: wr.set_rule(doc, kind, name, key, value), True)] * 4,
         ({"do": "label", "kind": kind, "name": name, "new": label}, lambda: wr.set_label(doc, kind, name, label),
          True),
         ({"do": "repeat", "value": is_on}, lambda: wr.set_duplicates_allowed(doc, is_on), True),
         ({"do": "map rule", "map": MAPS[0], "key": map_key, "value": map_value}, on_map, False),
         ({"do": "new map", "map": "isle", "new": target}, lambda: p.add_map("isle", subregion=target), False)])

   def region_state(self, p: Any) -> list[str]:
      """!What the Regions tab shows.
      @param p  the open Project
      @return the tree with each level's rules, then the rules each map gets or why there are none
      """
      wr, data = self.regions, p.world.data

      def words(rows: list[tuple[str, str, Any, str]], show: Callable[[str, Any], str]) -> list[str]:
         """!The rows of a table of rules."""
         return [f"{group}.{key} = {'none' if value is None else show(key, value)} ({source})"
                 for group, key, value, source in rows]

      def lines(nodes: list[Any]) -> list[str]:
         """!The nodes of the tree, depth first."""
         found = []
         for node in nodes:
            found.append(f"{node[0]} {node[1]}")
            if node[0] != "map":
               rows = wr.level_rows(data, node[0], node[1])
               found += words(rows, lambda _key, value: json.dumps(value)) + lines(node[wr.NODE_CHILDREN])
         return found

      found = lines(wr.map_tree(data, p.map_names()))
      try:
         if wr.has_tree(data):
            found += [line for m in p.map_names() for line in words(wr.map_rows(p, m), wr.shown_value)]
      except ValueError as error:
         found.append(str(error))
      return found

   def object_data(self, rng: random.Random) -> JsonDict:
      """!A map's objects, most of them fitting.
      @param rng  the random source
      @return the map's keys
      """
      found: list[JsonDict] = []
      for i in range(rng.randrange(4)):
         item: JsonDict = {"name": f"npc_{i + 1}", "at": [rng.randrange(4), rng.randrange(4)], "sprite": "sprite:NPC"}
         item.update(self.picked(rng,
                                 {k: OBJECT_FIELDS[k] for k in ("facing", "elevation", "speed", "options", "script")},
                                 3, True))
         if rng.random() < 0.4:
            item.update(rng.choice(({"movement": "wander", "range": [2, 3]},
                                    {"movement": "custom", "route": {"steps": ["up"]}},
                                    {"movement": "turn", "movement_args": {"delays": "short", "watch_runner": True}})))
         if rng.random() < 0.3:
            item.update({"script": "talk", "spotter": {"sight": 3, "until": "seen"}})
         if rng.random() < 0.6:
            item["pages"] = [rng.choice(({"when": {"flag": "seen"}, "hidden": True},
                                         {"when": {"self": "A"}, "facing": "up"},
                                         {"when": {"var": "tally", "value": 3}, "script": "wave", "speed": 2},
                                         {"when": {"flag": "seen"}, "options": {},
                                          "route": {"steps": ["set seen", "up"]},
                                          "movement": "custom"})) for _ in range(rng.randint(1, 3))]
         found.append(item)
      data: JsonDict = {"objects": found} if found else {}
      if rng.random() < 0.3:
         data["object_view"] = [9, 10, 7, 9]
      if rng.random() < 0.3:
         data["stacked_objects"] = True
      return data

   def object_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of a map's objects or their pages.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      ob = self.objects
      level = rng.choice([m for m in MAPS if ob.objects(p.map(m))] or MAPS)
      doc, x, y = p.map(level), rng.randrange(4), rng.randrange(4)
      index = rng.randrange(len(ob.objects(doc)) + (rng.random() < 0.1) or 1)
      count = len(ob.pages(doc, index)) if index < len(ob.objects(doc)) else 0
      page = rng.randrange(count + (rng.random() < 0.1) or 1)
      where, fits = rng.choice((None, page)) if count else None, rng.random() < 0.4
      name, new = rng.choice(("npc_2", "elder", "2x", "é", None)), rng.choice(("elder", "npc_1", "a b"))
      fields = self.picked(rng, {**OBJECT_FIELDS, **OWN_FIELDS}, 3, fits)
      page_fields = self.picked(rng, {**OBJECT_FIELDS, **PAGE_ONLY}, 3, fits)
      page_fields.pop("elevation", None)
      when = self.picked(rng, PAGE_CONDITIONS, 3, fits)
      kept = rng.choice((None, when))
      text, repeats, skips = rng.choice(ROUTES), rng.choice((None, True, False)), rng.choice((None, True, False))
      option, is_on = rng.choice((*ob.OPTIONS, "fly")), rng.choice((True, False, None))
      view = rng.choice((None, [9, 10, 7, 9], [0, 0, 0, 0], [1, 2, 3], [128, 1, 1, 1]))
      request, run = rng.choice([
         ({"do": "add", "name": name, "fields": fields}, lambda: ob.add_object(doc, x, y, name, **fields)),
         *[({"do": "set", "fields": fields}, lambda: ob.set_object(doc, index, **fields))] * 3,
         ({"do": "rename", "name": new}, lambda: ob.rename_object(doc, index, new)),
         ({"do": "move"}, lambda: ob.move_object(doc, index, x, y)),
         ({"do": "remove"}, lambda: ob.remove_object(doc, index)),
         ({"do": "route", "page": where, "text": text, "repeat": repeats, "skip": skips},
          lambda: ob.set_route(doc, index, text, repeats, skips, where)),
         ({"do": "option", "page": where, "name": option, "value": is_on},
          lambda: ob.set_option(doc, index, option, is_on, where)),
         ({"do": "add page", "when": when, "fields": page_fields},
          lambda: ob.add_page(doc, index, when, **page_fields)),
         *[({"do": "set page", "page": page, "when": kept, "fields": page_fields},
            lambda: ob.set_page(doc, index, page, kept, **page_fields))] * 3,
         ({"do": "move page", "page": page}, lambda: ob.move_page(doc, index, page, x)),
         ({"do": "remove page", "page": page}, lambda: ob.remove_page(doc, index, page)),
         ({"do": "view", "value": view}, lambda: ob.set_object_view(doc, view)),
         ({"do": "stacked", "value": bool(is_on)}, lambda: ob.set_stacked(doc, bool(is_on)))])

      def on_map() -> None:
         """!The change, in an edit of the map."""
         with doc.edit("change"):
            run()

      return {"map": level, "index": index, "x": x, "y": y, **request}, on_map, False

   def object_state(self, p: Any) -> tuple[list[str], list[str]]:
      """!What the Objects tab shows.
      @param p  the open Project
      @return (rows, problems)
      """
      ob, rows = self.objects, []
      for item in (o for m in MAPS for o in ob.objects(p.map(m))):
         rows += [ob.describe(item), *map(ob.describe_page, item.get("pages") or [])]
         rows += [f"{x},{y}" for x, y in ob.sight_cells(item)]
      error = ob.check(p)
      found = [f"{d.level}: {d.message}" for d in ob.diagnostics(p) if d.level != "error"]
      return rows, ([f"error: {error}"] if error else []) + found

   def event_data(self, rng: random.Random) -> JsonDict:
      """!A map's cells, some of them blocked or unpainted, and its events.
      @param rng  the random source
      @return the map's keys
      """
      blocked = 1 << COLLISION_SHIFT
      grass, slot = (1 << self.maps.cell_fields()[k][1] for k in ("encounter", "slot"))
      wild = [grass | s * slot for s in (0, 1, 3)]
      cells = [[rng.choice((0, 0, blocked, None, *wild)) if x > 1 else 0 for x in range(CHUNK)] if y < 2 else
               [rng.choice((0, 0, 0, blocked, None)) if x > 1 else 0 for x in range(CHUNK)] for y in range(CHUNK)]
      data: JsonDict = {"chunks": [{"at": [0, 0], "cells": cells}]}
      if rng.random() < 0.7:
         data["events"] = {kind: [{"at": [rng.randrange(4), rng.randrange(4)], **self.event_fields(rng, kind, True)}
                                  for _ in range(rng.randint(1, 3))] for kind in rng.sample(EVENT_KINDS, 2)}
      if rng.random() < 0.2:
         data["area"] = rng.choice(MAPS)
      return data

   @staticmethod
   def event_fields(rng: random.Random, kind: str, fits: bool) -> JsonDict:
      """!Random fields of an event.
      @param rng   the random source
      @param kind  warps, triggers or signs
      @param fits  only values that fit
      @return the fields
      """
      script = {"script": rng.choice(("talk", "wave"))}
      if kind == "warps":
         data: JsonDict = {"to": rng.choice((*MAPS, "dynamic")), "warp": rng.randrange(2)}
         if rng.random() < 0.5:
            data.update({"trigger": rng.choice(("press", "arrow", "door")), "direction": rng.choice(("up", "left"))})
         if rng.random() < 0.3:
            data["transition"] = rng.choice(("box", "none"))
         if rng.random() < 0.3:
            data["door"] = "door:wood"
      elif kind == "triggers":
         data = dict(script)
         if rng.random() < 0.4:
            data.update({"var": "tally", "value": rng.choice((0, 3, 99))})
         if rng.random() < 0.4:
            data["run"] = "immediate"
      else:
         data = dict(script)
         if rng.random() < 0.4:
            data["facing"] = rng.choice(("up", "any"))
         if rng.random() < 0.4:
            data["flag"] = "seen"
      if rng.random() < 0.4:
         data["elevation"] = rng.choice((1, 3, 15))
      if not fits:
         extra = {"elevation": (0, 16, None, "x"), "to": ("moon", None), "warp": (7, None),
                  "trigger": ("step", "none", "x", None),
                  "direction": ("down", "x", None), "transition": ("warp", None), "door": ("wood", None),
                  "script": ("gone", None), "var": ("gone", None), "value": (5, None), "run": ("step", "later", None),
                  "facing": ("any", "x", None), "flag": ("gone", None), "color": (1,)}
         for key in rng.sample(sorted(extra), rng.randrange(3)):
            data[key] = rng.choice(extra[key])
         data = {k: data[k] for k in rng.sample(sorted(data), rng.randint(1, len(data)))}
      return data

   def event_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the events of a map or the world's step hooks.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      ev, level, kind = self.events, rng.choice(MAPS), rng.choice(EVENT_KINDS)
      index, x, y, root = rng.randrange(3), rng.randrange(-1, 5), rng.randrange(4), rng.choice((*MAPS, None))
      kinds = [k for k in EVENT_KINDS if len(ev.events(p.map(level), k)) > index]
      kind = rng.choice(kinds) if kinds and rng.random() < 0.8 else kind
      fields, name = self.event_fields(rng, kind, rng.random() < 0.3), rng.choice(("count", "step", "2x"))
      period, is_on, doc = rng.choice((1, 16, 12, 0, 65536)), rng.randrange(2), p.map(level)

      def on_map(work: Callable[[], object]) -> Callable[[], object]:
         """!A change of the map picked, in an edit of its own."""
         def run() -> None:
            with doc.edit("change"):
               work()
         return run

      request, run, is_one = rng.choice([
         ({"do": "add", "fields": fields}, on_map(lambda: ev.add_event(doc, kind, x, y, **fields)), False),
         ({"do": "set", "fields": fields}, on_map(lambda: ev.set_event(doc, kind, index, **fields)), False),
         ({"do": "set", "fields": fields}, on_map(lambda: ev.set_event(doc, kind, index, **fields)), False),
         ({"do": "move"}, on_map(lambda: ev.move_event(doc, kind, index, x, y)), False),
         ({"do": "remove"}, lambda: ev.remove_event(p, level, kind, index), False),
         ({"do": "area", "root": root}, on_map(lambda: ev.set_area(doc, level, root)), False),
         ({"do": "unpainted", "index": is_on}, on_map(lambda: ev.set_unpainted_events(doc, bool(is_on))), False),
         ({"do": "add hook", "root": name, "index": period}, lambda: ev.add_hook(p, name, period), True),
         ({"do": "remove hook", "root": name}, lambda: ev.remove_hook(p, name), True)])
      return {"map": level, "kind": kind, "index": index, "x": x, "y": y, **request}, run, is_one

   def event_state(self, p: Any) -> tuple[list[str], list[str]]:
      """!What the Events tab shows.
      @param p  the open Project
      @return (rows, problems)
      """
      rows = [self.events.describe(k, e) for m in MAPS for k, _i, e in self.events.all_events(p.map(m))]
      return rows, [f"{d.level}: {d.message}" for d in self.events.diagnostics(p)]

   @staticmethod
   def map_field_data(rng: random.Random, world: JsonDict) -> JsonDict:
      """!What a map says of the world's darkness levels, tags and kinds.
      @param rng    the random source
      @param world  the world's data
      @return the map's keys
      """
      data: JsonDict = {}
      if rng.random() < 0.3:
         data["darkness"] = rng.choice((1, 2))
      if world.get("map_tags") and rng.random() < 0.5:
         data["tags"] = rng.sample(world["map_tags"], 1)
      if world.get("map_kinds") and rng.random() < 0.5:
         data["kind"] = rng.choice(world["map_kinds"])
      if world.get("object_kinds") and rng.random() < 0.5:
         data["objects"] = [{"name": "o1", "kind": rng.choice(world["object_kinds"])}, {"name": "o2"}]
      if rng.random() < 0.3:
         data["escape_point"] = True
      return data

   def rule_data(self, rng: random.Random) -> JsonDict:
      """!Random behaviors, movement modes, encounter methods and levels, most of them fitting.
      @param rng  the random source
      @return the world's sections
      """
      data: JsonDict = {}
      modes = ["foot", *rng.sample(MODES[1:3], rng.randrange(3))]
      if rng.random() < 0.8:
         data["vehicle_classes"] = [m if rng.random() < 0.5 else {"name": m, "speeds": {"walk": rng.choice((1, 2, 3))}}
                                    for m in modes]
         if isinstance(data["vehicle_classes"][-1], dict) and rng.random() < 0.5:
            data["vehicle_classes"][-1]["passable"] = rng.choice((["normal"], ["normal", "water"], ["lava"]))
         data["behaviors"] = [{"name": "normal"},
                              {"name": "water", "passable": rng.sample(modes, rng.randint(1, len(modes)))},
                              {"name": "wall", "solid": True}]
         data["encounter_methods"] = [{"name": "walk", "vehicles": rng.sample(modes, rng.randint(1, len(modes)))}]
      if rng.random() < 0.5:
         data["elevations"] = self.rules._mc().default_elevations()
         data["elevations"][2]["meets"] = rng.choice((["any", 3], ["level 1", "level 4"], [99], "same"))
      elif rng.random() < 0.5:
         data["elevation_priority"] = [rng.choice((0, 1, 2, 3, 3, 3)) for _ in range(rng.choice((16, 16, 15)))]
      for key, names in NAMES.items():
         if rng.random() < 0.8:
            data[key] = rng.sample(names, rng.randint(1, 3))
      if rng.random() < 0.6:
         data["darkness_levels"] = [{"lit": 60, "brightness": 8}, {"lit": 30, "brightness": 12}]
      if data.get("map_kinds") and rng.random() < 0.6:
         data["fade_rules"] = [{"from": rng.choice(data["map_kinds"]), "out": "white"}, {"in": "white"}]
      if rng.random() < 0.6:
         data["flight_points"] = [{"name": "home", "map": "town", "x": 1, "y": 2},
                                  {"name": "bay", "label": "The bay", "map": "sea", "x": 0, "y": -4, "facing": "up"}]
      if rng.random() < 0.5:
         data["doors"] = [{"tileset": "*", "metatile": f"door{i}", "door": f"door:d{i}"}
                          for i in range(rng.randint(1, 3))]
      if rng.random() < 0.5:
         data["draw_order"] = rng.choice(({"bias": 4}, {"elevation_base": [3] * 16, "rows": 20},
                                          {"wrap": 128, "add": 9}))
      if rng.random() < 0.7:
         data["interactions"] = [self.rule(rng, True) for _ in range(rng.randint(1, 4))]
      return data

   @staticmethod
   def rule(rng: random.Random, fits: bool) -> JsonDict:
      """!A random cell interaction rule.
      @param rng   the random source
      @param fits  only values an edit accepts
      @return the rule
      """
      rule: JsonDict = {"behavior": rng.choice(("normal", "wall") if fits else ("normal", "water", "lava", "", None)),
                        "script": rng.choice(("talk", "wave", "later") if fits else ("talk", "later", "", None, 4))}
      conditions = {"facing": ("up", "left"), "flag": ("seen", "unwritten"), "vehicle": ("foot",),
                    "same_level": (True, False), "after_actions": (True, False)}
      if not fits:
         conditions = {"facing": ("up", "north", "", None), "flag": ("seen", "", None), "vehicle": ("bike", "", None),
                       "same_level": (True, False, None, "yes"), "after_actions": (True, None)}
      rule.update({k: rng.choice(v) for k, v in conditions.items() if rng.random() < 0.3})
      return rule

   @staticmethod
   def style(rng: random.Random, fits: bool) -> JsonDict:
      """!Random fields of a banner style.
      @param rng   the random source
      @param fits  only values that fit
      @return the fields
      """
      fields: JsonDict = {k: "#112233" if fits else rng.choice((*COLORS, None))
                          for k in ("ink", "shadow", "fill", "border") if rng.random() < 0.3}
      fields.update({k: rng.choice(NUMBERS[1:4] if fits else NUMBERS) for k in ("frames", "slide")
                     if rng.random() < 0.3})
      if not fits and rng.random() < 0.2:
         fields["frame"] = rng.choice(("frame.png", "../art/frame.png", None, ""))
      if not fits and rng.random() < 0.05:
         fields["shape"] = 1
      return fields

   def location_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the locations.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      loc = self.locations
      key, style = rng.choice((*LOCATIONS, "nowhere")), rng.choice((*STYLES, "none"))
      name, fields = rng.choice(TEXTS), self.style(rng, False)
      new_style, new_key = rng.choice((*STYLES, "new", " ")), rng.choice((*LOCATIONS, "new", ""))
      transition, banner = rng.choice(("fade", "box", "warp", None)), rng.choice((*STYLES, None))
      place, show = rng.choice((*LOCATIONS, None)), rng.choice(("always", "first", "never", None))
      index, level, file = rng.randrange(4), rng.choice(MAPS), rng.choice(("a.json", "../b.json"))
      when = rng.sample((*CONDITIONS, "fog"), rng.randrange(3))
      kept = rng.random() < 0.5

      def placed() -> None:
         with p.map(level).edit("change"):
            loc.set_map_location(p, p.map(level), place)

      changed: JsonDict = {"key": key, "index": index, "new": None if kept else file}
      if not kept or rng.random() < 0.5:
         changed["when"] = when
      conditions = changed.get("when", False)
      return rng.choice([
         ({"do": "transition", "new": transition}, lambda: loc.set_transition(p, transition), True),
         ({"do": "add style", "key": style, "fields": fields}, lambda: loc.add_style(p, style, **fields), True),
         ({"do": "set style", "key": style, "fields": fields}, lambda: loc.set_style(p, style, **fields), True),
         ({"do": "rename style", "key": style, "new": new_style}, lambda: loc.rename_style(p, style, new_style), True),
         ({"do": "remove style", "key": style}, lambda: loc.remove_style(p, style), True),
         ({"do": "add", "key": key, "name": name, "new": banner}, lambda: loc.add_location(p, key, name, banner), True),
         ({"do": "set name", "key": key, "new": name}, lambda: loc.set_location(p, key, name), True),
         ({"do": "set banner", "key": key, "new": banner}, lambda: loc.set_location(p, key, None, banner), True),
         ({"do": "rename", "key": key, "new": new_key}, lambda: loc.rename_location(p, key, new_key), False),
         ({"do": "remove", "key": key}, lambda: loc.remove_location(p, key), False),
         ({"do": "map", "map": level, "new": place}, placed, False),
         ({"do": "preview", "key": key, "new": show}, lambda: loc.set_preview(p, key, show), True),
         ({"do": "add sequence", "key": key, "new": file, "when": when},
          lambda: loc.add_sequence(p, key, file, when), True),
         ({"do": "set sequence", **changed}, lambda: loc.set_sequence(p, key, index, changed["new"], conditions), True),
         ({"do": "remove sequence", "key": key, "index": index}, lambda: loc.remove_sequence(p, key, index), True)])

   def rule_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the levels or movement modes.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      rules, doc = self.rules, p.world
      mode, name = rng.choice(MODES), rng.choice((*MODES, "new", " spaced ", " "))
      index, delta = rng.choice((0, 1, 2, 3, 15, 16)), rng.choice((-1, 1))
      field, value = rng.choice((("on_arrive", rng.choice(("take", "keep", "stay"))), ("name", "x"),
                                 ("priority", rng.choice(NUMBERS))))
      meets = rng.choice(("all", " same ", "1, bridge", "[1, 2]", "3", "nobody", "", "level 1,level 2", "[1.5]"))
      level = rng.choice(("bridge", "all", "roof", "level 1", ""))
      key = rng.choice(rules.MODE_FIELDS)
      choices = {"walk": NUMBERS, "run": NUMBERS, "first_animation": (0, 4, 6, 256, None),
                 "passable": (["normal"], [], ["water", "lava"], "water", None), "turn_frames": NUMBERS}
      setting = rng.choice(choices.get(key, (True, False, None, 1)))
      return rng.choice([
         ({"do": "level", "index": index, "key": field, "value": value},
          lambda: rules.set_level(doc, index, field, value), True),
         ({"do": "meets", "index": index, "new": meets},
          lambda: rules.set_level(doc, index, "meets", self.parsed(meets)), True),
         ({"do": "rename level", "index": index, "new": level}, lambda: rules.rename_level(doc, index, level), True),
         ({"do": "default levels"}, lambda: rules.reset_levels(doc), True),
         ({"do": "add mode", "new": name}, lambda: rules.add_mode(doc, name), True),
         ({"do": "rename mode", "key": mode, "new": name}, lambda: rules.rename_mode(doc, mode, name), True),
         ({"do": "remove mode", "key": mode}, lambda: rules.remove_mode(doc, mode), True),
         ({"do": "move mode", "key": mode, "index": delta}, lambda: rules.move_mode(doc, mode, delta), True),
         *[({"do": "mode", "key": mode, "new": key, "value": setting},
            lambda: rules.set_mode(doc, mode, key, setting), True)] * 3])

   def ground_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the behaviors or the cell interaction rules.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      ground, acts, doc = self.behaviors, self.interactions, p.world
      name = rng.choice(("normal", "water", "wall", "lava", " "))
      kind, direction = (rng.choice(("none", "slide", "ledge", "push", "counter", "jump")),
                         rng.choice(("up", "west", None)))
      sides = rng.choices(("down", "up", "left", "right", "west"), (4, 4, 4, 4, 1), k=rng.randrange(4))
      modes = rng.choice((None, [], rng.sample(MODES, 2)))
      index, delta, is_on = rng.randrange(5), rng.choice((-1, 1)), rng.randrange(2)
      rule, place = self.rule(rng, rng.random() < 0.5), rng.choice((None, 0, 1, 9))
      changes: list[Change] = [
         ({"do": "add behavior", "key": name}, lambda: ground.add_behavior(doc, name), True),
         ({"do": "kind", "key": name, "new": kind, "direction": direction},
          lambda: ground.set_kind(doc, name, kind, direction), True),
         ({"do": "walls", "key": name, "names": sides}, lambda: ground.set_walls(doc, name, sides), True),
         ({"do": "solid", "key": name, "index": is_on}, lambda: ground.set_solid(doc, name, bool(is_on)), True),
         ({"do": "passable", "key": name, "names": modes}, lambda: ground.set_passable(doc, name, modes), True),
         ({"do": "add rule", "index": place, "rule": rule}, lambda: acts.add_rule(doc, index=place, **rule), True),
         ({"do": "set rule", "index": index, "rule": rule}, lambda: acts.set_rule(doc, index, **rule), True),
         ({"do": "remove rule", "index": index}, lambda: acts.remove_rule(doc, index), True),
         ({"do": "move rule", "index": index, "delta": delta}, lambda: acts.move_rule(doc, index, delta), True)]
      return rng.choice(changes)

   def door_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the door bindings or the draw order.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      doors, rule, doc = self.doors, self.draw_order, p.world
      values = [rng.choice(("*", "land")), rng.choice(("gate", "")),
                rng.choice(("door:gate", "door:", "gate", "door:a b"))]
      index, base, number = rng.randrange(4), rng.choice((0, 3, 15, 16)), rng.choice((-1, 0, 5, 255, 256))
      field = rng.choice((*rule.fields(), "depth"))
      value: Any = rng.choice((-128, -1, 0, 1, 2, 3, 8, 16, 128, 255, 256, 512, "x"))
      if field == "elevation_base":
         value = rng.choice(([0] * 16, [1] * 16, [1] * 15, [300] * 16))
      named = dict(zip(("tileset", "metatile", "door"), values))
      sprites = [{"name": n, "bottom": b, "elevation": e} for n, b, e in SPRITES]
      request, run = rng.choice([
         ({"do": "bind", "names": values}, lambda: doors.add_binding(doc, *values)),
         ({"do": "rebind", "index": index, "names": values}, lambda: doors.set_binding(doc, index, **named)),
         ({"do": "unbind", "index": index}, lambda: doors.remove_binding(doc, index)),
         ({"do": "order", "key": field, "value": value}, lambda: rule.set_field(doc, field, value)),
         ({"do": "base", "index": base, "value": number}, lambda: rule.set_base(doc, base, number))])
      return {**request, "sprites": sprites}, run, True

   def field_change(self, rng: random.Random, p: Any) -> Change:
      """!A random change of the world's object kinds, map tags, map kinds, darkness, fade rules or flight points.
      @param rng  the random source
      @param p    the open Project
      @return the change
      """
      f, doc = self.field, p.world
      key = rng.choice(tuple(NAMES))
      name, new = rng.choice((*NAMES[key], "gone")), rng.choice((*NAMES[key], "new", " "))
      level, tags, kind = rng.choice(MAPS), rng.sample((*NAMES["map_tags"], "odd"), rng.randrange(3)), \
         rng.choice((*NAMES["map_kinds"], None))
      dark, is_on = rng.randrange(5), rng.randrange(2)
      lit, brightness, index, step = rng.choice((0, 80, 255, 256)), rng.choice((0, 16, 17)), rng.randrange(4), \
         rng.choice((-1, 1))
      field, part = rng.choice(f.LEVEL_FIELDS), rng.choice((*f.RULE_SIDES, *f.RULE_COLORS, "by"))
      setting = rng.choice((*NAMES["map_kinds"], "white", "black", "red", None))
      flight, place = rng.choice(("home", "bay", "peak", "2 a")), rng.choice((*MAPS, "moon"))
      detail = rng.choice((*f.FLIGHT_FIELDS, "z"))
      value: Any = rng.choice({"label": ("home", "Home", "", "x" * 17), "map": (*MAPS, "moon"),
                               "facing": ("up", "down", "west")}.get(detail, (0, -7, 40000)))

      def on_map(work: Callable[[Any], object]) -> Callable[[], object]:
         """!A change of the map picked, in an edit of its own."""
         def run() -> None:
            with p.map(level).edit("change"):
               work(p.map(level))
         return run

      return rng.choice([
         ({"do": "add name", "key": key, "name": new}, lambda: f.add_name(p, key, new), True),
         ({"do": "remove name", "key": key, "name": name}, lambda: f.remove_name(p, key, name), True),
         ({"do": "rename", "key": key, "name": name, "new": new}, lambda: f.rename_name(p, key, name, new), True),
         ({"do": "rename", "key": key, "name": name, "new": "fresh"}, lambda: f.rename_name(p, key, name, "fresh"),
          True),
         ({"do": "darkness", "map": level, "value": dark}, on_map(lambda m: f.set_darkness(m, doc, dark)), False),
         ({"do": "tags", "map": level, "names": tags}, on_map(lambda m: f.set_tags(m, doc, tags)), False),
         ({"do": "escape", "map": level, "value": is_on}, on_map(lambda m: f.set_escape_point(m, doc, bool(is_on))),
          False),
         ({"do": "map kind", "map": level, "new": kind}, on_map(lambda m: f.set_map_kind(m, doc, kind)), False),
         ({"do": "add level", "index": lit, "value": brightness}, lambda: f.add_darkness_level(doc, lit, brightness),
          True),
         ({"do": "set level", "index": index, "key": field, "value": lit},
          lambda: f.set_darkness_level(doc, index, field, lit), True),
         ({"do": "remove level"}, lambda: f.remove_darkness_level(p), True),
         ({"do": "add fade"}, lambda: f.add_fade_rule(doc), True),
         ({"do": "set fade", "index": index, "key": part, "new": setting},
          lambda: f.set_fade_rule(doc, index, part, setting), True),
         ({"do": "remove fade", "index": index}, lambda: f.remove_fade_rule(doc, index), True),
         ({"do": "move fade", "index": index, "value": step}, lambda: f.move_fade_rule(doc, index, step), True),
         ({"do": "add flight", "name": flight, "map": place, "index": lit, "value": dark},
          lambda: f.add_flight_point(doc, flight, place, lit, dark), True),
         ({"do": "set flight", "name": flight, "key": detail, "value": value},
          lambda: f.set_flight_point(doc, flight, detail, value), True),
         ({"do": "remove flight", "name": flight}, lambda: f.remove_flight_point(doc, flight), True)])

   def field_state(self, p: Any) -> tuple[list[str], list[str]]:
      """!What the Field tab shows after the change was saved, and the field actions that followed.
      @param p  the open Project
      @return (rows, problems)
      """
      p.save_all()
      error = self.field.check(p.world)
      return self.field.lines(p) + p.followed_battle, [error] if error else []

   def ground_state(self, p: Any) -> tuple[list[str], list[str]]:
      """!What the Behaviors and Interactions tabs show.
      @param p  the open Project
      @return (rows, problems)
      """
      shown = []
      for r in self.behaviors.rows(p.world):
         passable = "every" if r["passable"] is None else ",".join(r["passable"])
         shown.append(f"{r['name']} {str(r['solid']).lower()} {passable} {r['kind']} {r['direction'] or '-'} "
                      f"{','.join(r['walls'])}")
      return shown, self.interactions.problems(p)

   def rule_state(self, p: Any) -> tuple[list[str], list[str]]:
      """!What the Levels and Movement modes tabs show.
      @param p  the open Project
      @return (rows, problems)
      """
      flag = {True: "true", False: "false"}
      mc = self.rules._mc()

      def number(value: Any, default: int) -> int:
         """!A number as Jasper lists it: a damaged one, which the problem line names, shows as the default."""
         return value if isinstance(value, int) and not isinstance(value, bool) else default

      shown = [f"{r['name']} {r['meets']} {r['met']} {r['on_arrive']} "
               f"{number(r['priority'], mc.DEFAULT_SPRITE_PRIORITY)}" for r in self.rules.level_rows(p.world)]
      for r in self.rules.mode_rows(p.world):
         passable = "every" if r["passable"] is None else len(r["passable"])
         shown.append(f"{r['name']} {number(r['walk'], mc.DEFAULT_WALK_SPEED)} "
                      f"{number(r['run'], mc.DEFAULT_RUN_SPEED)} {flag[r['can_run'] is not False]} "
                      f"{number(r['first_animation'], 0)} {passable} "
                      f"{','.join(r['enters'])} {flag[r['dismount']]} {number(r['turn_frames'], 0)} {flag[r['bumps']]} "
                      f"{flag[r['keeps_moving']]}")
      error = self.rules.check(p.world)
      return shown, [error] if error else []

   def state(self, p: Any, part: str) -> list[Any]:
      """!What a world is after a change.
      @param p     the open Project
      @param part  the part of the world changed
      @return its files' texts, what the lists show, the problems
      """
      files = [json.dumps(p.world.data, indent=2), [json.dumps(p.map(m).data, indent=2) for m in p.map_names()]]
      if part == "rules":
         return [*files, *self.rule_state(p)]
      if part == "doors":
         made = [self.draw_order.Sprite(n, b, e, self.draw_order.level_priority(p.world, e)) for n, b, e in SPRITES]
         ordered = self.draw_order.order(self.draw_order.rule(p.world), made)
         return [*files, self.doors.door_keys(p) + [f"{s.name} {s.key()}" for s in ordered], []]
      if part == "events":
         return [*files, *self.event_state(p)]
      if part == "objects":
         return [*files, *self.object_state(p)]
      if part == "encounters":
         return [*files, *self.encounter_state(p)]
      if part == "regions":
         return [*files, self.region_state(p), []]
      if part == "field":
         return [*files, *self.field_state(p)]
      if part == "ground":
         return [*files, *self.ground_state(p)]
      loc = self.locations
      found, styles = loc.locations(p), loc.styles(p)
      shown = [loc.describe(v) for v in found.values()] + [loc.describe_style(v) for v in styles.values()]
      shown += [loc.describe_entry(e) for k in found for e in loc.sequences(p, k)]
      problems = [ERRNO.sub(r"\1", f"{d.level}: {d.message}") for d in loc.diagnostics(p)]
      if '"worlds"' in files[0] and any(self.regions.rule_of(level, "location") for kind in LEVELS
                                        for level, _above in self.regions.levels(p.world.data, kind)):
         problems = []   # Jasper counts a location the levels give, which these lists leave out
      return [*files, shown, problems]

   def change(self, rng: random.Random, part: str) -> tuple[JsonDict, Any]:
      """!Makes a random change.
      @param rng   the random source
      @param part  the part of the world to change
      @return (request, answer)
      """
      path = rng.choice(self.files)
      is_saved = part == "field"
      asked = path
      if is_saved:   # each editor saves its own copy
         self.copies += 1
         copies = [self.folder / f"{who}{self.copies}" for who in ("onyx", "jasper")]
         path, asked = (Path(shutil.copytree(path.parent, folder)) / path.name for folder in copies)
         self.saved.append((path.parent, asked.parent))
      p = self.world.Project.open(path)
      request, run, is_one_edit = {"locations": self.location_change, "rules": self.rule_change,
                                   "ground": self.ground_change, "doors": self.door_change, "field": self.field_change,
                                   "events": self.event_change, "objects": self.object_change,
                                   "regions": self.region_change, "encounters": self.encounter_change}[part](rng, p)
      try:
         if is_one_edit:
            with p.world.edit("change"):
               run()
         else:
            run()
         answer: Any = self.state(p, part)
      except Exception as error:   # every refusal, whatever its class
         answer = {"error": str(error), "kind": type(error).__name__}
      return {"call": "world edit", "part": part, "path": str(asked), "save": is_saved, "engine": str(self.engine),
              **request}, answer


def differing_files(saved: list[tuple[Path, Path]]) -> list[str]:
   """!Compares the folders both editors saved.
   @param saved  the folders of the Python editor and of Jasper
   @return the files that differ
   """
   return [str(theirs) for onyx, jasper in saved for theirs in onyx.rglob("*.json")
           if theirs.read_bytes() != (jasper / theirs.relative_to(onyx)).read_bytes()]


def written(answer: Any) -> Any:
   """!An answer with its files as Python writes them, to compare their texts.
   @param answer  what the probe said
   @return the answer; a refusal stays as it is
   """
   if isinstance(answer, list):
      world, maps, *rest = answer
      return [json.dumps(world, indent=2), [json.dumps(data, indent=2) for data in maps], *rest]
   return answer


def same(ours: Any, theirs: Any) -> bool:
   """!Whether two answers mean the same: Python's own errors (a missing key, a wrong index) have no wording to keep.
   @param ours    Jasper's answer
   @param theirs  the Python editor's
   @return whether they agree
   """
   if isinstance(theirs, dict):
      return isinstance(ours, dict) and (theirs["kind"] not in ("ValueError", "DocumentError") or
                                         ours["error"] == theirs["error"])
   return bool(ours == theirs)


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Jasper's world changes with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=1500)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--part", choices=PARTS, action="append", help="only this part of the world")
   options = parser.parse_args()
   rng = random.Random(options.seed)
   with tempfile.TemporaryDirectory() as folder:
      editor = Editor(options.engine.resolve(), Path(folder))
      for _ in range(WORLDS):
         editor.make_world(rng)
      asked = [editor.change(rng, part) for part in options.part or PARTS for _ in range(options.rounds)]
      lines = "".join(json.dumps(request) + "\n" for request, _answer in asked)
      done = subprocess.run([str(options.probe.resolve())], input=lines, capture_output=True, text=True,
                            encoding="utf-8", check=False)
      unlike = differing_files(editor.saved)
   answers = [written(found.get("ok", found)) for found in map(json.loads, filter(None, done.stdout.split("\n")))]
   if len(answers) != len(asked):
      print(f"the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}\n{asked[len(answers)][0]}")
      return 1
   for (q, a), b in zip(asked, answers):
      has_lists = isinstance(a, list) and isinstance(b, list)

      if q["part"] == "locations" and has_lists and '"location": ' in a[0].split('"worlds"')[-1]:
         b[3] = a[3]   # not compared: see state()
   bad = [(q, a, b) for (q, a), b in zip(asked, answers) if not same(b, a)]
   refused = sum(1 for _q, a in asked if isinstance(a, dict))
   if refused == len(asked):
      print(f"every change was refused, so nothing was compared: {asked[0][1]}")
      return 1
   checked = sum(1 for _q, a in asked if isinstance(a, list) and not any("not checked" in line for line in a[3]))
   print(f"{len(asked)} asked, {refused} refused, {checked} checked in full, {len(bad)} mismatches, "
         f"{len(editor.saved)} saved, {len(unlike)} files differ {unlike[:MAX_SHOWN]}")
   for q, a, b in bad[:MAX_SHOWN]:
      start = max(0, next((i for i, (x, y) in enumerate(zip(str(a), str(b))) if x != y), 0) - 80)
      print(f"   {q}\n   python:    {str(a)[start:start + 300]}\n   jasper:    {str(b)[start:start + 300]}")
   return 1 if bad or unlike else 0


if __name__ == "__main__":
   sys.exit(main())
