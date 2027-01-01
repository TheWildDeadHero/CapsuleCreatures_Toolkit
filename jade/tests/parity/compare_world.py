#!/usr/bin/env python3
"""!Compares Jade's world compilers with the engine's tools/map_compiler.py and the tools it calls (see parity.py for
how to run it): every sample world of the engine, worlds with rules added, and worlds damaged at random."""
from __future__ import annotations

import copy
import json
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

import parity

## A parsed JSON object.
JsonDict = dict[str, Any]
## Sample worlds of the engine.
WORLDS = ("apps/sandbox_bestiary/data", "apps/sandbox_map/data", "apps/sandbox_screen/data", "tests/data/field",
          "tests/data/field_options", "tests/data/world_tree", "tests/data/bestiary", "tests/data/cell_interactions",
          "tests/data/doors_overrides", "tests/data/maps", "tests/data/map_view")
## Damaged worlds per sample and round.
DAMAGED = 25
## Parts of a world and of a map damage aims at; the rest of a world is covered by damage anywhere.
WORLD_PARTS = ("vehicle_classes", "behaviors", "elevations", "start", "map_groups", "encounter_methods",
               "encounter_conditions", "step_hooks", "banner_styles", "locations", "object_kinds", "map_tags",
               "flight_points", "darkness_levels", "draw_order", "doors", "interactions", "spotters", "clock", "plots",
               "map_kinds", "fade_rules", "worlds")
MAP_PARTS = ("events", "objects", "override_sets", "darkness", "tags", "object_view", "encounters", "location", "area",
             "border", "kind")
## Values of an encounter rate and of a weight's factor.
NUMBERS = (None, True, 0, 1, 2, -1, 0.1, 0.3333333333, 1 / 7, 1e-9, 1.5, 127.999, 128, 1e300, "1/10", " 3 / 4 ", "5/0",
           "12.5%", "0.001%", "100%", "150%", "x", "", "65536/65537", [1, 8], [1, 0], [9,
                                                                                       8], [1], {}, 0.7071067811865476,
           "99999/100000", 2.0)
## Clocks right and wrong.
CLOCKS: tuple[Any, ...] = (
   {}, {"periods": [4, 10, 18, 20], "start": {"hour": 9, "weekday": 6}}, {"wait": {"cooldown": "2h"}},
   {"wait": {"cooldown": 90, "max_hours_per_use": 167}}, {"seasons": {"names": ["a", "b"], "mode": "calendar_month"}},
   {"wait": {"cooldown": "2x"}}, {"wait": {"cooldown": "99999d"}}, {"wait": {"cooldown": "h"}},
   {"wait": {"cooldown": "99999999999999999999999d"}}, {"periods": [5, 4]}, {"periods": [24]}, {"periods": []},
   {"seasons": {"names": ["a", "a"]}}, {"seasons": {"mode": "x"}}, {"start": {"minute": 3}}, None, [], 3)


def plain_level(level: Any) -> list[Any]:
   """!A level of the worlds tree as Jade's probe gives it."""
   return [level.kind, level.name, level.index, level.parent.name if level.parent else None, level.maps, level.shown,
           list(level.rules)]


def plain_fade(rule: JsonDict) -> list[Any]:
   """!A fade rule as Jade's probe gives it."""
   return [rule["from"], rule["to"], bool(rule["white_out"]), bool(rule["white_in"]), rule["text"]]


def plain_movement(entry: JsonDict) -> list[Any]:
   """!A movement as Jade's probe gives it."""
   return [entry[k] for k in ("movement", "range", "route", "movement_arg", "movement_flags")]


def plain_events(e: JsonDict) -> list[Any]:
   """!A map's events as Jade's probe gives them."""
   warps = [[*w, t, n, *o] for w, t, n, o in
            zip(e["warps"], e["transitions"], e["numbers"], e["origins"], strict=True)]
   return [e["area"], e["events"], warps, sorted([k, *v] for k, v in e["ranges"].items()), e["doors"]]


def plain_objects(m: JsonDict) -> list[Any]:
   """!A map's objects as Jade's probe gives them."""
   objects = [[o["name"], o["x"], o["y"], o["sprite_ref"], o["sprite"], o["elevation"], o["facing"], plain_movement(o),
               *(o[k] for k in ("motion", "options", "trigger", "script", "flag", "kind", "sight", "until", "pair",
                                "page_first", "page_count"))] for o in m["objects"]]
   pages = [[*(p[k] for k in ("fields", "flag", "var", "value", "cond", "self_mask", "sprite", "script")),
             plain_movement(p), *(p[k] for k in ("facing", "trigger", "motion", "options"))] for p in m["pages"]]
   return [objects, pages, [list(r) for r in m["routes"]]]


