#!/usr/bin/env python3
"""!Compares the commands about what maps hold (encounters, events, objects, locations, overrides) of the native program
with the Python editor's.

   compare_map_contents.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S] [--groups encounters,...]
"""
from __future__ import annotations

import argparse
import json
import random
import re
import shutil
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

from command_runs import CommandRuns
from parity_tools import damaged

## Commands per folder.
SERIES = 16
## Folders with worlds, relative to the engine.
GAMES = ["apps/sandbox_map/data", "tests/data/maps", "tests/data/doors_overrides", "tests/data/cell_interactions",
         "tests/data/field_options", "tests/data/world_tree", "tests/data/bestiary"]
## Words nothing has.
STRANGE = ["none", "", "Fresh", "a b", "naïve", "1x"]


class Game:
   """!The world of a folder as it is now, to make up commands for."""

   def __init__(self, folder: Path, world: Path, rng: random.Random) -> None:
      """!Reads it.
      @param folder  the folder of the run
      @param world   the world file, relative to it
      @param rng     random numbers
      """
      ## Random numbers.
      self.rng = rng
      ## The world file's words on the command line.
      self.path = world.as_posix() if rng.random() < 0.985 else rng.choice(["none.json", "samples/starter/battle.json"])
      ## Its folder.
      self.base = (folder / world).parent
      ## Its manifest.
      self.world = self.read(folder / world)

   @staticmethod
   def read(path: Path) -> dict[str, Any]:
      """!A manifest; {} when it cannot be read.
      @param path  the file
      @return the data
      """
      try:
         data = json.loads(path.read_text("utf-8"))
      except (OSError, ValueError):
         return {}
      return data if isinstance(data, dict) else {}

   def list(self, data: Any, key: str) -> list[Any]:
      """!The objects of a list.
      @param data  a manifest
      @param key   its key
      @return the entries that are objects
      """
      found = data.get(key) if isinstance(data, dict) else None
      return [x for x in found if isinstance(x, dict)] if isinstance(found, list) else []

   def names(self, data: Any, key: str) -> list[str]:
      """!The names of a list.
      @param data  a manifest
      @param key   its key
      @return the names
      """
      found = data.get(key) if isinstance(data, dict) else None
      if isinstance(found, dict):
         return list(found)
      return [str(x.get("name", "")) if isinstance(x, dict) else str(x) for x in found or []] \
         if isinstance(found, list) else []

   def some(self, *lists: list[str], strange: float = 0.08) -> str:
      """!One of some words, seldom one that nothing has.
      @param lists    the words
      @param strange  how often another
      @return the word
      """
      words = [x for one in lists for x in one]
      return self.rng.choice(STRANGE) if not words or self.rng.random() < strange else self.rng.choice(words)

   def map(self) -> str:
      """!A map's name.
      @return the name
      """
      return self.some(self.names(self.world, "maps"), strange=0.03)

   def map_data(self, name: str) -> dict[str, Any]:
      """!A map's manifest.
      @param name  the map
      @return the data
      """
      rel = (self.world.get("maps") or {}).get(name) if isinstance(self.world.get("maps"), dict) else None
      return self.read(self.base / rel) if isinstance(rel, str) else {}

   def options(self, *choices: tuple[str, list[str]], often: float = 0.35) -> list[str]:
      """!Some options with values.
      @param choices  each option with its values; "" takes the option alone
      @param often    how often each is given
      @return the words
      """
      words: list[str] = []
      for option, values in choices:
         if self.rng.random() < often:
            value = self.rng.choice(values) if values else None
            words += [option] if value is None else [f"{option}={value}"] if value.startswith("-") else [option, value]
      return words


## Rates, good and bad.
RATES = ["1/10", "1", "0", "12.5%", "1/70000", "3/2", "x", "-1", "0.25", "100/3%", " 1/4 ", "1/0"]
## Levels, good and bad.
LEVELS = ["5", "3-5", "5-3", "0", "99", "101", "256", "x", "3-", "7-7"]
## Weights, good and bad.
WEIGHTS = ["1", "3", "10", "65535", "65536", "0"]
## Modifiers, good and bad.
MODIFIERS = [
   "night x2", "rain x0, night x1.5", "night*3", "night x1/3", "night x200", "x", "", "nowhere x2", "night x50%",
   "night x-1", "night x1_0", "night x 2 ", " x2", "night xinf"[:9] + "1e1"
]


