#!/usr/bin/env python3
"""!Compares the games ProjectJasper makes with the Python editor's (editor/capsule_studio/core): new games from every
template, copies of the engine's samples, new worlds, and worlds imported into a game, whose names clash and are missing
at random. Both write their files, which must be the same byte for byte.

   python3 jasper/tests/parity/compare_new_game.py --engine ENGINE --probe BUILD/jasper_probe
"""
from __future__ import annotations

import argparse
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

## How Python tells an error of the operating system: a number, the reason and the file.
SYSTEM_ERROR = re.compile(r"\[Errno \d+\] ([^:]+): '([^']+)'")
## The toolkit's folder with the Python editor (this file is in jasper/tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
## The editor's folders the program ships.
SHIPPED = ("templates", "starter_scene")
## Names of games.
NAMES = ("My Game", "", "Größe 2", "2nd quest", "___", "a - b_ c!!",
         "The \"Quoted\" @Name@ with a very long title here",
         "tab\there", "日本", "x" * 40, " spaced  out ", "Straße\\n")
## The engine's folders with worlds to import.
SOURCES = ("apps/sandbox_map", "apps/sandbox_bestiary", "tests/data/maps", "tests/data/map_view", "tests/data/field",
           "tests/data/doors_overrides", "tests/data/field_options", "tests/data/world_tree",
           "tests/data/cell_interactions")
## Lists and objects of a world that lose entries at random.
THINNED = ("behaviors", "encounter_methods", "encounter_conditions", "banner_styles", "locations", "object_kinds",
           "map_tags", "vehicle_classes")
## The folders of the two editors, as long as each other so that messages compare.
PYTHON, JASPER = "python", "jasper"
## Part of the answer when scripts could not be checked because the port lacks the battle data's compilers.
UNREAD = "This version doesn't read"
## Mismatches printed.
MAX_SHOWN = 5
## Characters of an answer printed.
SHOWN_LENGTH = 700


def read(path: Path) -> JsonDict:
   """!Reads a manifest.
   @param path  the file
   @return its data
   """
   return json.loads(path.read_text(encoding="utf-8"))


def write(path: Path, data: JsonDict) -> None:
   """!Writes a manifest.
   @param path  the file
   @param data  its data
   """
   path.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")


def files_of(folder: Path) -> dict[str, bytes]:
   """!Every file in a folder.
   @param folder  the folder
   @return the bytes by path
   """
   return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(folder.rglob("*")) if p.is_file()}