def plain_plots(plots: JsonDict | None) -> list[Any] | None:
   """!The plots as Jade's probe gives them."""
   if plots is None:
      return None
   return [plots["engine"],
           [[t["stages"], bool(t["water"]), t["ripe_hours"], t["regrow"], bool(t["replant"]), t["sprite"]]
            for t in plots["types"]],
           [[c[k] for k in ("item", "type", "stage_hours", "yield_min", "yield_max", "sprite")]
            for c in plots["crops"]],
           [[p["map"], p["local"], p["type"], p["start"], n]
            for p, n in zip(plots["places"], plots["place_names"], strict=True)], plots["crop_ids"]]


def plain(w: JsonDict) -> JsonDict:
   """!A compiled world as Jade's probe gives it.
   @param w  compile_world()'s result
   @return JSON values
   """
   tree, places, clock, order = w["tree"], w["locations"], w["clock"], w["draw_order"]
   names = w["events"]["names"]
   flags = getattr(names, "flags", None) or {}
   return {
      "vehicles": [[v[k] for k in ("name", "walk", "run", "can_run", "first_animation")] for v in w["vehicles"]],
      "behaviors": [[m, k, d, side, n] for (m, k, d, n), side in zip(w["behaviors"], w["behavior_walls"], strict=True)],
      "elevations": [[m, bool(k), p, n] for m, k, p, n in w["elevations"]],
      "darkness": [[d["lit"], d["brightness"]] for d in w["darkness_levels"]],
      "tilesets": list(w["tilesets"]),
      "maps": [[m[k] for k in ("name", "key", "flags", "darkness", "tags")] for m in w["maps"]],
      "start": w["start"],
      "fades": [plain_fade(r) for r in w["fade_rules"]],
      "encounters": {"methods": [[m["name"], m["trigger"], m["vehicles"]] for m in w["encounters"]["methods"]],
                     **{k: w["encounters"][k] for k in ("conditions", "tables", "refs", "species", "shared")}},
      "events": {n: plain_events(e) for n, e in w["events"]["events"].items()},
      "hooks": w["events"]["hooks"],
      "objects": {n: plain_objects(m) for n, m in w["events"]["objects"].items()},
      "locations": {"styles": [[s["name"], s["tiles"] and [[p for r in t for p in r] if isinstance(t[0], (list, tuple))
                                                           else list(t) for t in s["tiles"]],
                                s["palette"], s["frames"], s["slide"]] for s in places["styles"]],
                    "locations": [[e["name"], e["codes"], e["banner"], e["rule"], e["first"], e["count"]]
                                  for e in places["locations"]],
                    "previews": [p["mask"] for p in places["previews"]],
                    "map_location": places["map_location"], "transition": places["default_transition"]},
      "draw_order": order and [order[k] for k in ("base", "bias", "mask", "row_shift", "rows", "row_step", "add")],
      "doors": w["doors"],
      "interactions": [[i[k] for k in ("script", "flag", "behavior", "facing", "vehicle", "flags", "where")]
                       for i in w["interactions"]],
      "spotters": w["spotters"] and [w["spotters"][k] for k in ("script", "positions", "order")],
      "clock": clock and [clock[k]
                          for k in ("periods", "start_hour", "start_weekday", "cooldown", "max_wait", "seasons",
                                             "mode", "length_days")],
      "plots": plain_plots(w["plots"]),
      "override_sets": [[s[k] for k in ("name", "map", "persist", "id", "value", "cells")] for s in w["override_sets"]],
      "tree": tree and [[plain_level(x) for x in tree.worlds], [plain_level(x) for x in tree.regions],
                        [plain_level(x) for x in tree.subregions],
                        {m: x.name for m, x in tree.subregion_of.items()}, tree.modules],
      "modules": list(w["tree_modules"].values()) if tree else [],
      "flights": w["tree_flights"],
      "map_fades": {n: [plain_fade(r) for r in rules] for n, rules in w["tree_fades"].items()},
      "flags": list(flags),
   }


