#!/usr/bin/env python3
"""!Compares the native world compiler with the engine's (map_compiler.compile_world()) on whole worlds: the ones of
the engine checkout, and copies of them with random damage in the world file, a map or a tileset.

   python3 compare_worlds.py --engine ENGINE --native PROGRAM [--rounds N] [--only WORD] [--seed N]
"""
from __future__ import annotations

import argparse
import collections
import copy
import json
import random
import re
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

## Worlds one run of the program compiles.
BATCH = 40
## Differences printed.
SHOWN = 12
## Longest text of a difference printed.
WIDTH = 400
## Longest text of a refusal counted.
MESSAGE_WIDTH = 110
## Values a damaged world gets in place of its own.
VALUES = [None, True, False, -1, 0, 1, 2, 3, 5, 7, 16, 255, 256, 300, 40000, 99999, 1.5, "", "x", "a b", "down", "all",
          "none", "door:A", "sprite:A", "30m", "Name", "../x.json", "/x", [], {}, [1], [0, 0], ["x"], ["foot"],
          ["up", "left"], {"replace": []}, {"replace": ["x"]}, {"x": 1}]
## Whole parts a world, map or level may get.
PARTS: dict[str, list[Any]] = {
   "advanced": [{
      "duplicate_display_names": True
   }, {
      "duplicate_display_names": 1
   }, {
      "x": 1
   }, 5],
   "clock": [{}, {
      "periods": [6, 12, 18]
   }, {
      "periods": [6, 6]
   }, {
      "start": {
         "hour": 3
      }
   }, {
      "wait": {
         "cooldown": "5h"
      }
   }, {
      "wait": {
         "cooldown": "5x"
      }
   }, {
      "wait": {
         "cooldown": 7
      }
   }, {
      "seasons": {
         "names": ["a", "b"],
         "mode": "calendar_month"
      }
   }, {
      "seasons": {
         "names": []
      }
   }],
   "plots": [{
      "types": [{
         "id": "soil",
         "stages": 4
      }]
   }, {
      "types": [{
         "id": "soil",
         "stages": 4,
         "water": True,
         "sprite": "sprite:SOIL"
      }],
      "crops": [{
         "id": "a",
         "item": 3,
         "type": "soil",
         "stage_hours": 5,
         "yield": [2, 1],
         "sprite": "sprite:A"
      }]
   }, {
      "types": [{
         "id": "soil",
         "stages": 9
      }]
   }, {
      "types": []
   }, {
      "storage": "x"
   }],
   "draw_order": [{}, {
      "wrap": 100
   }, {
      "row_pixels": 32,
      "bias": -8
   }, {
      "elevation_base": [1] * 16
   }],
   "elevation_priority": [[2] * 16, [2] * 15, [4] * 16],
   "elevations": [[{
      "name": f"l{i}",
      "meets": [0, f"l{15 - i}"],
      "priority": i % 4
   } for i in range(16)], [{
      "name": "a"
   }] * 16],
   "vehicle_classes": [["foot", "bike"],
                       [{
                          "name": "foot",
                          "speeds": {
                             "walk": 2,
                             "run": 4
                          }
                       }, {
                          "name": "surf",
                          "passable": ["normal"],
                          "dismount": True,
                          "first_animation": 12
                       }], ["foot", "foot"]],
   "map_kinds": [["town", "cave"]],
   "fade_rules": [[{
      "from": "town",
      "out": "white"
   }], [{
      "from": "nowhere"
   }], [{}]],
   "flight_points": [[{
      "name": "home",
      "map": "a",
      "x": 1,
      "y": 1
   }]],
   "step_hooks": [[{
      "name": "a",
      "period": 4
   }, {
      "name": "b",
      "period": 4
   }], [{
      "name": "a",
      "period": 3
   }]],
   "map_groups": [[{
      "name": "g",
      "maps": [],
      "groups": [{
         "name": "h"
      }]
   }]],
   "object_kinds": [["bush", "rock"]],
   "spotters": [{
      "positions": 2
   }, {
      "positions": 4,
      "script": "x"
   }],
   "doors": [[{
      "tileset": "*",
      "metatile": "door",
      "door": "door:WOOD"
   }]],
   "flight_menu": ["region", "x"],
   "rule_modules": [["rain", "wind"], {
      "replace": ["sun"]
   }, ["1"]],
   "transition": ["wipe_h", "x"],
   "object_view": [[8, 8, 6, 6], [0, 0, 0, 0]],
   "unpainted_events": [True],
   "stacked_objects": [True],
   "encounter_methods": [[{
      "name": "walk"
   }, {
      "name": "lure",
      "trigger": "script"
   }], [{
      "name": "a",
      "vehicles": ["foot", "foot"]
   }], [{
      "name": "a",
      "trigger": "script",
      "vehicles": []
   }], [], [{
      "name": "a"
   }] * 2],
   "encounter_conditions": [["night", "rain"], ["a", "a"], [""], [f"c{i}" for i in range(33)]],
   "banner_styles": [{
      "box": {}
   }, {
      "box": {
         "ink": "#12345",
         "frames": 0
      }
   }, {
      "box": {
         "frame": "x.png",
         "slide": 3
      }
   }],
   "locations": [{
      "a": {
         "name": "Here"
      },
      "b": {
         "name": "Here"
      }
   }, {
      "a": {
         "name": "N" * 29
      }
   }, {
      "a": {
         "name": "{player}",
         "preview": {
            "sequences": [{
               "sequence": "x.json",
               "when": "night"
            }]
         }
      }
   }, {
      "a": {
         "name": "\U0001f600"
      }
   }],
   "levels": [[5, 3], [3, 5], 0, 101],
   "rate": ["1/70000", "12.5%", [3, 2], [1, 0], 0.3333, 1.25, "100/3%", " 1 / 3 "],
   "modifiers": [[{
      "when": "night",
      "multiply": 2.5
   }], [{
      "when": "night",
      "multiply": "1/3"
   }] * 9, [{
      "when": "rain",
      "multiply": 127.999
   }], [{
      "when": "rain",
      "multiply": 127
   }] * 8],
   "requires": [["night"], ["night", "rain"], ["x"]],
   "excludes": [["night"], "night"],
}
## Keys of the lists of numbers a map is mostly made of: damage there is rarely interesting.
BULK = {"cells", "layers", "metatiles", "shapes", "tiles"}


