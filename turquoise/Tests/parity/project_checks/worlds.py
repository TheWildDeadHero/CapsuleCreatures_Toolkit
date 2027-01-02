"""!Worlds: a new one for a game, one added to a game, and maps imported from another world, with everything the maps
name. The worlds are made up; the engine's own sample world is imported too."""
from __future__ import annotations

import json
import random
import struct
import zlib
from pathlib import Path
from typing import Any

from .case import HERE, Case, JsonDict, dumped, spoiled
from .games import seen

## Names both worlds draw from, so that some are in both.
MAPS = ("town", "route", "cave", "house", "route_2")
TILESETS = ("base", "ground", "indoor")
BEHAVIORS = ("normal", "grass", "water", "ice")
MODES = ("foot", "bike", "surf", "dive", "glide")
TAGS = ("dark", "windy", "wet")
KINDS = ("tree", "rock", "person")
SCRIPTS = ("greet", "fight", "sleep")
FLAGS = ("met", "won")
VARIABLES = ("count", "stage")
METHODS = ("step", "rod", "headbutt")
CONDITIONS = ("night", "rain", "event")
LOCATIONS = ("town_area", "coast", "peak")
STYLES = ("wood", "stone")
GROUPS = ("north", "south", "inner")
## Names a world's files may give that nothing has.
ODD = "odd"
## Cells along a chunk's side.
CHUNK = 8
## A painted cell that can be walked on, one that can't, and one that isn't painted.
CELLS = (0, 1 << 16, None)


def _png(color: tuple[int, int, int], size: int = 8) -> bytes:
   """!A picture of one color.
   @param color  red, green and blue
   @param size   its sides
   @return the PNG file
   """
   def part(kind: bytes, data: bytes) -> bytes:
      return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
   rows = (b"\0" + bytes((*color, 255)) * size) * size
   return b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", size, size, 8, 6, 0, 0, 0)) + \
      part(b"IDAT", zlib.compress(rows)) + part(b"IEND", b"")


def _some(rng: random.Random, names: tuple[str, ...], least: int = 0) -> list[str]:
   """!Some of a list of names.
   @param rng    the random source
   @param names  the names
   @param least  the fewest
   @return them
   """
   return rng.sample(names, rng.randint(least, len(names)))


def _pick(rng: random.Random, names: Any) -> str:
   """!One of a list of names, sometimes one nothing has.
   @param rng    the random source
   @param names  the names
   @return it
   """
   return rng.choice(list(names)) if names and rng.random() < 0.9 else ODD


def _tileset(rng: random.Random, name: str) -> tuple[JsonDict, dict[str, bytes]]:
   """!A tileset with its pictures.
   @param rng   the random source
   @param name  its name
   @return its manifest and the pictures by their paths beside it
   """
   sheets, images = [], {}
   for i in range(rng.randint(0, 2)):
      file = rng.choice(("sheets/a.png", f"sheets/{name}.png", "b.png"))
      images[file] = _png((rng.randrange(2) * 200, 0, 0))
      sheets.append({"name": f"s{i}", "image": file})
   return {"schema": "capsule.tileset/2", "id": name, "sheets": sheets, "metatiles": [{"name": "m0"}, {"name": "m1"}],
           **({"editor": {"note": rng.randrange(3)}} if rng.random() < 0.3 else {})}, images


def _object(rng: random.Random, k: int) -> JsonDict:
   """!A map object that names scripts, flags and variables in the ways objects can.
   @param rng  the random source
   @param k    its number
   @return it
   """
   o: JsonDict = {"name": f"o{k}", "at": [k, 1], "sprite": "sprite:NPC"}
   if rng.random() < 0.3:
      o["script"] = _pick(rng, SCRIPTS)
   if rng.random() < 0.2:
      o["flag"] = _pick(rng, FLAGS)
   if rng.random() < 0.3:
      o["kind"] = _pick(rng, KINDS)
   if rng.random() < 0.2:
      o["route"] = {"steps": rng.choice((["up", f"set {_pick(rng, FLAGS)}"], [f"clear {_pick(rng, FLAGS)}"],
                                         ["wait 3"]))}
   if rng.random() < 0.2:
      o["spotter"] = {"sight": 3, "until": _pick(rng, FLAGS)}
   if rng.random() < 0.3:
      o["pages"] = [{"when": {"var": _pick(rng, VARIABLES), "value": 1}, "script": _pick(rng, SCRIPTS)}]
   if rng.random() < 0.3:
      o["overrides"] = [{"flag": _pick(rng, FLAGS), "facing": "up"}, {"facing": "left"}, {"flag": _pick(rng, FLAGS)}]
   return o