def encounters(game: Game) -> list[str]:
   """!A command about encounters.
   @param game  the world
   @return the words after the group's name
   """
   rng, path = game.rng, game.path
   name = game.map()
   file = game.map_data(name).get("encounters")
   rel = (game.world.get("maps") or {}).get(name) if isinstance(game.world.get("maps"), dict) else None
   own = game.read((game.base / rel).parent / file) if isinstance(file, str) and isinstance(rel, str) else {}
   shared_rel = game.world.get("encounter_tables")
   shared = game.read(game.base / shared_rel) if isinstance(shared_rel, str) else {}
   battle_rel = game.world.get("battle")
   battle = game.read(game.base / battle_rel) if isinstance(battle_rel, str) else {}
   species = game.names(battle, "species")
   methods, conditions = game.names(game.world, "encounter_methods") or ["step"], game.names(game.world,
                                                                                             "encounter_conditions")
   shared_names = game.names(shared, "tables")
   vehicles = game.names(game.world, "vehicle_classes") or ["foot"]
   groups = ["", "-", *conditions, ",".join(conditions[:2]), "none"]
   if rng.random() < 0.3 or not own:
      where, tables = ["--shared", game.some(shared_names)], game.list(shared, "tables")
   else:
      tables = game.list(own, "tables")
      where = ["--map", name, rng.choice([str(rng.randrange(len(tables) + 1)), "x", "-1"]
                                         if rng.random() < 0.1 else [str(rng.randrange(max(1, len(tables))))])]
   entry = str(rng.randrange(4))
   kind = rng.choice([
      "show", "check", "battle", "method-add", "method-set", "rename", "rename", "remove", "condition-add", "table-add",
      "table-add", "table-set", "table-set", "table-remove", "link", "unlink", "shared-add", "shared-set", "entry-add",
      "entry-add", "entry-add", "entry-set", "entry-set", "entry-set", "entry-remove", "entry-move", "area", "area"
   ])
   if kind in ("show", "check"):
      return [kind, path] + game.options(("--map", [name])) + (game.options(
         ("--when", groups)) if kind == "show" else [])
   if kind == "battle":
      return [kind, path, rng.choice(["-", str(battle_rel), str(battle_rel), "./" + str(battle_rel), "none.json"])]
   if kind == "method-add":
      return [kind, path, game.some(["walk", "swim", "lure"], methods)] + game.options(
         ("--trigger", ["step", "script", "x"]), ("--vehicles", ["foot", "-", "", ",".join(vehicles), "car"]))
   if kind == "method-set":
      return [kind, path, game.some(methods)] + game.options(
         ("--trigger", ["step", "script"]), ("--vehicles", ["all", "foot", "-", ",".join(vehicles), "car"]))
   if kind in ("rename", "remove"):
      what = rng.choice(["method", "condition", "shared"])
      names = {"method": methods, "condition": conditions, "shared": shared_names}[what]
      return [f"{what}-{kind}", path, game.some(names)] + ([game.some(["other", "new name"], names)] if kind == "rename"
                                                          else [])
   if kind == "condition-add":
      return [kind, path, game.some(["rain", "night", "snow"])]
   if kind == "table-add":
      return [kind, path, name, str(rng.choice([0, 1, 2, 3, 15, 16])), game.some(methods)] + game.options(
         ("--rate", RATES), ("--label", ["Grass", "", "x y"]), ("--shared-table", shared_names or ["none"]))
   if kind in ("table-set", "table-remove", "unlink", "link"):
      count = len(game.list(own, "tables"))
      words = [kind, path, "--map", name, str(rng.randrange(count + 1))]
      if kind == "link":
         words.append(game.some(shared_names))
      if kind == "table-set":
         words += game.options(("--slot", ["0", "1", "2", "16"]), ("--method", methods + ["none"]),
                               ("--rate", RATES + ["-"]), ("--label", ["Grass", "", "x y"]))
      return words
   if kind == "shared-add":
      return [kind, path, game.some(["pond", "cave"], shared_names)] + game.options(("--rate", RATES))
   if kind == "shared-set":
      return [kind, path, game.some(shared_names), rng.choice(RATES[:-6])]
   lists = [("--requires", groups), ("--excludes", groups), ("--modifiers", MODIFIERS)]
   if kind == "entry-add":
      return [kind, path, *where, game.some(species), rng.choice(LEVELS)] + game.options(("--weight", WEIGHTS), *lists,
                                                                                       often=0.25)
   if kind == "entry-set":
      return [kind, path, *where, entry] + game.options(("--species", species or ["none"]), ("--levels", LEVELS),
                                                       ("--weight", WEIGHTS), *lists)
   if kind == "entry-remove":
      return [kind, path, *where, entry]
   if kind == "entry-move":
      return [kind, path, *where, entry, rng.choice(["up", "down"])]
   x, y = rng.randrange(-4, 20), rng.randrange(-4, 20)
   return ["area", path, name, rng.choice(["off", "0", "1", "3", "15", "16"]), "--", str(x), str(y),
           str(x + rng.randrange(9)), str(y - rng.randrange(9))]


