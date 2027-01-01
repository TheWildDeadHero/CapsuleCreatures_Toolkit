#!/usr/bin/env python3
"""!Compares the native command line with the Python editor's on the commands for worlds, maps and tilesets: random
commands, with right and wrong values, run one after the other by both programs on their own copy of a game, and what
they print, their exit status and every file they leave must be the same.

   python3 compare_world_commands.py --engine ENGINE --toolkit TOOLKIT --native PROGRAM [--rounds N] [--only WORD]
                                     [--seed N] [--damage SHARE]

A round is a fresh copy of one of the engine's games and a run of commands on it. With --damage, that share of the
rounds starts with a random change in one of the world's files.
"""
from __future__ import annotations

import argparse
import collections
import contextlib
import io
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

## The folders of the engine checkout that hold worlds, with their world files.
GAMES = [("apps/sandbox_map", "data/world.json"), ("apps/sandbox_bestiary", "data/world.json"),
         ("apps/sandbox_screen", "data/world.json"), ("tests/data", "maps/world.json"),
         ("tests/data", "world_tree/world.json"), ("tests/data", "doors_overrides/world.json"),
         ("tests/data", "cell_interactions/world.json"), ("tests/data", "map_view/world.json"),
         ("tests/data", "field/world.json"), ("tests/data", "field_options/world.json")]
## What the games of the checkout name outside their own folder.
SHARED = "samples/starter"
## Files that are not part of a game's data.
LEFT_OUT = ("build", "*.gba", "*.cpp", "bench", "__pycache__")
## Commands of a round.
COMMANDS = 14
## Differences described.
SHOWN = 10
## Longest text of a difference shown.
WIDTH = 700
## Exit status of a wrong command line: only the last line of its errors has to match.
USAGE_ERROR = 2
## Values a damaged file gets in place of its own.
DAMAGE = [None, True, False, -1, 0, 1, 2, 17, 300, 1.5, "", "x", "all", [], {}, [1], ["x"], {"x": 1}]
## Words that are no name of anything.
JUNK = ["", "x", "none", "a b", "ä", "it's", "a/b", "1", "-1", "0x10", "null", "true", "[]", "{}", "-"]
## What a message about an unknown name of the scripts says.
UNKNOWN_NAMES = ("unknown script", "unknown flag", "unknown variable", "fix the scripts first")
## A refusal of the Python editor alone: it compiles a map without the world's map kinds, so one with a kind has no
## picture there.
NO_KINDS = "is not one of the world's map_kinds (none declared)"
## Colors, right and wrong.
COLORS = ["#ff00ff", "#208020", "#FFFFFF", "red", "none", "#12", "None"]
## Parts of findings that come from areas with their own comparisons.
OTHER_AREAS = ("[studio.encounters]", "[studio.locations]", "[studio.objects]", "[studio.events]", "[studio.scripts]",
               "[studio.overrides]", "[studio.levels]", "[studio.routes]")