def _map(rng: random.Random, name: str, maps: list[str], tilesets: list[str], behaviors: list[str]) -> JsonDict:
   """!A map.
   @param rng        the random source
   @param name       its name
   @param maps       the world's maps
   @param tilesets   the world's tilesets
   @param behaviors  the world's behaviors
   @return its manifest
   """
   used = rng.sample(tilesets, rng.randint(0, len(tilesets)))
   m: JsonDict = {"schema": "capsule.map/2", "id": name, "layers": [{"bg": 3, "priority": 3, "content": "tilemap"}],
                  "metatiles": [f"{t}/m{rng.randrange(2)}" for t in used],
                  "chunks": [{"at": [rng.randint(-2, 2), rng.randint(-2, 2)],
                              "cells": [[rng.choice(CELLS) for _ in range(CHUNK)] for _ in range(CHUNK)],
                              "layers": [[[0] * CHUNK] * CHUNK]} for _ in range(rng.randint(0, 2))]}
   if rng.random() < 0.7:
      m["tilesets"] = used
   if rng.random() < 0.6:
      m["behaviors"] = rng.sample(behaviors, rng.randint(0, len(behaviors)))
   events: JsonDict = {}
   if rng.random() < 0.6:
      events["warps"] = [{"at": [i, 0], "to": _pick(rng, maps),
                          "warp": rng.randrange(3)} for i in range(rng.randint(0, 3))]
   if rng.random() < 0.4:
      events["triggers"] = [{"at": [0, 0], "script": _pick(rng, SCRIPTS), **({"var": _pick(rng, VARIABLES)}
                                                                             if rng.random() < 0.5 else {})}]
   if rng.random() < 0.4:
      events["signs"] = [{"at": [0, 1], "script": _pick(rng, SCRIPTS), "flag": rng.choice((None, *FLAGS))}]
   if events or rng.random() < 0.1:
      m["events"] = events
   if rng.random() < 0.6:
      m["objects"] = [_object(rng, k) for k in range(rng.randint(0, 3))]
   if rng.random() < 0.3:
      m["area"] = _pick(rng, maps)
   if rng.random() < 0.4:
      m["tags"] = _some(rng, TAGS)
   if rng.random() < 0.5:
      m["location"] = _pick(rng, LOCATIONS)
   if rng.random() < 0.3:
      kinds = ({"flag": _pick(rng, FLAGS)}, {"var": _pick(rng, VARIABLES), "value": 2}, None)
      m["override_sets"] = [{"name": n, **({"persist": p} if (p := rng.choice(kinds)) else {}), "cells": []}
                            for n in _some(rng, ("bridge", "door"), 1)]
   return m


def _table(rng: random.Random, shared: list[str]) -> JsonDict:
   """!An encounter table.
   @param rng     the random source
   @param shared  the names of the shared tables
   @return it
   """
   t: JsonDict = {"slot": 0, "method": _pick(rng, METHODS)}
   if shared and rng.random() < 0.4:
      t["table"] = _pick(rng, shared)
      if rng.random() < 0.5:
         t["rate"] = "1/5"
      return t
   return t | {"rate": "1/8", "entries": [_entry(rng) for _ in range(rng.randint(0, 2))]}


def _entry(rng: random.Random) -> JsonDict:
   """!An entry of an encounter table.
   @param rng  the random source
   @return it
   """
   e: JsonDict = {"species": "A", "levels": [2, 4], "weight": 1}
   if rng.random() < 0.3:
      e["requires"] = _some(rng, CONDITIONS)
   if rng.random() < 0.2:
      e["excludes"] = _some(rng, CONDITIONS)
   if rng.random() < 0.3:
      e["modifiers"] = [{"when": rng.choice(CONDITIONS), "multiply": 2}]
   return e