## Cells beside the painted ones and on them.
CELLS = ["0", "1", "2", "3", "5", "8", "12", "-3", "17", "40"]
## Sets of the events' words.
DIRECTIONS = ["down", "up", "left", "right", "any", "north"]
TRANSITIONS = ["none", "fade", "white", "mosaic", "wipe_h", "wipe_v", "box", "slide"]


def script_names(game: Game) -> dict[str, list[str]]:
   """!The names of the world's scripts manifest, as far as it lists them itself.
   @param game  the world
   @return {"scripts": [...], "flags": [...], "vars": [...]}
   """
   rel = game.world.get("scripts")
   path = game.base / rel if isinstance(rel, str) else None
   data = game.read(path) if path else {}
   found = {"scripts": [], "flags": game.names(data, "flags"), "vars": game.names(data, "vars")}
   for source in path.parent.rglob("*.cap*") if path and path.is_file() else []:
      text = source.read_text("utf-8")
      found["scripts"] += re.findall(r"^script (\w+)", text, re.M)
      found["flags"] += re.findall(r"^\s*flags? (\w+)", text, re.M)
      found["vars"] += re.findall(r"^\s*vars? (\w+)", text, re.M)
   return found


def events(game: Game) -> list[str]:
   """!A command about map events.
   @param game  the world
   @return the words after the group's name
   """
   rng, path, name = game.rng, game.path, game.map()
   own = game.map_data(name).get("events")
   names = script_names(game)
   maps = game.names(game.world, "maps")
   scripts = [names["scripts"], names["scripts"], ["-"]]
   what = rng.choice(["warp", "warp", "trigger", "sign"])
   index = str(rng.randrange(max(1, len(game.list(own, what + "s"))) + (rng.random() < 0.1)))
   level = ("--elevation", ["0", "1", "3", "15", "16", "-", "x"])
   fields = {
      "warp": [level, ("--to", [*maps, "dynamic", "none"]), ("--warp", ["0", "1", "2", "9", "-"]),
               ("--trigger", ["step", "press", "arrow", "door", "none", "x"]), ("--direction", [*DIRECTIONS, "-"]),
               ("--transition", [*TRANSITIONS, "-"]), ("--door", ["door:oak", "oak", "-", "door:none"])],
      "trigger": [level, ("--script", [game.some(*scripts)]), ("--var", [game.some(names["vars"]), "-"]),
                  ("--value", ["0", "1", "9", "-1", "3000000000", "x"]), ("--run", ["step", "immediate", "-", "now"])],
      "sign": [level, ("--script", [game.some(*scripts)]), ("--facing", [*DIRECTIONS, "-"]),
               ("--flag", [game.some(names["flags"]), "-"])],
   }[what]
   if rng.random() < 0.04:
      fields = [("--script", ["x"]), ("--to", maps or ["x"])]
   kind = rng.choice([
      "show", "check", "add", "add", "add", "set", "set", "set", "set", "move", "remove", "remove", "area", "scripts",
      "hook-add", "hook-remove", "unpainted"
   ])
   x, y = rng.choice(CELLS), rng.choice(CELLS)
   if kind in ("show", "check"):
      return [kind, path] + game.options(("--map", [name]))
   if kind == "add":
      needed = {"warp": ["--to", game.some(maps)], "trigger": ["--script", game.some(names["scripts"])],
                "sign": ["--script", game.some(names["scripts"])]}[what] if rng.random() < 0.8 else []
      given = [w for w in game.options(*[f for f in fields if f[0] not in needed], often=0.2)]
      return [kind, path, *needed, *given, "--", name, what, x, y]
   if kind == "set":
      return [kind, path, name, what, index] + game.options(*fields, often=0.3)
   if kind == "move":
      return [kind, path, "--", name, what, index, x, y]
   if kind == "remove":
      return [kind, path, name, what, index]
   if kind == "area":
      return [kind, path, name] + rng.choice([[], ["-"], [game.some(maps)]])
   if kind == "scripts":
      rel = str(game.world.get("scripts"))
      return [kind, path] + rng.choice([[], [], ["-"], [rel], ["./" + rel], ["none.json"], ["/x/scripts.json"]])
   if kind == "hook-add":
      return [kind, path, game.some(["tick", "poison", "a b"]), rng.choice(["1", "4", "3", "32768", "65536", "0"])] + \
         game.options(("--phase", ["0", "1", "3", "99", "-1"]))
   if kind == "hook-remove":
      return [kind, path, game.some(game.names(game.world, "step_hooks"), ["tick"])]
   return [kind, path, name] + rng.choice([[], ["on"], ["off"], ["maybe"]])