def engine_dump(mc: Any, world: dict[str, Any]) -> Any:
   """!The engine's compiled world with the native dump's names and orders.
   @param mc     the map_compiler module
   @param world  compile_world()'s result
   @return JSON data
   """
   def fade(rule: Any) -> Any:
      return [rule["from"], rule["to"], rule["white_out"], rule["white_in"], rule["text"]]

   def level(lv: Any) -> Any:
      return [lv.name, lv.parent.index if lv.parent is not None else 0, lv.maps, lv.shown, list(lv.rules)]

   maps = {}
   for mp in world["maps"]:
      maps[mp["name"]] = {"key": mp["key"], "dictionary": list(mp["dictionary"]), "flags": mp["flags"],
                          "darkness": mp["darkness"], "tags": mp["tags"], "kind": mp["kind"],
                          "object_view": list(mp["object_view"])}
   ev = world["events"]
   none = world["draw_order"] is None
   d = world["draw_order"]
   clock, plots, sp, tree = world["clock"], world["plots"], world["spotters"], world["tree"]
   motion = ("movement", "range", "route", "movement_arg", "movement_flags")
   return {
      "vehicles": [[v["name"], v["walk"], v["run"], v["can_run"], v["first_animation"], v["passable"], v["dismount"],
                    v["turn_frames"], v["bumps"], v["keeps_moving"]] for v in world["vehicles"]],
      "behaviors": [[m, k, w, n, s] for (m, k, w, n), s in zip(world["behaviors"], world["behavior_walls"])],
      "elevations": [[m, bool(f), p, n] for m, f, p, n in world["elevations"]],
      "darkness": [[lv["lit"], lv["brightness"]] for lv in world["darkness_levels"]],
      "maps": maps,
      "tilesets": list(world["tilesets"]),
      "start": list(world["start"]),
      "events": {n: events(e) for n, e in ev["events"].items()},
      "hooks": [list(h) if not isinstance(h, dict) else list(h.values()) for h in ev["hooks"]],
      "objects": {n: {
         "objects": [[o["name"], o["sprite_ref"], o["sprite"], o["x"], o["y"], o["elevation"], o["script"], o["flag"],
                      o["until"], o["sight"], o["pair"], o["kind"], o["page_first"], o["page_count"], o["self_base"],
                      o["facing"], [o[k] for k in motion], o["trigger"], o["motion"], o["options"]]
                     for o in x["objects"]],
         "pages": [[p["fields"], p["flag"], p["var"], p["value"], p["cond"], p["self_mask"], p["sprite"], p["script"],
                    [p[k] for k in motion], p["facing"], p["trigger"], p["motion"], p["options"]]
                   for p in x["pages"]],
         "routes": [list(r) for r in x["routes"]]} for n, x in ev["objects"].items()},
      "self_bits": ev["self_bits"],
      "draw_order": None if none else [d["base"], d["bias"], d["mask"], d["row_shift"], d["rows"], d["row_step"],
                                       d["add"]],
      "doors": {n: [list(b) for b in bs] for n, bs in world["doors"].items()},
      "interactions": [[r["script"], r["flag"], r["behavior"], r["facing"], r["vehicle"], r["flags"]]
                       for r in world["interactions"]],
      "spotters": None if sp is None else [sp["script"], sp["positions"], sp["order"]],
      "clock": None if clock is None else [clock["periods"], clock["start_hour"], clock["start_weekday"],
                                           clock["cooldown"], clock["max_wait"], clock["seasons"], clock["mode"],
                                           clock["length_days"]],
      "plots": None if plots is None else [
         plots["engine"],
         [[t["stages"], bool(t["water"]), t["ripe_hours"], t["regrow"], bool(t["replant"]), t["sprite"]]
          for t in plots["types"]],
         [[c["item"], c["type"], c["stage_hours"], c["yield_min"], c["yield_max"], c["sprite"]]
          for c in plots["crops"]],
         [[p["map"], p["local"], p["type"], p["start"]] for p in plots["places"]], plots["place_names"],
         plots["crop_ids"]],
      "override_sets": [[s["name"], s["map"], s["persist"], s["id"], s["value"], len(s["cells"])]
                        for s in world["override_sets"]],
      "fade_rules": [fade(r) for r in world["fade_rules"]],
      "tree": None if tree is None else [
         [level(x) for x in tree.worlds], [level(x) for x in tree.regions], [level(x) for x in tree.subregions],
         tree.modules, world["tree_modules"], world["tree_flights"],
         {n: [fade(r) for r in rs] for n, rs in world["tree_fades"].items()}],
      "encounters": encounters(world["encounters"]),
      "locations": locations(world["locations"]),
   }


