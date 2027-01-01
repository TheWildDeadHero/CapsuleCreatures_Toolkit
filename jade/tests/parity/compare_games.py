#!/usr/bin/env python3
"""!Compares new games, samples, worlds added to games, upgrades and the read-only JSON view with core/templates.py,
starter_scene.py, starter_world.py, samples.py, game_world.py, json_view.py and the engine's migrate_project.py (see
parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import shutil
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

import parity

## Damaged manifests per round.
RUNS = 120
## Worlds imported into games, in the engine.
WORLDS = ("apps/sandbox_map/data", "tests/data/field", "tests/data/field_options", "tests/data/doors_overrides",
          "tests/data/world_tree", "apps/sandbox_bestiary/data")
## Characters shown of files that differ.
SHOWN = 120
## Names given to new games.
NAMES = ("My Game", "", "7 days", "Ünï çode!", "a_b", "@GAME@ \"x\" \\", "  spaced   out  ", "x" * 40, "___", "日本",
         "né\t1")
## Texts put into manifests of a game.
TEXTS = ("../../outside.json", "../data/x.json", "/etc/hostname", "C:/x", "sub/../../..", "/nowhere", "a/b", "..")
## Upgrade steps: kind, version, key, whether a file is added, the version that comes out.
STEPS = (["capsule.map", 2, "one", False, 3], ["capsule.map", 3, "two", True, 4], ["capsule.world", 1, "w", True, 2],
         ["capsule.world", 1, "w", False, 5], ["capsule.battle", 1, "b", False, 2])


def tree(folder: Path) -> dict[str, str]:
   """!Every file of a folder, with its text. The time of a backup is left out.
   @param folder  the folder
   @return texts by path
   """
   out = {}
   for path in sorted(folder.rglob("*")):
      if path.is_file():
         parts = path.relative_to(folder).parts
         name = "/".join(p for i, p in enumerate(parts) if i == 0 or parts[i - 1] != "upgrade-backups")
         out[name] = path.read_text(encoding="utf-8", errors="replace")
   return out


class Pair:
   """!The same folder twice, one for each side, so both can write."""

   def __init__(self, both: parity.Both) -> None:
      """!Makes the folders.
      @param both  both sides
      """
      ## Both sides.
      self.both = both
      ## The folder of both.
      self.root = Path(tempfile.mkdtemp())
      ## The folder of each side.
      self.python, self.jade = self.root / "python", self.root / "jade"

   def fill(self, make: Callable[[Path], None]) -> None:
      """!Makes the same content on both sides.
      @param make  writes into a folder
      """
      for side in (self.python, self.jade):
         side.mkdir(exist_ok=True)
         make(side)

   def check(self, call: str, python: Callable[[], object], exact: bool = True, **arguments: Any) -> None:
      """!Runs a call that writes on both sides and compares answers and files.
      @param call       the probe
      @param python     the Python call, for the python folder
      @param exact      whether refusals are compared by their text
      @param arguments  the probe's arguments; "@" stands for the jade folder
      """
      arguments = {k: v.replace("@", str(self.jade)) if isinstance(v, str) else v for k, v in arguments.items()}
      names = (str(self.python), str(self.jade))

      def run() -> object:
         try:
            return json.loads(json.dumps(python()).replace(*names))
         except Exception as e:
            raise type(e)(str(e).replace(*names)) from None
      self.both.check(call, run, exact_errors=exact, note=str(arguments), **arguments)
      left, right = tree(self.python), tree(self.jade)
      for name in sorted(set(left) | set(right)):
         a, b = left.get(name), right.get(name)
         if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a or "", b or "")) if x != y), min(len(a or ""), len(b or "")))
            self.both.failures.append(f"{call} {arguments}: file {name} at {at}\n"
                                       f"  python {(a or '-')[at:at + SHOWN]!r}\n"
                                      f"  jade   {(b or '-')[at:at + SHOWN]!r}")

   def close(self) -> None:
      """!Removes the folders."""
      shutil.rmtree(self.root)


def shown_template(t: Any) -> list[Any]:
   """!A template as the probe gives it.
   @param t  the template
   @return its facts
   """
   return [t.id, t.name, t.description, t.version, t.label(), {k: list(v) for k, v in t.parts.items()}]


def shown_sample(s: Any) -> list[Any]:
   """!A sample as the probe gives it.
   @param s  the sample
   @return its facts
   """
   return [s.id, s.name, s.description, s.version, str(s.folder), [[x.template.id, x.to] for x in s.shared]]


def compare_templates(both: parity.Both) -> None:
   """!Compares templates and new games.
   @param both  both sides
   """
   from capsule_studio.core import starter_scene, templates
   for name in NAMES:
      both.check("games.names", lambda n=name: [starter_scene.build_name(n), starter_scene.rom_title(n),
                                                starter_scene.source_text(n)], name=name)

   def found() -> list[Any]:
      out, problems = templates.discover()
      return [[shown_template(t) for t in out], problems]
   both.check("games.templates", found)
   for template in templates.discover()[0]:
      for name in (None, "My Game 2", "7up"):
         for world in (True, False):
            pair = Pair(both)
            pair.check("games.new", lambda t=template, n=name, w=world, p=pair: templates.new_game(
               p.python / "game", t, n, w).relative_to(p.python / "game").as_posix(),
                       folder="@/game", template=template.id, name=name, world=world)
            pair.check("games.new", lambda t=template, p=pair: str(templates.new_game(p.python / "game", t)),
                       folder="@/game", template=template.id, name=None, world=True)
            pair.close()
   good = json.loads((both.engine / "samples/starter/template.json").read_text())
   for _ in range(both.rounds * RUNS):
      data = copy.deepcopy(good)
      both.damage(data)
      pair = Pair(both)

      def make(side: Path, data: Any = data) -> None:
         shutil.copytree(both.engine / "samples/starter", side / "t")
         (side / "t/template.json").write_text(json.dumps(data))
      pair.fill(make)
      parts = both.random.choice([None, None, ["content"], ["logic", "structure"], ["none"]])
      pair.check("games.template", lambda p=pair: shown_template(templates.load(p.python / "t", "plugin", "extra")),
                 path="@/t")
      pair.check("games.apply", lambda p=pair, x=parts: [str(f) for f in templates.apply(
         templates.load(p.python / "t", "plugin"), p.python / "out", x)], path="@/t", folder="@/out", parts=parts)
      pair.close()


def compare_samples(both: parity.Both) -> None:
   """!Compares samples and their copies.
   @param both  both sides
   """
   from capsule_studio.core import samples

   def found() -> list[Any]:
      out, problems = samples.discover()
      return [[shown_sample(s) for s in out], problems]
   both.check("games.samples", found)
   good, _problems = samples.discover()
   for sample in good:
      for name in (None, "Mine!"):
         pair = Pair(both)
         pair.check("games.copy", lambda s=sample, n=name, p=pair: str(samples.copy(s, p.python / "copy", n)),
                    path=str(sample.folder), folder="@/copy", name=name)
         pair.close()
   both.check("games.copy", lambda: samples.copy(good[0], both.engine / "new"), path=str(good[0].folder),
              folder=str(both.engine / "new"))
   manifest = json.loads((good[0].folder / "sample.json").read_text())
   for _ in range(both.rounds * RUNS):
      data = copy.deepcopy(manifest)
      both.damage(data)
      pair = Pair(both)

      def make(side: Path, data: Any = data) -> None:
         (side / "samples").mkdir()
         shutil.copytree(both.engine / "samples/starter", side / "samples/starter")
         app = side / "apps" / good[0].id
         (app / "reference").mkdir(parents=True)
         (app / "reference/project.json").write_text(json.dumps(
            {"schema": "capsule.project/1", "battle": "../../samples/starter/battle.json", "rom": {"title": "X"}}))
         (app / "sample.json").write_text(json.dumps(data))
      pair.fill(make)
      pair.check("games.sample", lambda p=pair: shown_sample(samples.load(p.python / "apps" / good[0].id)),
                 path=f"@/apps/{good[0].id}")
      pair.check("games.copy", lambda p=pair: str(samples.copy(samples.load(p.python / "apps" / good[0].id),
                                                               p.python / "copy")),
                 path=f"@/apps/{good[0].id}", folder="@/copy")
      pair.close()
   pick = both.random.choice
   for _ in range(both.rounds * RUNS):
      project: dict[str, Any] = {"schema": "capsule.project/1", "maps": pick(TEXTS), "list": [pick(TEXTS), 3]}
      if pick([True, False]):
         project["libraries"] = pick([["test_kit"], ["x", 1, None], "battle_kit", "other", {}])
      other = {"deep": {"er": [pick(TEXTS)]}}
      source = f"  # include \"{pick(TEXTS)}\"\n#include <x/../../..>\n#include\"{pick(TEXTS)}\"\n"
      pair = Pair(both)

      def make(side: Path, texts: tuple[Any, ...] = (project, other, source)) -> None:
         (side / "g/reference").mkdir(parents=True)
         (side / "g/build").mkdir()
         (side / "g/build/x.json").write_text("{")
         (side / "g/reference/project.json").write_text(json.dumps(texts[0]))
         (side / "g/reference.json").write_text(json.dumps(texts[1]))
         (side / "g/reference/a.hpp").write_text(texts[2])
      pair.fill(make)
      pair.check("games.outside", lambda p=pair: samples.outside_paths(p.python / "g"), path="@/g")
      pair.close()


def compare_worlds(both: parity.Both) -> None:
   """!Compares worlds made for and added to games.
   @param both  both sides
   """
   from capsule_studio.core import game_world, project
   pick = both.random.choice
   world = {"schema": "capsule.world/1", "id": "w", "maps": {}}

   def add(side: Path, source: str) -> list[Any]:
      doc = project.open_project(side / "g/reference/project.json")
      plan = game_world.plan(doc, source.replace("@", str(side)))
      lines = game_world.run(doc, source.replace("@", str(side)))
      return [plan.action, str(plan.source), str(plan.target), plan.rel, plan.replaces, plan.creates, lines]

   def create(side: Path, start: bool) -> list[str]:
      return game_world.create(project.open_project(side / "g/reference/project.json"), start)
   for _ in range(both.rounds * RUNS):
      manifest: dict[str, Any] = {"schema": "capsule.project/1"}
      for key, values in (("name", ("n", "")),
                          ("maps", ("data/world.json", "data/other.json", "../out.json", "no.json", 3)),
                          ("scripts", ("s.json",)), ("battle", ("data/battle.json", "missing.json"))):
         if pick([True, False]):
            manifest[key] = pick(values)
      if pick([True, False]):
         manifest = dict(reversed(manifest.items()))
      held = pick([world, {"schema": "x"}, {**world, "battle": "battle.json"}, {**world, "battle": "../../b.json"}])
      present = {name: pick([True, False]) for name in ("g/data/world.json", "g/data/other.json", "out.json")}
      pair = Pair(both)

      def make(side: Path, made: tuple[Any, ...] = (manifest, held, present)) -> None:
         (side / "g/reference").mkdir(parents=True)
         (side / "g/data").mkdir()
         (side / "g/data/battle.json").write_text("{}")
         (side / "g/reference/project.json").write_text(json.dumps(made[0]))
         for name, is_there in made[2].items():
            if is_there:
               (side / name).write_text(json.dumps(made[1]))
      pair.fill(make)
      source = pick(["@/g/data/world.json", "@/g/data/other.json", "@/out.json", "@/g/data/battle.json"])
      if pick([True, False]):
         start = pick([True, False])
         pair.check("games.create_world", lambda p=pair, s=start: create(p.python, s),
                    path="@/g/reference/project.json", start=start)
      pair.check("games.add_world", lambda p=pair, s=source: add(p.python, s), exact=False,
                 path="@/g/reference/project.json", source=source)
      pair.close()


def compare_world_imports(both: parity.Both) -> None:
   """!Compares worlds of the engine imported into games that have none, an empty one or another of the engine's.
   @param both  both sides
   """
   from capsule_studio.core import game_world, project
   from capsule_studio.core.world import Project
   empty = {"schema": "capsule.world/1", "id": "w", "maps": {}}

   def add(side: Path, source: Path, maps: list[str] | None, tilesets: list[str]) -> list[Any]:
      doc = project.open_project(side / "g/reference/project.json")
      plan = game_world.plan(doc, source)
      lines = game_world.run(doc, source, maps, tilesets)
      return [plan.action, str(plan.source), str(plan.target), plan.rel, plan.replaces, plan.creates, lines]
   for folder in WORLDS:
      source = both.engine / folder / "world.json"
      world = Project.open(source)
      # The Python editor can't import a map whose dictionary is every metatile, and takes {"replace": tags} for a tag.
      maps = [n for n in world.map_names() if world.map(n).data.get("metatiles") != "all"
              and not isinstance(world.map(n).data.get("tags"), dict)]
      for held in (None, empty, both.random.choice(WORLDS)):
         pair = Pair(both)

         def make(side: Path, held: Any = held) -> None:
            (side / "g/reference").mkdir(parents=True)
            manifest = {"schema": "capsule.project/1", "name": "g",
                        **({} if held is None else {"maps": "data/world.json"})}
            (side / "g/reference/project.json").write_text(json.dumps(manifest))
            if isinstance(held, str):
               shutil.copytree(both.engine / held, side / "g/data")
            elif held is not None:
               (side / "g/data").mkdir()
               (side / "g/data/world.json").write_text(json.dumps(held))
         pair.fill(make)
         chosen = None if maps == world.map_names() else maps
         tilesets = world.tileset_names()[:both.random.randrange(2)]
         pair.check("games.add_world", lambda p=pair, s=source, m=chosen, t=tilesets: add(p.python, s, m, t),
                    path="@/g/reference/project.json", source=str(source), maps=chosen, tilesets=tilesets)
         pair.close()


def compare_upgrades(both: parity.Both) -> None:
   """!Compares upgrades, with steps of this test (there are none yet).
   @param both  both sides
   """
   from capsule_studio.core import upgrades
   tool = upgrades.tool()
   migrations = sys.modules["migrations"]
   pick = both.random.choice

   def run(side: Path, steps: list[Any]) -> list[Any]:
      migrations.load_steps()
      saved = dict(migrations._steps)
      try:
         for kind, version, key, adds, result in steps:
            def upgrade(data: Any, context: Any, made: tuple[Any, ...] = (kind, version, key, adds, result)) -> Any:
               data["schema"] = f"{made[0]}/{made[4]}"
               data[made[2]] = True
               context.note(f"look at {made[2]}")
               if made[3]:
                  context.add_file(f"added_{made[1]}.json", {"of": made[2]})
               return data
            migrations.step(kind, version, "2030.01.01.0000", f"sets {key}")(upgrade)
         found = upgrades.plan(side / "g/reference/project.json")
         return [found.refused, found.lines(), found.notes(), upgrades.describe(found),
                 None if found.refused else upgrades.apply(found) is not None]
      finally:
         migrations._steps.clear()
         migrations._steps.update(saved)
   for _ in range(both.rounds * RUNS):
      steps = []
      for step in STEPS:
         if pick([True, True, False]) and not any(s[:2] == step[:2] for s in steps):
            steps.append(step)
      files = {f"g/{folder}{i}.json": pick(['{"schema": "capsule.map/2", "ü": [1, 2]}', '{"schema": "capsule.world/1"}',
                                           '{"schema": "capsule.battle/1"}', '{"schema": "capsule.map/3"}', "[1]", "{",
                                           '{"schema": "capsule.map/x"}'])
               for i, folder in enumerate(
                  ("", "maps/", "maps/a/", "build/", ".hidden/", "upgrade-backups/", "b/", "c/"))}
      if pick([True, False, False]):
         files["g/maps/added_3.json"] = "{}"
      pair = Pair(both)

      def make(side: Path, files: dict[str, str] = files) -> None:
         (side / "g/reference").mkdir(parents=True)
         (side / "g/reference/project.json").write_text("{}")
         for name, text in files.items():
            (side / name).parent.mkdir(parents=True, exist_ok=True)
            (side / name).write_text(text)
      pair.fill(make)
      pair.check("games.upgrade", lambda p=pair, s=steps: run(p.python, s), path="@/g/reference/project.json",
                 steps=steps)
      pair.close()


def compare_json(both: parity.Both) -> None:
   """!Compares the read-only view of JSON files.
   @param both  both sides
   """
   from capsule_studio.core import json_view

   def walk(value: Any) -> list[Any]:
      return [[name, json_view.describe(v),
               walk(v) if isinstance(v, json_view.Chunk) or json_view.is_container(v) else None]
              for name, v in json_view.children(value)]

   def view(path: Path) -> list[Any]:
      f = json_view.open_file(path)
      return [f.banner(), walk(f.data)]
   with tempfile.TemporaryDirectory() as folder:
      made = Path(folder) / "made.json"
      made.write_text(json.dumps({"schema": "other/1", "long": list(range(401)), "text": "ü" * 90, "e": [], "o": {},
                                  "keys": {str(i): i / 3 for i in range(200)},
                                  "many": {str(i): None for i in range(201)}}))
      top = Path(folder) / "top.json"
      top.write_text("[1, true]")
      bad = Path(folder) / "bad.json"
      bad.write_text("{")
      for path in (made, top, bad, Path(folder) / "none.json", both.engine / "samples/starter/battle.json"):
         both.check("games.json", lambda p=path: view(p), exact_errors=False, path=str(path))


def compare(both: parity.Both) -> None:
   """!Runs every comparison.
   @param both  both sides
   """
   compare_templates(both)
   compare_samples(both)
   compare_worlds(both)
   compare_world_imports(both)
   compare_upgrades(both)
   compare_json(both)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