## Words of map objects.
MOVEMENTS = [
   "static", "wander", "look_around", "custom", "approach", "turn", "roam", "rotate", "patrol", "circuit", "mirror",
   "in_place", "invisible", "pace_vertical", "fly"
]
MOVEMENT_ARGS = [
   '{"pace": "jog"}', '{"choices": ["up", "down"]}', '{"legs": ["up", "left", "down", "right"]}', "{}", "[1]",
   '{"clockwise": true}', '{"keep_facing": true}', '{"facing": "left", "keep_to": "foot"}', "{", "-",
   '{"delays": "short"}', '{"watch_runner": true, "choices": ["up", "down", "left", "up"]}'
]
ROUTE_STEPS = [
   "left 2", "wait 30", "turn random", "up", "right 3", "face down", "face player", "jump left", "# note", "fly",
   "speed 3", "wait", "left 0", "left 300", "hide", "show", "set_flag NOPE", "in_place walk", "  down   1 ", ""
]


def objects(game: Game) -> list[str]:
   """!A command about map objects.
   @param game  the world
   @return the words after the group's name
   """
   rng, path, name = game.rng, game.path, game.map()
   own = game.list(game.map_data(name), "objects")
   names = script_names(game)
   index = rng.randrange(len(own) + (rng.random() < 0.1)) if own else 0
   which = str(index) if rng.random() < 0.6 else game.some([str(o.get("name")) for o in own], strange=0.05)
   pages = game.list(own[index], "pages") if index < len(own) else []
   page = str(rng.randrange(max(1, len(pages)) + (rng.random() < 0.15)))
   flags = [game.some(names["flags"]), "-"]
   fields = [("--sprite", ["sprite:NPC", "sprite:HERO", "NPC", "-"]), ("--facing", DIRECTIONS + ["-"]),
             ("--movement", MOVEMENTS + ["-"]), ("--range", ["1,1", "2,3", "0,0", "9,16", "1", "-", "x,1", " 3 , 2"]),
             ("--speed", ["1", "2", "4", "5", "0", "-", "x"]), ("--frequency", ["1", "3", "5", "6", "-"]),
             ("--script", [game.some(names["scripts"]), "-"]),
             ("--trigger", ["action", "player_touch", "event_touch", "autorun", "parallel", "-", "x"]),
             ("--args", MOVEMENT_ARGS)]
   whole = fields + [("--elevation", ["0", "3", "15", "16", "-", "-1"]), ("--flag", flags),
                     ("--self-switches", ["on", "off", "-", "YES", "x"]), ("--sight", ["0", "3", "8", "9", "-"]),
                     ("--until", flags), ("--kind", ["bush", "-", "boulder", *game.names(game.world, "object_kinds")])]
   whens = [("--when-flag", flags), ("--when-var", [game.some(names["vars"]), "-"]),
            ("--when-value", ["0", "1", "-5", "3000000000", "-"]), ("--when-equal", ["on", "off", "-"]),
            ("--when-self", ["A", "a,B", "E", "", "-", "D,C"])]
   on_page = ["--page", page] if pages and rng.random() < 0.4 else ["--page", "7"] if rng.random() < 0.04 else []
   kind = rng.choice([
      "view", "stacked", "show", "check", "add", "add", "set", "set", "set", "set", "move", "rename", "remove",
      "page-add", "page-add", "page-set", "page-set", "page-move", "page-remove", "route-set", "route-set",
      "route-clear", "option", "option"
   ])
   if kind == "view":
      return [kind, path, name] + rng.choice([[], ["-"], ["9", "10", "7", "9"], ["1", "2"], ["0", "0", "0", "0"],
                                              ["5", "5", "5", "300"], ["a", "1", "1", "1"]])
   if kind == "stacked":
      return [kind, path, name] + rng.choice([[], ["on"], ["off"], ["x"]])
   if kind in ("show", "check"):
      return [kind, path] + game.options(("--map", [name]))
   if kind == "add":
      return [kind, path] + game.options(("--name", ["GUARD", "a b", "", "NPC"]), *whole, often=0.15) + \
         ["--", name, rng.choice(CELLS), rng.choice(CELLS)]
   if kind == "set":
      return [kind, path, name, which] + game.options(*whole, often=0.18)
   if kind == "move":
      return [kind, path, "--", name, which, rng.choice(CELLS), rng.choice(CELLS)]
   if kind == "rename":
      return [kind, path, name, which, game.some(["GUARD", "KID"], [str(o.get("name")) for o in own])]
   if kind == "remove":
      return [kind, path, name, which]
   if kind == "page-add":
      return [kind, path, name, which] + game.options(*whens, often=0.35) + \
         game.options(*fields, ("--hidden", ["on", "off", "-"]), often=0.18)
   if kind == "page-set":
      return [kind, path, name, which, page] + game.options(
         *whens, *fields, ("--hidden", ["on", "off", "-"]), often=0.2)
   if kind == "page-move":
      return [kind, path, name, which, page, str(rng.randrange(max(1, len(pages)) + 1))]
   if kind == "page-remove":
      return [kind, path, name, which, page]
   if kind == "route-clear":
      return [kind, path, name, which, *on_page]
   if kind == "option":
      return [
         kind, path, name, which,
         rng.choice(["walk_anim", "step_anim", "direction_fix", "through", "on_top", "x"]),
         rng.choice(["on", "off", "-", "maybe"]), *on_page
      ]
   good = rng.random() < 0.6
   steps = [rng.choice(ROUTE_STEPS[:8] if good else ROUTE_STEPS) for _ in range(rng.randrange(4))]
   steps += [f"set_flag {rng.choice(names['flags'])}"] if names["flags"] and rng.random() < 0.2 else []
   return [kind, path, name, which, *steps, *on_page] + game.options(
      ("--once", []), ("--repeat", []), ("--skip", []), ("--wait", []), ("--file", ["none.txt"]), often=0.12)