def encounters(e: dict[str, Any]) -> Any:
   """!A world's encounters in the native dump's form.
   @param e  compile_encounters()'s result
   @return JSON data
   """
   return {"methods": [[m["name"], m["trigger"], m["vehicles"]] for m in e["methods"]], "conditions": e["conditions"],
           "tables": [[n, m, [[*x[:-1], [list(c) for c in x[-1]]] for x in entries]] for n, m, entries in e["tables"]],
           "uses": {n: [list(r) for r in refs] for n, refs in e["refs"].items()}, "species": e["species"],
           "shared": e["shared"]}


def locations(found: dict[str, Any]) -> Any:
   """!A world's locations in the native dump's form.
   @param found  compile_locations()'s result
   @return JSON data
   """
   return {"styles": [[s["name"], s["tiles"], s["palette"], s["frames"], s["slide"]] for s in found["styles"]],
           "locations": [[x["name"], list(x["codes"]), x["banner"], x["rule"], x["first"], x["count"]]
                         for x in found["locations"]],
           "previews": [[p["mask"], p["inc"]] for p in found["previews"]],
           "of_maps": found["map_location"], "transition": found["default_transition"]}


def keep_sequences(mc: Any) -> None:
   """!Makes the engine's location compiler keep its previews' compiled sequences in place of their C++ text.
   @param mc  the map_compiler module
   @return None
   """
   def record(compiler: Any, _symbol: str) -> Any:
      class Kept:
         """!Stands for the text."""

         def splitlines(self) -> list[Any]:
            return []

      texts.append({"id": compiler.id, "cmds": [list(c) for c in compiler.cmds], "tracks": list(compiler.tracks)})
      return Kept()

   texts: list[Any] = []
   mc.lc.seqc.Compiler.emit_inc = record
   compiled = mc.lc.compile_locations

   def compile_locations(*args: Any, **named: Any) -> Any:
      texts.clear()
      found = compiled(*args, **named)
      for preview, text in zip(found["previews"], texts):
         preview["inc"] = text
      return found

   mc.lc.compile_locations = compile_locations