class Comparison:
   """!The rounds, each in a folder of its own for either editor."""

   def __init__(self, engine: Path, folder: Path, seed: int) -> None:
      """!Loads the editor's modules.
      @param engine  the engine checkout
      @param folder  an empty folder
      @param seed    the random source's seed
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      from capsule_studio.core import game_world, project, samples, starter_scene, templates
      ## The modules compared with.
      self.worlds, self.project, self.samples = game_world, project, samples
      ## The modules compared with.
      self.scene, self.templates = starter_scene, templates
      ## The engine and the folder.
      self.engine, self.folder = engine, folder
      ## The random source.
      self.rng = random.Random(seed)
      ## The requests, with the Python editor's answer and the round's folder name.
      self.asked: list[tuple[JsonDict, Any, str]] = []
      program = folder / "program"
      program.mkdir()
      for name in SHIPPED:
         (program / name).symlink_to(EDITOR / "capsule_studio" / name)
      ## The start of every request.
      self.common = {"engine": str(engine), "program": str(program)}

   def round_folder(self) -> tuple[str, Path]:
      """!A new round.
      @return its name, and its folder for the Python editor
      """
      name = str(len(self.asked))
      (self.folder / PYTHON / name).mkdir(parents=True)
      (self.folder / JASPER / name).mkdir(parents=True)
      return name, self.folder / PYTHON / name

   def note(self, request: JsonDict, name: str, work: Callable[[], Any]) -> None:
      """!Runs the Python editor and notes the request for the probe.
      @param request  the request, with the Python editor's paths
      @param name     the round
      @param work     what the Python editor does
      """
      try:
         answer = work()
      except (Exception, SystemExit) as error:   # every refusal, whatever its class
         answer = {"error": str(error)}
      self.asked.append(({**self.common, **request}, answer, name))

   # -- new games -------------------------------------------------------------------------

   def make_games(self) -> None:
      """!A new game from every template, and a copy of every sample, under every name."""
      found, _problems = self.templates.discover()
      samples, _problems = self.samples.discover()
      self.note({"call": "game", "do": "list"}, "none", lambda: [t.label() for t in found] + [s.name for s in samples])
      for name in NAMES:
         self.note({"call": "game", "do": "names", "name": name}, "none",
                   lambda n=name: [self.scene.build_name(n), self.scene.rom_title(n), self.scene.title_text(n)])
      for k, name in enumerate(NAMES):
         one, sample = found[k % len(found)], samples[k % len(samples)]
         number, folder = self.round_folder()
         self.note({"call": "game", "do": "template", "id": one.id, "folder": str(folder / "game"), "name": name},
                   number, lambda f=folder, t=one, n=name:
                   self.templates.new_game(f / "game", t, n or None).relative_to(f / "game").as_posix())
         number, folder = self.round_folder()
         self.note({"call": "game", "do": "sample", "id": sample.id, "folder": str(folder / "game"), "name": name},
                   number, lambda f=folder, s=sample, n=name:
                   self.samples.copy(s, f / "game", n or None).relative_to(f / "game").as_posix())

   # -- worlds ----------------------------------------------------------------------------

   def thin(self, world: JsonDict, share: float) -> None:
      """!Takes entries out of a world.
      @param world  the world, which changes
      @param share  how likely each goes
      """
      for key in THINNED:
         held = world.get(key)
         if isinstance(held, list):
            world[key] = [v for i, v in enumerate(held) if self.rng.random() > share or (i == 0 and key[0] in "bv")]
         elif isinstance(held, dict):
            world[key] = {k: v for k, v in held.items() if self.rng.random() > share}
         if key in world and self.rng.random() < share / 2:
            del world[key]

   def vary_source(self, folder: Path) -> tuple[Path, list[str], list[str]]:
      """!Changes a copy of a world.
      @param folder  its folder
      @return the world file, its maps and its tilesets
      """
      rng = self.rng
      path = next(p for p in (folder / "data/world.json", folder / "world.json") if p.is_file())
      world = read(path)
      world.pop("worlds", None)   # the Python editor leaves imported maps out of a worlds tree
      if rng.random() < 0.3:
         self.thin(world, 0.3)
      maps, tilesets = list(world.get("maps", {})), list(world.get("tilesets", {}))
      if rng.random() < 0.5:
         world["map_groups"] = [{"name": "north", "maps": maps[:1], "groups": [{"name": "deep", "maps": maps[1:2]}]}]
      if rng.random() < 0.2:
         world["elevations"] = [{"name": "ground", "meets": "all", "on_arrive": "take", "priority": 1}]
      for name in list(maps):
         file = path.parent / world["maps"][name]
         data = read(file)
         # The Python editor stops at a map that uses every metatile.
         if data.get("metatiles") == "all":
            maps.remove(name)
            continue
         if isinstance(data.get("tags"), dict):
            del data["tags"]   # the Python editor takes the key "replace" for a tag
         if rng.random() < 0.3:
            data["tags"] = rng.sample(["dark", "wet", "quiet"], 2)
         if rng.random() < 0.2:
            data["location"] = rng.choice(["park", "nowhere", "cave"])
         if rng.random() < 0.2:
            data["area"] = rng.choice(maps)
         if rng.random() < 0.4:
            data["override_sets"] = [{"name": n, "cells": [], **p} for n, p in (
               ("gate", {}), ("bridge", {"persist": {"flag": "NONE"}}),
               ("gate_2", {"persist": {"var": "v", "value": 1}}))]
         for one in data.get("objects", []):
            if isinstance(one, dict) and rng.random() < 0.2:
               one["overrides"] = [{"flag": "A", "facing": "up"}, {"facing": "left"}, {"flag": "B", "script": None}]
         write(file, data)
      write(path, world)
      return path, maps, tilesets

   def vary_target(self, game: Path) -> None:
      """!Changes the game a world is imported into.
      @param game  its folder
      """
      rng, project = self.rng, game / "reference/project.json"
      data = read(project)
      named = data.get("maps")
      # The Python editor leaves imported maps out of a worlds tree.
      if named is not None:
         write(game / named, {k: v for k, v in read(game / named).items() if k != "worlds"})
      choice = rng.random()
      if named is None or choice < 0.2:
         data.pop("maps", None)   # its world stays in the folder without being named
      elif choice < 0.3:
         (game / named).unlink()
      elif choice < 0.4:
         (game / named).write_text("{}", encoding="utf-8")
      else:
         world = read(game / named)
         if rng.random() < 0.5:
            self.thin(world, 0.5)
         if rng.random() < 0.5:
            world.pop("battle", None)
         write(game / named, world)
      if rng.random() < 0.3:
         data.pop("battle", None)
      write(project, data)

   def import_worlds(self, rounds: int) -> None:
      """!Adds worlds to games.
      @param rounds  how many
      """
      rng = self.rng
      games = self.folder / "games"
      for t in self.templates.discover()[0]:
         self.templates.new_game(games / t.id, t)
      for s in self.samples.discover()[0]:
         self.samples.copy(s, games / s.id)
      starts = sorted(games.iterdir())
      for _ in range(rounds):
         number, folder = self.round_folder()
         game, source = folder / "game", folder / "source"
         shutil.copytree(rng.choice(starts), game)
         place = rng.choice(SOURCES)
         if rng.random() < 0.15:
            source = game / "data" / "other"   # a world inside the game is only named
         shutil.copytree(self.engine / place, source)
         world, maps, tilesets = self.vary_source(source)
         self.vary_target(game)
         shutil.rmtree(self.folder / JASPER / number)
         shutil.copytree(folder, self.folder / JASPER / number)
         request: JsonDict = {"call": "add world", "project": str(game / "reference/project.json")}
         if rng.random() < 0.1:
            self.note(request, number, lambda g=game: self.worlds.create(self.open(g)))
            continue
         chosen = rng.sample(maps, rng.randrange(len(maps) + 1))
         sets = rng.sample(tilesets, rng.randrange(2)) if tilesets else []
         self.note({**request, "source": str(world), "maps": chosen, "tilesets": sets}, number,
                   lambda g=game, w=world, m=chosen, s=sets: self.add(g, w, m, s))

   def open(self, game: Path) -> Any:
      """!Opens a game's project manifest.
      @param game  its folder
      @return its document
      """
      return self.project.open_project(game / "reference/project.json")

   def add(self, game: Path, world: Path, maps: list[str], tilesets: list[str]) -> list[Any]:
      """!Adds a world to a game.
      @param game      its folder
      @param world     the world file
      @param maps      maps to import
      @param tilesets  tilesets to import
      @return what the import dialog shows, and what was done
      """
      doc = self.open(game)
      plan = self.worlds.plan(doc, world)
      shown = []
      if plan.action == self.worlds.IMPORT:
         shown = self.preview(self.worlds.target_world(doc, plan), world, maps, tilesets)
      return [shown, self.worlds.run(doc, world, maps, tilesets)]

   def preview(self, target: Any, world: Path, maps: list[str], tilesets: list[str]) -> list[str]:
      """!The lines ui/world_import.py shows for a plan (it needs a window system, so they are made here).
      @param target    the world imported into
      @param world     the other world's file
      @param maps      maps to import
      @param tilesets  tilesets to import
      @return the lines
      """
      from capsule_studio.core import importer
      from capsule_studio.core.world import Project
      plan = importer.plan(target, Project.open(world), maps, tilesets)
      lines = [f"tileset {n}: " + ("already here, reused" if reused
                                   else "imported" + (f" as {new}" if new != n else ""))
               for n, (new, reused) in plan["tilesets"].items()]
      lines += [f"map {n}: imported" + (f" as {new}" if new != n else "") for n, new in plan["maps"].items()]
      added = [("behaviors", plan["behaviors"]), ("vehicle classes", plan["classes"]),
               *((key.replace("_", " "), names) for key, names in plan["names"].items())]
      lines += [f"{what} added: " + ", ".join(names) for what, names in added if names]
      return lines + [n for n in plan["notes"] if "reused" not in n and "imported as" not in n]

   # -- comparing -------------------------------------------------------------------------

   def compare(self, probe: Path) -> int:
      """!Asks the probe the same and compares answers and files.
      @param probe  the probe
      @return process exit status
      """
      python, jasper = f"/{PYTHON}/", f"/{JASPER}/"
      lines = "".join(json.dumps(request).replace(python, jasper) + "\n" for request, _answer, _name in self.asked)
      done = subprocess.run([str(probe.resolve())], input=lines, capture_output=True, text=True, encoding="utf-8",
                            check=False)
      # The probe puts what worked under "ok"
      answers = [found.get("ok", found) for found in map(json.loads, filter(None, done.stdout.split("\n")))]
      if len(answers) != len(self.asked):
         print(f"the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}")
         return 1
      bad, refused, unread = [], 0, 0
      for (request, python_answer, name), answer in zip(self.asked, answers):
         expected = json.dumps(python_answer, ensure_ascii=False).replace(python, jasper)
         expected = SYSTEM_ERROR.sub(r"\2: \1", expected)
         found = json.dumps(answer, ensure_ascii=False)
         refused += '{"error"' in expected
         if UNREAD in found:
            unread += 1
         elif expected != found:
            bad.append((request, name, expected, found))
         elif name != "none":
            ours, theirs = (files_of(self.folder / who / name) for who in (JASPER, PYTHON))
            for path in sorted(set(ours) | set(theirs)):
               if ours.get(path) != theirs.get(path):
                  bad.append((request, f"{name} {path}", str(theirs.get(path)), str(ours.get(path))))
                  break
      print(f"{len(self.asked)} asked, {refused} refused, {unread} with unread battle data, {len(bad)} mismatches")
      for request, name, a, b in bad[:MAX_SHOWN]:
         start = max(0, next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b))) - 60)
         about = {k: v for k, v in request.items() if k not in ("engine", "program")}
         print(f"   round {name}: {about}\n   python:    {a[start:start + SHOWN_LENGTH]}\n"
               f"   jasper:    {b[start:start + SHOWN_LENGTH]}")
      return 1 if bad else 0


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare the games Jasper makes with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=200)
   parser.add_argument("--seed", type=int, default=1)
   options = parser.parse_args()
   with tempfile.TemporaryDirectory() as folder:
      comparison = Comparison(options.engine.resolve(), Path(folder), options.seed)
      comparison.make_games()
      comparison.import_worlds(options.rounds)
      return comparison.compare(options.probe)


if __name__ == "__main__":
   sys.exit(main())