def overrides(game: Game) -> list[str]:
   """!A command about override sets.
   @param game  the world
   @return the words after the group's name
   """
   rng, path = game.rng, game.path
   maps = game.names(game.world, "maps")
   with_sets = [m for m in maps if game.list(game.map_data(m), "override_sets")]
   name = rng.choice(with_sets) if with_sets and rng.random() < 0.7 else game.map()
   data = game.map_data(name)
   sets = game.list(data, "override_sets")
   names = script_names(game)
   chosen = rng.choice(sets) if sets else {}
   which = game.some([str(s.get("name")) for s in sets], strange=0.06)
   cells = [f"{c['cell'][0]},{c['cell'][1]}" for c in chosen.get("cells", []) or [] if len(c.get("cell") or []) == 2] \
      if isinstance(chosen.get("cells"), list) else []
   near = [f"{x},{y}" for x in range(0, 6) for y in range(0, 6)]
   cell = rng.choice(cells or near) if rng.random() < 0.5 else rng.choice(near +
                                                                          ["-40,3", "1", "a,b", "1,2,3", " 2 , 3 "])
   metatiles = data.get("metatiles")
   metatiles = [m for m in metatiles if isinstance(m, str)] if isinstance(metatiles, list) else []
   metatile = ("--metatile", [game.some(metatiles), game.some(metatiles), "-"])
   layer = rng.choice(["0", "0", "0", "1", "1", "2", "9", "-1"])
   kind = rng.choice([
      "list", "add", "add", "add", "rename", "rename", "remove", "persist", "persist", "persist", "paint", "paint",
      "paint", "erase", "erase", "render", "render", "uses"
   ])
   if kind == "list":
      return [kind, path] + game.options(("--map", [name]))
   if kind == "add":
      return [kind, path] + game.options(("--layer", ["0", "1", "5"]), metatile) + \
         ["--", name, game.some(["door", "bridge", "pit", "a b"], [which]), cell]
   if kind == "rename":
      return [kind, path, name, which, game.some(["door", "bridge", "gate"], [which])] + \
         game.options(("--keep-scripts", []))
   if kind == "remove":
      return [kind, path, name, which] + game.options(("--force", []))
   if kind == "persist":
      how = rng.choice(["map", "flag", "var", "var", "x"])
      given = {"flag": [game.some(names["flags"])], "var": [game.some(names["vars"])]}.get(how, [])
      return [kind, path, name, which, how, *given[:rng.random() < 0.95]] + game.options(
         ("--value", ["1", "3", "0", "-2", "40000", "x"]))
   if kind in ("paint", "erase"):
      extra = game.options(metatile, ("--entries", ["1,2,3,4", "0x10,0,0,1", "1,2", "a,b,c,d", "1,2,3,70000", ""]),
                           often=0.4) if kind == "paint" else []
      more = rng.sample(cells or near, min(len(cells or near), rng.randrange(3)))
      return [kind, path, *extra, "--", name, which, layer, cell, *more]
   if kind == "render":
      return [kind, path, name, which, "shown.png"] + game.options(("--cleared", []), ("--margin", ["0", "2", "3"]))
   return [kind, path, name, which]