def events(e: dict[str, Any]) -> Any:
   """!A map's events in the native dump's form.
   @param e  compile_events()'s entry
   @return JSON data
   """
   warps = zip(e["warps"], e["transitions"], e["numbers"], e["origins"])
   return {"area": e["area"], "events": [list(x) for x in e["events"]],
           "warps": [[*to, transition, number, *at] for to, transition, number, at in warps],
           "ranges": [[chunk, first, count] for chunk, (first, count) in e["ranges"].items()],
           "doors": [list(x) for x in e["doors"]]}


def spots(data: Any, at: list[Any], out: list[list[Any]]) -> None:
   """!The paths to every value worth damaging.
   @param data  a manifest
   @param at    the path so far
   @param out   the paths found
   @return None
   """
   items = data.items() if isinstance(data, dict) else enumerate(data) if isinstance(data, list) else []
   for key, value in items:
      path = at + [key]
      out.append(path)
      if key in BULK and at and at[-1] != "worlds":
         continue
      spots(value, path, out)


def damaged(data: Any, chance: random.Random, texts: list[Any]) -> tuple[Any, str]:
   """!A copy with one thing changed.
   @param data    a manifest
   @param chance  the random numbers
   @param texts   values other files hold
   @return the copy, and what was changed
   """
   out = copy.deepcopy(data)
   paths: list[list[Any]] = []
   spots(out, [], paths)
   if not paths or chance.random() < 0.25:
      key = chance.choice(list(PARTS))
      inside = [p for p in paths if p[-1] == key]
      parent = out
      for step in chance.choice(inside)[:-1] if inside else []:
         parent = parent[step]
      parent[key] = copy.deepcopy(chance.choice(PARTS[key]))
      return out, f"{key} = {json.dumps(parent[key])[:80]}"
   path = chance.choice(paths)
   parent = out
   for key in path[:-1]:
      parent = parent[key]
   last = path[-1]
   how = chance.randrange(6)
   if how == 0:
      del parent[last]
      return out, f"without {path}"
   if how == 1 and isinstance(parent, list):
      parent.append(copy.deepcopy(parent[last]))
      return out, f"{path} twice"
   if how == 2 and isinstance(parent[last], dict):
      key = chance.choice(
         ["zz", "name", "script", "flag", "transition", "label", "trigger", "value", "var", "movement"])
      parent[last][key] = chance.choice(VALUES)
      return out, f"{path} + {key} = {parent[last][key]!r}"
   if how == 3:
      other = chance.choice(paths)
      value = data
      for key in other:
         value = value[key]
      parent[last] = copy.deepcopy(value)
      return out, f"{path} = {other}"
   parent[last] = copy.deepcopy(chance.choice(VALUES + texts))
   return out, f"{path} = {parent[last]!r}"