class Game:
   """!What a world names, for commands that name it too."""

   def __init__(self, world: Path, pick: random.Random) -> None:
      """!Reads the names.
      @param world  the world file
      @param pick   the random choices
      """
      ## The random choices.
      self.pick = pick
      ## The world file.
      self.world = world
      data = _load(world)
      ## The world's names by kind.
      self.maps = _keys(data, "maps")
      self.tilesets = _keys(data, "tilesets")
      self.behaviors = _names(data, "behaviors") or ["normal"]
      self.modes = _names(data, "vehicle_classes") or ["foot"]
      self.kinds = {key: [n for n in data.get(key) or [] if isinstance(n, str)]
                    for key in ("object_kinds", "map_tags", "map_kinds")}
      self.flights = _names(data, "flight_points")
      self.groups = list(_groups(data.get("map_groups"), ""))
      self.scripts = [r["script"] for r in data.get("interactions") or [] if isinstance(r, dict) and "script" in r]
      self.metatiles: dict[str, list[str]] = {}
      self.sheets: dict[str, list[str]] = {}
      for name in self.tilesets:
         tileset = _load(world.parent / str(data["tilesets"][name]))
         self.metatiles[name] = _names(tileset, "metatiles")
         self.sheets[name] = _names(tileset, "sheets")

   def one(self, known: list[str], junk: list[str] | None = None) -> str:
      """!A known name, or now and then a wrong one.
      @param known  the names
      @param junk   the wrong ones
      @return the name
      """
      if known and self.pick.random() < 0.88:
         return self.pick.choice(known)
      return self.pick.choice(junk or JUNK)

   def map(self) -> str:
      """!A map. @return its name"""
      return self.one(self.maps)

   def tileset(self) -> str:
      """!A tileset. @return its name"""
      return self.one(self.tilesets)

   def metatile(self, tileset: str | None = None) -> str:
      """!A metatile with its tileset. @param tileset  of this one, or None for any @return "tileset/metatile" """
      tileset = tileset or self.tileset()
      return f"{tileset}/{self.one(self.metatiles.get(tileset, []))}"

   def number(self, low: int, high: int) -> str:
      """!A number, mostly in a range. @param low  lowest @param high  highest @return its text"""
      if self.pick.random() < 0.9:
         return str(self.pick.randint(low, high))
      return self.pick.choice(["-1", "0", "99999", "x", "1.5", str(high + 1), str(low - 1), " 3", "0x3", "1_0"])

   def maybe(self, *words: str) -> list[str]:
      """!Some words, or none. @param words  the words @return them or nothing"""
      return list(words) if self.pick.random() < 0.5 else []

   def png(self) -> str:
      """!A picture of the engine's. @return its path"""
      folder = self.world.parent
      files = sorted(folder.rglob("*.png"))[:40]
      return str(self.pick.choice(files)) if files else "missing.png"


def _load(path: Path) -> dict[str, Any]:
   """!A JSON object. @param path  its file @return it, or an empty one"""
   try:
      data = json.loads(path.read_text(encoding="utf-8"))
   except (OSError, ValueError):
      return {}
   return data if isinstance(data, dict) else {}


def _keys(data: dict[str, Any], key: str) -> list[str]:
   """!The keys of an object in an object. @param data  it @param key  where @return them"""
   return list(data[key]) if isinstance(data.get(key), dict) else []


def _names(data: dict[str, Any], key: str) -> list[str]:
   """!The names of a list's entries. @param data  what has the list @param key  where @return them"""
   listed = data.get(key) if isinstance(data.get(key), list) else []
   found = [e.get("name") if isinstance(e, dict) else e for e in listed]
   return [n for n in found if isinstance(n, str)]


def _groups(raw: Any, above: str) -> list[str]:
   """!The paths of map groups. @param raw  the groups @param above  the path they are in @return the paths"""
   out: list[str] = []
   for group in raw if isinstance(raw, list) else []:
      if isinstance(group, dict):
         path = f"{above}{group.get('name')}"
         out += [path] + _groups(group.get("groups"), path + "/")
   return out


def world_command(g: Game) -> list[str]:
   """!A `world` command. @param g  the game @return its words"""
   p = g.pick
   w = str(g.world)
   other = str(g.world.parent / "other" / "world.json")
   return p.choice([
      lambda: ["world", "validate", w],
      lambda: ["world", "info", w],
      lambda: ["world", "groups", w],
      lambda: ["world", "new", p.choice([other, w, str(g.world.parent / "nowhere.json")])],
      lambda: ["world", "group-add", w, p.choice(["New", "New/Deep", "A/B/C", "", *g.groups])],
      lambda: ["world", "group-rename", w, g.one(g.groups), p.choice(["Other", "", "a/b", *g.groups])],
      lambda: ["world", "group-remove", w, g.one(g.groups)],
      lambda: ["world", "group-move", w, g.map(), p.choice(["-", *g.groups, "nowhere"])],
      lambda: ["world", "render", w, g.map(), str(g.world.parent / "map.png"), *g.maybe("--collision"),
               *g.maybe("--margin", g.number(0, 4))],
      lambda: ["world", "import", other, w, *g.maybe("--maps", g.map(), g.map()),
               *g.maybe("--tilesets", g.tileset()), *g.maybe("--dry-run")],
      lambda: ["world", "import", w, other, "--maps", g.map()],
   ])()