def locations(game: Game) -> list[str]:
   """!A command about locations.
   @param game  the world
   @return the words after the group's name
   """
   rng, path = game.rng, game.path
   styles, places = game.names(game.world, "banner_styles"), game.names(game.world, "locations")
   conditions = game.names(game.world, "encounter_conditions")
   style, place = game.some(styles), game.some(places)
   raw = game.world.get("locations")
   own = raw.get(place) if isinstance(raw, dict) else None
   preview = own.get("preview") if isinstance(own, dict) else None
   count = len(game.list(preview, "sequences"))
   index = str(rng.randrange(max(1, count) + (rng.random() < 0.15)))
   colors = ["#102030", "#FFaa00", "red", "-", "#12345"]
   look = [("--frame", ["ui/frame.png", "none.png", "-", "", "./ui//banner.png",
                        str(game.base / "x.png")]), ("--ink", colors), ("--shadow", colors), ("--fill", colors),
           ("--border", colors), ("--frames", ["60", "0", "70000", "x", "-", "1"]),
           ("--slide", ["4", "65", "-", "0", "y"])]
   files = [p.relative_to(game.base).as_posix() for p in sorted(game.base.rglob("*.json")) if "seq" in p.as_posix()]
   sequence = rng.choice([*files, *files, "none.json", "", "world.json"])
   when = ("--when", [game.some(conditions), ",".join(conditions[:2]), "-", "", "none, night"])
   kind = rng.choice([
      "show", "check", "transition", "style-add", "style-add", "style-set", "style-set", "style-remove", "add", "add",
      "set", "set", "rename", "remove", "preview", "preview", "preview-add", "preview-add", "preview-set",
      "preview-remove", "map", "map"
   ])
   if kind in ("show", "check"):
      return [kind, path]
   if kind == "transition":
      return [kind, path] + rng.choice([[], ["-"], [rng.choice(TRANSITIONS)], ["none?"]])
   if kind == "style-add":
      return [kind, path, game.some(["wood", "stone", " "], styles)] + game.options(*look, often=0.2)
   if kind == "style-set":
      return [kind, path, style] + game.options(*look, ("--rename", ["paper", style]), often=0.2)
   if kind == "style-remove":
      return [kind, path, style]
   if kind == "add":
      return [kind, path, game.some(["harbor", "peak", "  "], places)] + \
         (["--name", rng.choice(["Old Harbor", "", "x" * 29, "Peak", "Ümlaut"])] if rng.random() < 0.95 else []) + \
         game.options(("--banner", [style, "-"]))
   if kind == "set":
      return [kind, path, place] + game.options(
         ("--name", ["New Name", " ", "y" * 40]), ("--banner", [style, "-"]), often=0.5)
   if kind == "rename":
      return [kind, path, place, game.some(["moor", ""], places)]
   if kind == "remove":
      return [kind, path, place]
   if kind == "preview":
      return [kind, path, place] + rng.choice([[], ["always"], ["first"], ["-"], ["never"]])
   if kind == "preview-add":
      return [kind, path, place, sequence] + game.options(when, ("--show", ["always", "first", "x"]))
   if kind == "preview-set":
      return [kind, path, place, index] + game.options(when, ("--sequence", [sequence]), often=0.5)
   if kind == "preview-remove":
      return [kind, path, place, index]
   return [kind, path, game.map()] + rng.choice([[], ["-"], [place], [place]])