class Worlds:
   """!Compiles worlds on both sides."""

   def __init__(self, both: parity.Both) -> None:
      """!Loads the engine's tools.
      @param both  both sides
      """
      import map_compiler
      ## Both sides.
      self.both = both
      ## The engine's compiler.
      self.compiler = map_compiler

   def check(self, path: Path, opened: dict[Path, JsonDict] | None = None, note: str = "", exact: bool = True,
             **options: Any) -> None:
      """!Compares one compile.
      @param path     the world file
      @param opened   manifests that stand for their files
      @param note     what is compared
      @param exact    whether refusals must use the same words
      @param options  compile_world()'s options
      @return None
      """
      given = opened or {}

      def python() -> JsonDict:
         return plain(self.compiler.compile_world(path, sources=copy.deepcopy(given), **options))

      self.both.check("world.compile", python, exact_errors=exact, note=f"{path.parent} {note}", path=str(path),
                      open={str(p): data for p, data in given.items()}, **options)


def world_files(path: Path) -> dict[Path, JsonDict]:
   """!A world and its maps.
   @param path  the world file
   @return {path: manifest}, the world first
   """
   world = json.loads(path.read_text(encoding="utf-8"))
   maps = [(path.parent / r).resolve() for r in world["maps"].values()]
   return {path: world, **{p: json.loads(p.read_text(encoding="utf-8")) for p in maps}}


def with_plots(files: dict[Path, JsonDict]) -> None:
   """!Gives a world plots on its first maps' objects, in place.
   @param files  world_files()
   @return None
   """
   (_, world), *maps = files.items()
   places = [{"map": name, "object": o["name"] if i % 2 else i, "type": "soil"}
             for name, (_, data) in zip(world["maps"], maps,
                                        strict=True) for i, o in enumerate(data.get("objects", []))]
   if places:
      places[0].update(start="berry", name="first")
   world["plots"] = {"types": [{"id": "soil", "stages": 4, "water": True, "ripe_hours": 10},
                               {"id": "bed", "stages": 1}],
                     "crops": [{"id": "berry", "item": 3, "type": "soil", "stage_hours": 4, "yield": [2, 5],
                                "sprite": "sprite:BERRY"},
                               {"id": "nut", "item": 4, "type": "bed", "stage_hours": 1, "sprite": "sprite:NUT"}],
                     "places": places}


def damage(both: parity.Both, files: dict[Path, JsonDict]) -> str:
   """!Damages one value of a world or a map, most often in a part the world compilers check.
   @param both   both sides
   @param files  world_files(), changed in place
   @return where
   """
   path = both.random.choice(list(files) if both.random.random() < 0.6 else [next(iter(files))])
   data = files[path]
   parts = [p for p in (*WORLD_PARTS, *MAP_PARTS) if isinstance(data.get(p), (dict, list)) and data[p]]
   if parts and both.random.random() < 0.9:
      part = both.random.choice(parts)
      both.damage(data[part])
      return f"{path.name} {part}"
   both.damage(data)
   return path.name


def compare(both: parity.Both) -> None:
   """!Compares numbers, sample worlds and damaged worlds.
   @param both  both sides
   @return None
   """
   worlds = Worlds(both)
   import encounter_compiler as ec
   for value in NUMBERS:
      both.check("world.rate", lambda v=value: ec.rate(v, "here"), value=value)
      both.check("world.factor", lambda v=value: ec.q8(v, "here"), value=value)
   paths = [(both.engine / folder / "world.json").resolve() for folder in WORLDS]
   for path in paths:
      worlds.check(path, note="as it is")
      for name in json.loads(path.read_text(encoding="utf-8"))["maps"]:
         worlds.check(path, note=f"only {name}", only_maps=[name])
   small = paths[WORLDS.index("tests/data/cell_interactions")]
   for clock in CLOCKS:
      files = world_files(small)
      files[small]["clock"] = clock
      worlds.check(small, files, note="clock")
   for path in paths:
      files = world_files(path)
      with_plots(files)
      worlds.check(path, files, note="plots")
   changes: tuple[Callable[[dict[Path, JsonDict]], None] | None, ...] = (None, with_plots)
   for number in range(both.rounds * DAMAGED):
      for path in paths:
         files = world_files(path)
         change = changes[number % len(changes)]
         if change:
            change(files)
         where = damage(both, files)
         # A damaged world may hold a value only Python takes further: both must refuse, in any words.
         worlds.check(path, files, note=f"damaged {where}", exact=False)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