def map_command(g: Game) -> list[str]:
   """!A `map` command. @param g  the game @return its words"""
   p = g.pick
   w, m = str(g.world), g.map()
   x, y = p.randint(-10, 20), p.randint(-10, 20)
   xy = [str(x), str(y)] if p.random() < 0.9 else [g.number(0, 3), g.number(0, 3)]
   to = [str(x + p.randint(-1, 6)), str(y + p.randint(-1, 6))]
   w_h = [p.randint(1, 3), p.randint(1, 3)]
   count = w_h[0] * w_h[1] if p.random() < 0.9 else 2
   bg = g.maybe("--bg", g.number(0, 3))
   new = p.choice(["fresh", "a/b", "", *g.maps])
   layers = p.choice([[], ["--layers", "3:3:terrain", "0:1"], ["--layers", "2:2", "2:1"], ["--layers", "9:1"],
                      ["--layers", "x"], ["--layers", "1:1:walls"]])
   actions: list[Callable[[], list[str]]] = [
      lambda: ["new", *g.maybe(g.metatile()), *g.maybe("--tilesets", g.tileset(), g.tileset()),
               *g.maybe("--group", g.one(g.groups)), *layers],
      lambda: ["tilesets", *[g.tileset() for _ in range(p.randint(0, 2))]],
      lambda: ["dictionary", *g.maybe(p.choice(["all", "list", "x"]))],
      lambda: ["layers"],
      lambda: ["layer-add", g.number(0, 3), *g.maybe("--priority", g.number(0, 3)),
               *g.maybe("--purpose", p.choice(["terrain", "canopy", "x"]))],
      lambda: ["layer-remove", g.number(0, 3)],
      lambda: ["layer-set", g.number(0, 3), *g.maybe("--to-bg", g.number(0, 3)),
               *g.maybe("--priority", g.number(0, 3)), *g.maybe("--purpose", p.choice(["terrain", "canopy"]))],
      lambda: ["paint", g.metatile(), *xy, *to, *bg],
      lambda: ["paint", g.metatile(), *xy, *bg],
      lambda: ["fill", g.metatile(), *xy, *bg],
      lambda: ["clear", *xy, *to, *bg],
      lambda: ["cells", *xy, *to, *g.maybe("--collision", g.number(0, 3)), *g.maybe("--elevation", g.number(0, 15)),
               *g.maybe("--behavior", g.one(g.behaviors)), *g.maybe("--encounter", p.choice(["yes", "no"])),
               *g.maybe("--slot", g.number(0, 15)), *g.maybe("--env", g.number(0, 255))],
      lambda: ["erase", *xy, *to],
      lambda: ["border", *map(str, w_h), *[g.metatile() for _ in range(count)], *bg],
   ]
   words = p.choice(actions)()
   return ["map", w, new if words[0] == "new" else m, *words]


def tileset_command(g: Game) -> list[str]:
   """!A `tileset` command. @param g  the game @return its words"""
   p = g.pick
   t = g.tileset()
   sheets = g.sheets.get(t, [])
   metatiles = g.metatiles.get(t, [])
   index = g.number(0, 1)
   tile = p.choice([f"{g.one(sheets)}:{g.number(0, 9)}", g.number(0, 20)])
   fields = [*g.maybe("--tiles", tile), *g.maybe("--at", g.number(0, 9)), *g.maybe("--count", g.number(1, 4)),
             *g.maybe("--period", g.number(1, 20)), *g.maybe("--phase", p.choice(["-", g.number(0, 9)])),
             *g.maybe("--from-sheet", p.choice(["on", "off", "maybe"])),
             *g.maybe("--on-shift", p.choice(["keep", "reload", "restart", "-", "x"]))]
   words = p.choice([
      lambda: ["import-sheet", g.png(), *g.maybe("--name", p.choice(["a", *sheets])), *g.maybe("--metatiles"),
               *g.maybe("--transparent", p.choice(COLORS))],
      lambda: ["transparent", g.one(sheets), p.choice(COLORS)],
      lambda: ["render", str(g.world.parent / "tiles.png"), *g.maybe("--columns", g.number(1, 9))],
      lambda: ["place"],
      lambda: ["place", *g.maybe("--sheet", g.one(sheets)), *g.maybe("--tile", g.number(0, 900)),
               *g.maybe("--tiles", g.number(1, 200)), *g.maybe("--palette", g.number(0, 12)),
               *g.maybe("--palettes", g.number(1, 5))],
      lambda: ["indexed-sheet", g.png(), *g.maybe("--name", "indexed")],
      lambda: ["bank", g.number(0, 3), g.number(0, 15), p.choice(COLORS)],
      lambda: ["bank-remove"],
      lambda: ["metatile-add", p.choice(["one", *metatiles]),
               *g.maybe("--entries", "0x1000", g.number(0, 900), g.number(0, 900), "3")],
      lambda: ["entry", g.one(metatiles), g.number(0, 3), g.number(0, 900), *g.maybe("--bank", g.number(0, 12)),
               *g.maybe("--hflip"), *g.maybe("--vflip")],
      lambda: ["metatile-remove", g.one(metatiles)],
      lambda: ["animations"],
      lambda: ["animation-set", index, *g.maybe("--name", "anim"), *g.maybe("--frames", g.one(sheets)), *fields],
      lambda: ["animation-remove", index],
      lambda: ["targets", index, *g.maybe("--at-frame", g.number(0, 99))],
      lambda: ["target-add", index, tile, *g.maybe("--offset", g.number(0, 3)), *g.maybe("--phase", g.number(0, 9))],
      lambda: ["target-set", index, g.number(0, 2), *g.maybe("--first", tile), *g.maybe("--offset", g.number(0, 3)),
               *g.maybe("--phase", p.choice(["-", g.number(0, 9)]))],
      lambda: ["target-remove", index, g.number(0, 2)],
      lambda: ["new"],
   ])()
   return ["tileset", str(g.world), p.choice(["fresh", t]) if words == ["new"] else t, *words]