def world(game: Game) -> list[str]:
   """!A command that takes the contents of maps over from another world, or checks all of them.
   @param game  the world
   @return the words after the group's name
   """
   rng = game.rng
   if rng.random() < 0.45:
      return ["validate", game.path]
   root = game.base
   while not (root / "samples").is_dir():
      root = root.parent
   others = [p for p in sorted(root.rglob("world.json")) if p.parent != game.base] or [game.base / "world.json"]
   other = rng.choice(others)
   maps = game.names(game.read(other), "maps")
   some = [game.some(maps, strange=0.03) for _ in range(rng.randint(1, 4))]
   return ["import", game.path, other.relative_to(root).as_posix(), "--maps", *some,
           *(["--dry-run"] if rng.random() < 0.15 else [])]


## What makes up each group's commands.
GROUPS: dict[str, Callable[[Game], list[str]]] = {"encounters": encounters, "events": events,
                                                 "objects": objects, "locations": locations,
                                                 "overrides": overrides, "world": world}


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=16)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--groups", default=",".join(GROUPS))
   parser.add_argument("--damage", type=float, default=0.3, help="how many folders have a damaged file")
   args = parser.parse_args()
   groups = args.groups.split(",")
   runs = CommandRuns(args.engine, args.toolkit, args.native)
   rng = random.Random(args.seed)
   world = Path("world.json")

   def prepare(folder: Path) -> None:
      """!A game with a world, sometimes with one thing damaged.
      @param folder  where
      @return nothing
      """
      nonlocal world
      source = args.engine / rng.choice(GAMES)
      place = folder / source.relative_to(args.engine)
      others = re.findall(r'"(\.\./[^"]*json)"', "".join(p.read_text("utf-8") for p in source.glob("*.json")))
      needed = {source, args.engine / "samples" / "starter"}
      needed |= {args.engine / rng.choice(GAMES)} if "world" in groups else set()
      needed |= {f.parent for rel in others if (f := (source / rel).resolve()).is_file()}
      for one in sorted(needed):
         shutil.copytree(one, folder / one.relative_to(args.engine), dirs_exist_ok=True,
                         ignore=shutil.ignore_patterns("*.wav", "*.cpp", "*.ogg"))
      world = (place / "world.json").relative_to(folder)
      if rng.random() < args.damage:
         data = json.loads((folder / world).read_text("utf-8"))
         files = [world.name] + [f for key in ("maps", "maps") for f in (data.get(key) or {}).values()]
         files += [str(p.relative_to(place)) for p in place.glob("encounters/*.json")] * 2
         path = place / rng.choice(files)
         whole = json.loads(path.read_text("utf-8"))
         path.write_text(json.dumps(damaged(whole, rng, ["encounters", "events", "objects", "cells", "location"]),
                                    indent=1), "utf-8")

   def command(_rng: random.Random, folder: Path) -> list[str]:
      """!A command line for the world as it is.
      @param _rng    random numbers
      @param folder  where
      @return the words
      """
      group = rng.choice(groups)
      return [group] + GROUPS[group](Game(folder, world, rng))

   for _ in range(args.rounds):
      runs.series(prepare, command, rng, SERIES)
   return runs.report()


if __name__ == "__main__":
   sys.exit(main())