def differences(ours: Any, theirs: Any, at: str = "") -> list[str]:
   """!Where two dumps differ.
   @param ours    the native one
   @param theirs  the engine's
   @param at      the path so far
   @return lines
   """
   if isinstance(ours, dict) and isinstance(theirs, dict):
      out = []
      for key in list(theirs):
         if key not in ours:
            out.append(f"{at}.{key}: missing")
         else:
            out += differences(ours[key], theirs[key], f"{at}.{key}")
      return out
   if isinstance(ours, list) and isinstance(theirs, list) and len(ours) == len(theirs):
      return [line for i, (a, b) in enumerate(zip(ours, theirs)) for line in differences(a, b, f"{at}[{i}]")]
   if ours == theirs and isinstance(ours, bool) == isinstance(theirs, bool):
      return []
   return [f"{at}:\n      native: {str(ours)[:WIDTH]}\n      engine: {str(theirs)[:WIDTH]}"]


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser()
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--toolkit", help="not needed; the other comparisons take it")
   parser.add_argument("--rounds", type=int, default=400)
   parser.add_argument("--only", default="")
   parser.add_argument("--files", default="", help="damages only files with this word in their path")
   parser.add_argument("--seed", type=int, default=3)
   parser.add_argument("--messages", type=int, default=0, help="shows the most frequent refusals")
   options = parser.parse_args()
   sys.dont_write_bytecode = True
   sys.path.insert(0, str(options.engine / "tools"))
   import map_compiler as mc
   keep_sequences(mc)

   chance = random.Random(options.seed)
   found = [p for p in sorted(options.engine.rglob("*.json"))
            if p.stat().st_size < 1 << 22 and options.only in str(p) and '"capsule.world/1"' in p.read_text("utf-8")]
   cases: list[tuple[str, Path]] = [(str(p.relative_to(options.engine)), p) for p in found]
   with tempfile.TemporaryDirectory() as folder:
      for i in range(options.rounds):
         source = chance.choice(found)
         root = Path(folder) / str(i)
         place = root / source.parent.relative_to(options.engine)
         world_files = [source.parent] + [
            f.parent for path in re.findall(r'"(\.\./[^"]*json)"', source.read_text("utf-8"))
            if (f := (source.parent / path).resolve()).is_file()
         ]
         for needed in world_files + [options.engine / "samples" / "starter"]:
            shutil.copytree(needed, root / needed.relative_to(options.engine), dirs_exist_ok=True,
                            ignore=shutil.ignore_patterns("*.wav", "*.cpp", "*.ogg"))
         world = json.loads(source.read_text("utf-8"))
         files = [source.name] * 3 + [f for k in ("maps", "maps", "tilesets") for f in (world.get(k) or {}).values()]
         files += [f for f in map(world.get, ("scripts", "encounter_tables", "encounter_tables", "battle")) if f]
         files += [str(p.relative_to(place)) for name in ("encounters", "sequences")
                   for p in place.glob(f"{name}/*.json")] * 2
         files = [f for f in files if (place / f).resolve().is_relative_to(place)]
         wanted = [f for f in files if options.files in f]
         name = chance.choice(wanted or files)
         data = json.loads((place / name).read_text("utf-8"))
         texts = list(world.get("maps") or {}) + [b.get("name") for b in world.get("behaviors", [])]
         changed, what = damaged(data, chance, texts)
         (place / name).write_text(json.dumps(changed), "utf-8")
         cases.append((f"{source.parent.name} {name}: {what}", place / source.name))
      return compare(mc, cases, options)


def compare(mc: Any, cases: list[tuple[str, Path]], options: argparse.Namespace) -> int:
   """!Compiles every case with both.
   @param mc       the map_compiler module
   @param cases    (what, world file)
   @param options  the command line
   @return 1 when something differs
   """
   different, crashes, errors = 0, 0, 0
   told: collections.Counter[str] = collections.Counter()
   for start in range(0, len(cases), BATCH):
      batch = cases[start:start + BATCH]
      run = subprocess.run([options.native, "developer", "world"] + [str(p) for _what, p in batch],
                           capture_output=True, text=True, env={"CAPSULE_ENGINE": str(options.engine)})
      lines = run.stdout.splitlines()
      if len(lines) != len(batch):
         print(run.stderr[-WIDTH * 4:])
         print("stopped at:", batch[len(lines)][0] if len(lines) < len(batch) else "?")
         return 1
      for (what, path), line in zip(batch, lines):
         ours = json.loads(line)
         try:
            theirs: Any = json.loads(json.dumps(engine_dump(mc, mc.compile_world(path))))
         except mc.ManifestError as e:
            theirs = str(e)
            errors += 1
            told[re.sub(r"/\S*/|'[^']*'|\d+", "_", theirs)[:MESSAGE_WIDTH]] += 1
         except Exception as e:   # the engine's compiler stops with a traceback
            crashes += 1
            if not isinstance(ours, str):
               different += 1
               print(f"{what}\n   engine: {type(e).__name__}: {e}\n   native: compiles")
            continue
         found = differences(ours, theirs)
         if found:
            different += 1
            if different <= SHOWN:
               print(what)
               for text in found[:3]:
                  print("   " + text)
   if options.messages:
      print("\n".join(f"{count:5} {text}" for text, count in told.most_common(options.messages)))
   print(f"{len(cases)} worlds, {errors} refused, {crashes} the engine crashes on, {different} differ")
   return 1 if different else 0


if __name__ == "__main__":
   sys.exit(main())