def levels_command(g: Game) -> list[str]:
   """!A `levels` command. @param g  the game @return its words"""
   p = g.pick
   words = p.choice([
      lambda: ["list"],
      lambda: ["reset"],
      lambda: ["rename", g.number(0, 15), p.choice(["top", "all", "level 3", " ", " low "])],
      lambda:
      ["set", g.number(0, 15), "meets",
       p.choice(["all", "same", "[1, 2]", '["level 3", 1]', "[99]", "x", "3"])],
      lambda: ["set", g.number(0, 15), "on_arrive",
               p.choice(["take", "keep", "x", "1"])],
      lambda: ["set", g.number(0, 15), "priority",
               p.choice(["0", "3", "4", "x", "null"])],
   ])()
   return ["levels", str(g.world), *words]


def modes_command(g: Game) -> list[str]:
   """!A `modes` command. @param g  the game @return its words"""
   p = g.pick
   m = g.one(g.modes)
   words = p.choice([
      lambda: ["list"],
      lambda: ["add", p.choice(["glide", " climb ", *g.modes, ""])],
      lambda: ["remove", m, *g.maybe("--force")],
      lambda: ["rename", m, p.choice(["dash", *g.modes, " "]), *g.maybe("--force")],
      lambda: ["move", m, p.choice(["up", "down"])],
      lambda: ["set", m, p.choice(["walk", "run"]), p.choice(["1", "2", "3", "8", "null", "x"])],
      lambda: ["set", m, "first_animation", p.choice(["0", "12", "13", "256", "null"])],
      lambda: ["set", m, "passable", p.choice([json.dumps([g.one(g.behaviors), g.one(g.behaviors)]), "[]", "null",
                                                "normal"])],
      lambda: ["set", m, p.choice(["can_run", "dismount", "bumps", "keeps_moving"]),
               p.choice(["true", "false", "null", "1"])],
      lambda: ["set", m, "turn_frames", p.choice(["0", "8", "256", "null"])],
   ])()
   return ["modes", str(g.world), *words]