def _put_encounters(rng: random.Random, folder: str, world: JsonDict, maps: dict[str, JsonDict],
                    files: dict[str, str | bytes]) -> None:
   """!Gives some maps encounter tables.
   @param rng     the random source
   @param folder  the world's folder
   @param world   its manifest (changed)
   @param maps    its maps (changed)
   @param files   its files (added to)
   """
   shared = _some(rng, ("common", "rare")) if rng.random() < 0.6 else []
   if shared:
      world["encounter_tables"] = "encounters/shared.json"
      files[f"{folder}/encounters/shared.json"] = dumped({
         "schema": "capsule.encounters/1", "id": "shared",
         "tables": [{"name": n, "rate": "1/9", "entries": [_entry(rng)]} for n in shared]})
   if rng.random() < 0.6:
      world["encounter_methods"] = [{"name": n, "trigger": rng.choice(("step", "script")),
                                     **({"vehicles": _some(rng, MODES[:3])} if rng.random() < 0.3 else {})}
                                    for n in _some(rng, METHODS, 1)]
   if rng.random() < 0.5:
      world["encounter_conditions"] = _some(rng, CONDITIONS)
   if rng.random() < 0.4:
      world["battle"] = rng.choice(("battle.json", "../battle/battle.json"))
   for name, data in maps.items():
      if rng.random() < 0.5:
         data["encounters"] = f"../encounters/{name}.json"
         files[f"{folder}/encounters/{name}.json"] = dumped({"schema": "capsule.encounters/1", "id": name, "tables": [
            _table(rng, shared) for _ in range(rng.randint(0, 2))]})


def _put_groups(rng: random.Random, world: JsonDict, maps: list[str]) -> None:
   """!Puts some maps in groups.
   @param rng    the random source
   @param world  the manifest (changed)
   @param maps   the maps
   """
   left = list(maps)

   def groups(depth: int) -> list[JsonDict]:
      out = []
      for name in _some(rng, GROUPS, 1):
         group: JsonDict = {"name": name, "maps": [left.pop() for _ in range(rng.randint(0, len(left)))]}
         if depth and rng.random() < 0.5:
            group["groups"] = groups(depth - 1)
         out.append(group)
      return out
   world["map_groups"] = groups(2)


def _put_locations(rng: random.Random, world: JsonDict) -> None:
   """!Gives a world locations.
   @param rng    the random source
   @param world  the manifest (changed)
   """
   styles = _some(rng, STYLES)
   if styles:
      world["banner_styles"] = {n: {"ink": rng.choice(("#ffffff", "#000000")),
                                    **({"frame": "art/frame.png"} if rng.random() < 0.5 else {})} for n in styles}
   places: JsonDict = {}
   for key in _some(rng, LOCATIONS, 1):
      places[key] = {"name": key.title()}
      if rng.random() < 0.6:
         places[key]["banner"] = _pick(rng, STYLES)
      if rng.random() < 0.4:
         when = rng.choice(({}, {"when": "rain"}, {"when": _some(rng, CONDITIONS, 1)}))
         places[key]["preview"] = {"show": "first", "sequences": [{"sequence": "../show/a.json", **when}]}
   world["locations"] = places


def world(rng: random.Random, folder: str) -> dict[str, str | bytes]:
   """!A made-up world.
   @param rng     the random source
   @param folder  its folder
   @return its files
   """
   files: dict[str, str | bytes] = {}
   (maps, tilesets), behaviors = (_some(rng, MAPS), _some(rng, TILESETS)), _some(rng, BEHAVIORS, 1)
   modes = MODES[:rng.randint(1, len(MODES))]
   data: JsonDict = {"schema": "capsule.world/1", "id": "w"}
   if rng.random() < 0.8:
      data["vehicle_classes"] = [m if rng.random() < 0.7 else {"name": m, "speeds": {"walk": 2}} for m in modes]
   data["behaviors"] = [{"name": b, **({"passable": _some(rng, modes)} if rng.random() < 0.5 else {})}
                        for b in behaviors]
   data["tilesets"] = {t: f"tilesets/{t}.json" for t in tilesets}
   data["maps"] = {m: f"maps/{m}.json" for m in maps}
   if maps and rng.random() < 0.7:
      data["start"] = {"map": maps[0], "x": 1, "y": 1, "facing": "up"}
   if rng.random() < 0.3:
      data["elevation_priority"] = rng.choice(([2] * 16, [1] * 16))
   if rng.random() < 0.4:
      data["map_tags"] = _some(rng, TAGS)
   if rng.random() < 0.4:
      data["object_kinds"] = _some(rng, KINDS)
   for t in tilesets:
      manifest, images = _tileset(rng, t)
      files[f"{folder}/tilesets/{t}.json"] = dumped(manifest)
      files.update({f"{folder}/tilesets/{f}": i for f, i in images.items() if rng.random() < 0.95})
   made = {m: _map(rng, m, maps, tilesets, behaviors) for m in maps}
   if rng.random() < 0.6:
      _put_encounters(rng, folder, data, made, files)
   if rng.random() < 0.5:
      _put_groups(rng, data, maps)
   if rng.random() < 0.6:
      _put_locations(rng, data)
   if rng.random() < 0.6:
      data["scripts"] = "scripts/scripts.json"
      files[f"{folder}/scripts/scripts.json"] = dumped({"schema": "capsule.scripts/1", "sources": ["a.cscript"]})
      files[f"{folder}/scripts/a.cscript"] = "\n".join(
         [f"flag {f};" for f in _some(rng, FLAGS)] + [f"var {v} : u8 0..9;" for v in _some(rng, VARIABLES)] +
         [f"script {s} {{\n   end;\n}}" for s in _some(rng, SCRIPTS, 1)])
   files.update({f"{folder}/maps/{m}.json": dumped(d) for m, d in made.items()})
   files[f"{folder}/world.json"] = json.dumps(data, indent=2)
   return files


def cases(rng: random.Random, count: int, engine: Path) -> list[Case]:
   """!The cases.
   @param rng     the random source
   @param count   how many
   @param engine  the engine's folder
   @return them
   """
   from capsule_studio.core import game_world, importer
   from capsule_studio.core.project import open_project
   from capsule_studio.core.world import Project

   def imported(folder: Path, source: str, maps: list[str], tilesets: list[str]) -> list[str]:
      """!Imports into a world and saves it."""
      into = Project.open(folder / "world/world.json")
      lines = importer.run(into, Project.open(Path(source) if source.startswith("/") else folder / source), maps,
                           tilesets)
      into.save_all()
      return lines

   def added(folder: Path, source: str, maps: list[str] | None, tilesets: list[str]) -> Any:
      """!Adds a world to a game."""
      path = Path(source) if source.startswith("/") else folder / source
      plan = game_world.plan(open_project(folder / "game/reference/project.json"), path)
      lines = game_world.run(open_project(folder / "game/reference/project.json"), path, maps, tilesets)
      return [plan.action, plan.rel, plan.replaces, plan.creates, lines]

   def created(folder: Path, starter: bool) -> list[str]:
      """!Makes a game's world."""
      return game_world.create(open_project(folder / "game/reference/project.json"), starter)

   sandbox = game_world.sandbox_world()
   made = []
   for _ in range(count):
      way = rng.random()
      maps = _some(rng, MAPS) if rng.random() < 0.8 else None
      files = world(rng, "other")
      listed = list(json.loads(files["other/world.json"])["maps"])
      known = [m for m in (maps or []) if m in listed or rng.random() < 0.03]
      tilesets = [t for t in _some(rng, TILESETS) if f"other/tilesets/{t}.json" in files and rng.random() < 0.4]
      if way < 0.6:
         files |= world(rng, "world")
         source = str(sandbox) if sandbox and rng.random() < 0.05 else "other/world.json"
         chosen = list(json.loads(Path(source).read_text())["maps"])[:3] if source.startswith("/") else known
         values = {"world": HERE + "world/world.json", "source": source if source.startswith("/") else HERE + source,
                   "maps": chosen, "tilesets": [] if source.startswith("/") else tilesets}
         made.append(Case("import", values, lambda f, s=source, m=chosen, t=values["tilesets"]: imported(f, s, m, t),
                          files, seen))
         continue
      project = {"schema": "capsule.project/1", "name": rng.choice(("Test", ""))}
      if rng.random() < 0.6:
         project["maps"] = rng.choice(("data/world.json", "data/none.json", "../other/world.json"))
      if rng.random() < 0.6:
         project["battle"] = "data/battle.json"
         files["game/data/battle.json"] = dumped({"schema": "capsule.battle/1"})
      if rng.random() < 0.05:
         project = spoiled(rng, project)
         if not isinstance(project.get("name", ""), str):   # Python makes it the new world's id
            del project["name"]
      files["game/reference/project.json"] = dumped(project)
      if rng.random() < 0.5:
         files |= world(rng, "game/data")
      if rng.random() < 0.2:
         files["game/data/world.json"] = "{"
      if way < 0.7:
         starter = rng.random() < 0.5
         made.append(Case("create world", {"project": HERE + "game/reference/project.json", "starter": starter},
                          lambda f, s=starter: created(f, s), files, seen))
      else:
         source = rng.choice(("other/world.json", "other/world.json", "game/data/world.json", "game/none.json"))
         given = known if maps is not None else None
         made.append(Case("add world", {"project": HERE + "game/reference/project.json", "source": HERE + source,
                                        "maps": given, "tilesets": tilesets},
                          lambda f, s=source, m=given, t=tilesets: added(f, s, m, t), files, seen))
   return made