def map_field_command(g: Game) -> list[str]:
   """!A `map-field` command. @param g  the game @return its words"""
   p = g.pick
   kinds = {"kind": "object_kinds", "tag": "map_tags", "map-kind": "map_kinds"}
   word = p.choice(list(kinds))
   known = g.kinds[kinds[word]]
   xy = [g.number(-10, 30), g.number(-10, 30)]
   words = p.choice([
      lambda: ["list"],
      lambda: [word, "add", p.choice(["new", " spaced ", "", *known])],
      lambda: [word, "add", p.choice(["dark", "town", "cave", "bush"])],
      lambda: [word, "remove", g.one(known)],
      lambda: [word, "rename", g.one(known), *g.maybe(p.choice(["renamed", *known]))],
      lambda: ["flight", "add", p.choice(["home", "a b", *g.flights]), g.map(), *xy,
               *g.maybe("--label", p.choice(["Home", "x" * 17, ""])), *g.maybe("--facing", p.choice(["up", "x"]))],
      lambda: ["flight", "set", g.one(g.flights), p.choice(["label", "map", "x", "y", "facing"]),
               p.choice(["3", g.map(), "up", "down", ""])],
      lambda: ["flight", "remove", g.one(g.flights)],
      lambda: ["darkness", "list"],
      lambda: ["darkness", "add", g.number(0, 255), g.number(0, 16)],
      lambda: ["darkness", "remove"],
      lambda: ["darkness", "set", g.number(1, 5), p.choice(["lit", "brightness"]), g.number(0, 16)],
      lambda: ["rule", "add"],
      lambda: ["rule", "set", g.number(1, 3), p.choice(["from", "to"]), *g.maybe(g.one(g.kinds["map_kinds"]))],
      lambda: ["rule", "set", g.number(1, 3), p.choice(["out", "in"]), *g.maybe(p.choice(["white", "black", "x"]))],
      lambda: ["rule", "remove", g.number(1, 3)],
      lambda: ["rule", "move", g.number(1, 3), p.choice(["up", "down"])],
      lambda: ["map", g.map(), "darkness", p.choice(["0", "2", "4", "9", "x", ""])],
      lambda: ["map", g.map(), "tags", *g.maybe(",".join([g.one(g.kinds["map_tags"])] * p.randint(1, 2)))],
      lambda: ["map", g.map(), "escape", p.choice(["on", "off", "x"])],
      lambda: ["map", g.map(), "kind", *g.maybe(g.one(g.kinds["map_kinds"]))],
   ])()
   return ["map-field", str(g.world), *words]


def behaviors_command(g: Game) -> list[str]:
   """!A `behaviors` command. @param g  the game @return its words"""
   p = g.pick
   words = p.choice([
      lambda: ["list"],
      lambda: ["add", p.choice(["mud", " ", *g.behaviors])],
      lambda: [
         "set",
         g.one(g.behaviors), *g.maybe("--kind", p.choice(["none", "slide", "ledge", "push", "counter", "x"])), *g.
         maybe("--direction", p.choice(["up", "left", "x"])), *g.maybe(
            "--walls", p.choice(["none", "up,down", "right, left", "up,up", "x"])), *g.maybe(
               "--solid", p.choice(["on", "off", "x"])), *g.maybe(
                  "--passable", p.choice(["every", g.one(g.modes), f"{g.one(g.modes)}, {g.one(g.modes)}", ""]))
      ],
   ])()
   return ["behaviors", str(g.world), *words]


def interactions_command(g: Game) -> list[str]:
   """!An `interactions` command. @param g  the game @return its words"""
   p = g.pick
   conditions = [
      *g.maybe("--facing", p.choice(["up", "down", "-", "x"])), *g.maybe("--vehicle", g.one([*g.modes, "-"])),
      *g.maybe("--flag", "-"), *g.maybe("--same-level", p.choice(["on", "off"])),
      *g.maybe("--after-actions", p.choice(["on", "off"]))
   ]
   words = p.choice([
      lambda: ["list"], lambda: ["check"],
      lambda: ["add", g.one(g.behaviors), g.one(g.scripts, ["read"]), *g.maybe("--at", g.number(0, 5)), *conditions],
      lambda: ["set", g.number(0, 6), *g.maybe("--behavior", g.one(g.behaviors)), *conditions],
      lambda: ["remove", g.number(0, 6)],
      lambda: ["move", g.number(0, 6), p.choice(["up", "down"])],
   ])()
   return ["interactions", str(g.world), *words]


def door_command(g: Game) -> list[str]:
   """!A `door-binding` command. @param g  the game @return its words"""
   p = g.pick
   tileset = g.one([*g.tilesets, "*"])
   metatile = g.one(g.metatiles.get(tileset, ["door"]))
   door = p.choice(["door:HUT", "door:NEW", "HUT", "door:", "door:a b"])
   words = p.choice([
      lambda: ["list"],
      lambda: ["add", tileset, metatile, door],
      lambda: ["set", g.number(0, 2), *g.maybe("--tileset", tileset), *g.maybe("--metatile", metatile),
               *g.maybe("--door", door)],
      lambda: ["remove", g.number(0, 2)],
      lambda: ["cells", g.map(), *g.maybe("--door", door)],
   ])()
   return ["door-binding", str(g.world), *words]


def draw_command(g: Game) -> list[str]:
   """!A `draw-order` command. @param g  the game @return its words"""
   p = g.pick
   field = p.choice(["bias", "row_pixels", "rows", "row_step", "add", "wrap", "elevation_base", "x"])
   words = p.choice([
      lambda: ["show"], lambda: ["reset"],
      lambda: ["set", field, p.choice(["8", "16", "2", "0", "256", "-5", "300", "3"])],
      lambda: ["base", g.number(0, 15), g.number(0, 255)],
      lambda: ["preview", *[p.choice([f"{p.randint(0, 200)}:{p.randint(0, 17)}", "x", "1:2:3"])
                            for _ in range(p.randint(1, 4))]],
   ])()
   return ["draw-order", str(g.world), *words]


## The makers of commands, by their group.
MAKERS = {"world": world_command, "map": map_command, "tileset": tileset_command, "levels": levels_command,
          "modes": modes_command, "map-field": map_field_command, "behaviors": behaviors_command,
          "interactions": interactions_command, "door-binding": door_command, "draw-order": draw_command}


def damage(folder: Path, world: str, pick: random.Random) -> str:
   """!Changes a value somewhere in the world's files.
   @param folder  the game
   @param world   the world file in it
   @param pick    the random choices
   @return what was changed
   """
   path = folder / world
   data = _load(path)
   listed = [str(v) for k in ("maps", "tilesets") for v in (data.get(k) or {}).values()]
   if listed and pick.random() < 0.5:
      path = path.parent / pick.choice(listed)
   data = _load(path)
   at: Any = data
   trail = []
   while isinstance(at, (dict, list)) and at:
      key = pick.choice(list(at)) if isinstance(at, dict) else pick.randrange(len(at))
      trail.append(str(key))
      if not isinstance(at[key], (dict, list)) or not at[key] or pick.random() < 0.3:
         if isinstance(at, dict) and pick.random() < 0.3:
            del at[key]
         else:
            at[key] = pick.choice(DAMAGE)
         break
      at = at[key]
   path.write_text(json.dumps(data, indent=2), encoding="utf-8")
   return f"{path.name}: {'/'.join(trail)}"


def python_run(words: list[str]) -> tuple[int, str, str]:
   """!Runs a command with the Python editor, in this process.
   @param words  the command's words
   @return exit status, output, errors
   """
   from capsule_studio.cli.main import main
   out, err = io.StringIO(), io.StringIO()
   with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
      try:
         status = main(words)
      except SystemExit as e:
         status = int(e.code or 0)
      except Exception as e:   # a crash: any refusal of the native program is as good
         return -1, out.getvalue(), f"{type(e).__name__}: {e}"
   return status, out.getvalue(), err.getvalue()


def native_run(program: str, words: list[str]) -> tuple[int, str, str]:
   """!Runs a command with the native program.
   @param program  the program
   @param words    the command's words
   @return exit status, output, errors
   """
   done = subprocess.run([program, *words], capture_output=True, text=True, stdin=subprocess.DEVNULL, timeout=60)
   return done.returncode, done.stdout, done.stderr


def tree(folder: Path) -> dict[str, bytes]:
   """!The files of a folder. @param folder  it @return their contents by path"""
   return {str(p.relative_to(folder)): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()}


def pixels(data: bytes, bitmap: Any, holder: Path) -> Any:
   """!A picture's pixels. @param data  the PNG @param bitmap  the engine's module @param holder  a folder for a file
   @return them"""
   path = holder / "compare.png"
   path.write_bytes(data)
   return bitmap.read_png(path)


def plain(text: str, folder: Path, status: int) -> str:
   """!Output without what may differ. @param text  it @param folder  the run's copy @param status  exit status
   @return the text"""
   text = text.replace(str(folder), "{game}")
   if status == USAGE_ERROR:
      text = text.strip().rsplit("\n", 1)[-1]
   return "\n".join(line for line in text.split("\n") if not line.endswith(OTHER_AREAS))


def main() -> int:
   """!Compares. @return 0 when all is the same"""
   ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
   ap.add_argument("--engine", type=Path, required=True)
   ap.add_argument("--toolkit", type=Path, required=True)
   ap.add_argument("--native", required=True, help="the program to check")
   ap.add_argument("--rounds", type=int, default=20)
   ap.add_argument("--only", action="append", choices=list(MAKERS), help="only commands of this group")
   ap.add_argument("--seed", type=int, default=1)
   ap.add_argument("--damage", type=float, default=0.0)
   ap.add_argument("--assume-names", action="store_true",
                   help="leave out commands refused for a name of a script, a flag or a variable")
   ap.add_argument("--refusals", action="store_true", help="also count the refusals by their first words")
   ap.add_argument("--game", help="only the world with this text in its path")
   options = ap.parse_args()
   engine = options.engine.resolve()
   os.environ["CAPSULE_ENGINE"] = str(engine)
   sys.dont_write_bytecode = True
   sys.path[:0] = [str(options.toolkit.resolve() / "editor"), str(engine / "tools")]
   import bitmap
   groups = options.only or list(MAKERS)
   games = [game for game in GAMES if (options.game or "") in "/".join(game)]
   refusals: collections.Counter[str] = collections.Counter()
   ran = refused = crashed = found = 0
   for n in range(options.rounds):
      pick = random.Random(f"{options.seed}:{n}")
      with tempfile.TemporaryDirectory(prefix="world-commands-") as name:
         holder = Path(name).resolve()
         folder, world = pick.choice(games)
         roots = [holder / "python", holder / "native"]
         sides = [root / folder for root in roots]
         for part in {folder, SHARED}:
            shutil.copytree(engine / part, roots[0] / part, ignore=shutil.ignore_patterns(*LEFT_OUT))
         what = damage(sides[0], world, pick) if pick.random() < options.damage else ""
         shutil.copytree(roots[0], roots[1])
         for _ in range(COMMANDS):
            words = MAKERS[pick.choice(groups)](Game(sides[0] / world, pick))
            ran += 1
            theirs = python_run(words)
            ours = native_run(options.native, [w.replace(str(roots[0]), str(roots[1])) for w in words])
            if theirs[0] == -1:
               crashed += 1
               shutil.rmtree(roots[1])
               shutil.copytree(roots[0], roots[1])
               continue
            said = theirs[1] + theirs[2]
            if NO_KINDS in said or options.assume_names and any(word in said for word in UNKNOWN_NAMES):
               shutil.rmtree(roots[1])
               shutil.copytree(roots[0], roots[1])
               continue
            refused += theirs[0] != 0
            if theirs[0] != 0:
               refusals[" ".join(words[:1] + plain(said, roots[0], theirs[0]).split()[2:9])] += 1
            differs = []
            if theirs[0] != ours[0]:
               differs.append(f"exit status {ours[0]}, not {theirs[0]}")
            for label, a, b in (("output", theirs[1], ours[1]), ("errors", theirs[2], ours[2])):
               a, b = plain(a, roots[0], theirs[0]), plain(b, roots[1], ours[0])
               if a != b:
                  differs.append(f"{label}:\n      python: {a[:WIDTH]}\n      native: {b[:WIDTH]}")
            files = [tree(root) for root in roots]
            for path in sorted(set(files[0]) | set(files[1])):
               a, b = (side.get(path) for side in files)
               if a == b:
                  continue
               if a and b and path.endswith(".png") and pixels(a, bitmap, holder) == pixels(b, bitmap, holder):
                  continue
               differs.append(f"file {path}: " + ("missing" if b is None else "should not be there" if a is None
                                                  else "other content"))
            if differs:
               found += 1
               if found <= SHOWN:
                  short = " ".join(w.replace(str(roots[0]), "{game}") or "''" for w in words)
                  print(f"round {n} ({folder}, {what or 'sound'}): {short}\n   " + "\n   ".join(differs))
            # Both go on from the same files, whatever the command did.
            if differs:
               shutil.rmtree(roots[1])
               shutil.copytree(roots[0], roots[1])
   for reason, count in refusals.most_common() if options.refusals else []:
      print(f"{count:5} {reason}")
   print(f"{ran} commands: {refused} refused, {crashed} crashed the Python editor, {found} differ")
   return 1 if found else 0


if __name__ == "__main__":
   sys.exit(main())
