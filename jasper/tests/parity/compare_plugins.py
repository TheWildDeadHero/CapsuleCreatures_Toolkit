#!/usr/bin/env python3
"""!Compares plugin manifests, connector blocks and the plugins' data in a game with plugins/manifest.py, versions.py,
loader.py, core/plugin_data.py and the engine's connectors.py (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import random
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## The sample plugin's id.
PLUGIN = "sample.party_moods"
## Schemas per round.
SCHEMAS = 150
## Edit runs per round, and steps in each.
RUNS = 12
STEPS = 40
## Versions and pieces of requirements.
VERSIONS = ("2026.01.01.0000", "2026.12.31.1439", "2026.12.31.1440", "2025.02.29.0000", "2024.02.29.0001", "2026.1.1.0",
            "", "2026.13.01.0000", " 2026.01.01.0000", "2026.01.01.0000\n", "x")
REQUIREMENTS = (">=2026.01.01.0000", "<2027.01.01.0000", " == 2026.01.01.0000 ", ">2026.01.01.0000",
                "<=2025.12.31.0000",
                "2026.01.01.0000", "", "~=2026.01.01.0000", ">=2026.01.01", ">= x")
## Values put into manifests.
VALUES = (None, "", "x", "sample.other", "A.b", "a.b.c", 0, 1, 2, 3, 4, True, 2.0, [], {}, ["a.b"], ["a", 1],
          {"module": "a.b"},
          {"module": 1}, {"plugins": ["sample.other"]}, {"plugins": "x"}, {"capsule_studio": ">=2026.01.01.0000"},
          {"capsule_studio": ">=2099.01.01.0000"}, {"capsule_studio": "x"}, {"other": 1})
## Manifest keys that are changed.
KEYS = ("schema", "id", "version", "api", "requires", "extension", "connector", "pure_python_deps", "title", "cli",
        "extra")
## Values tried in blocks.
BLOCK_VALUES = (None, True, False, 0, 1, -5, 21, 3.5, 1e30, "", "calm", "angry", "nobody", "x" * 9, "\U0001f600é", [],
                [1, "a"],
                {}, {"a": 1}, [[]], 10**20)


def write(path: Path, value: object) -> None:
   """!Writes a JSON file.
   @param path   the file
   @param value  its value
   """
   path.parent.mkdir(parents=True, exist_ok=True)
   path.write_text(json.dumps(value, indent=2), encoding="utf-8")


def without_required(value: Any) -> Any:
   """!A completed block without the fields that must be given and are not (each holds a bare object).
   @param value  the block
   @return the block
   """
   if isinstance(value, dict):
      return {k: without_required(v) for k, v in value.items() if type(v) is not object}
   return value


def random_field(c: Any, r: random.Random, depth: int) -> Any:
   """!A connector field.
   @param c      the engine's connectors module
   @param r      random numbers
   @param depth  how deep it may nest
   @return connectors.Field
   """
   spec = c.ConnectorSpec("a.b")
   given: dict[str, Any] = {} if r.random() < 0.4 else {"default": r.choice(BLOCK_VALUES)}
   kind = r.randrange(9 if depth else 7)
   if kind == 0:
      return spec.integer(-3, 20, **given)
   if kind == 1:
      return spec.number(-1.5, 20, **given)
   if kind == 2:
      return spec.boolean(**given)
   if kind == 3:
      return spec.choice("calm", "angry", **given)
   if kind == 4:
      return spec.text(5, **given)
   if kind == 5:
      return spec.ref(r.choice(("party", "move", "map")), **given)
   if kind == 6:
      return spec.json(**given)
   if kind == 7:
      return spec.list_of(random_field(c, r, depth - 1), 2, **given)
   return random_block(c, r, depth - 1)


def random_block(c: Any, r: random.Random, depth: int) -> Any:
   """!A connector block.
   @param c      the engine's connectors module
   @param r      random numbers
   @param depth  how deep it may nest
   @return connectors.Block
   """
   return c.ConnectorSpec("a.b").block({f"f{n}": random_field(c, r, depth) for n in range(r.randint(0, 4))})


def random_value(r: random.Random, field: dict[str, Any]) -> Any:
   """!A value for a field, more often right than wrong.
   @param r      random numbers
   @param field  its description
   @return the value
   """
   if r.random() < 0.15:
      return copy.deepcopy(r.choice(BLOCK_VALUES))
   if field["type"] == "block":
      out = {k: random_value(r, f) for k, f in field["fields"].items() if r.random() < 0.8}
      return {**out, "odd": 1, "Odd": 2} if r.random() < 0.05 else out
   if field["type"] == "list":
      return [random_value(r, field["item"]) for _ in range(r.randint(0, 3))]
   return {"integer": r.randint(-5, 25), "number": r.choice((0, 1.25, 20.0, 21.5)), "boolean": True, "choice": "calm",
           "text": r.choice(("", "abc", "abcdefg")), "ref": r.choice(("Zed", "")), "json": [1]}[field["type"]]


def compare_blocks(both: parity.Both, c: Any) -> None:
   """!Checks, defaults and references of blocks.
   @param both  both sides
   @param c     the engine's connectors module
   """
   from capsule_studio.core import plugin_data

   class Schema(plugin_data.PluginData):
      """!Only the part of PluginData that reads a schema."""

      def schema(self, plugin_id: str, attach: str) -> dict[str, Any]:
         """!See PluginData.schema().
         @param plugin_id  unused
         @param attach     unused
         @return the block's description
         """
         return block.describe()

   for _ in range(SCHEMAS * both.rounds):
      block = random_block(c, both.random, 2)
      described = block.describe()
      value = random_value(both.random, described)
      where = both.random.choice(("party a.b", ""))
      kind = both.random.choice(("party", "move", "map"))
      starts = Schema("/x/reference/project.json", plugin_data.FileStore())
      both.check("plugins.block", lambda: [
         block.check(value, where),
         without_required(block.complete(value)) if isinstance(value, dict) else None,
         starts.new_block("", ""), [list(p) for p in plugin_data.reference_paths(described, kind)]],
         note=json.dumps(described), schema=described, value=value, where=where, kind=kind)


def compare_manifests(both: parity.Both, folder: Path) -> None:
   """!Versions, manifests and lists of plugins.
   @param both    both sides
   @param folder  a folder for the plugins
   """
   from capsule_studio.plugins import loader, manifest, registry, versions
   for version in VERSIONS:
      for requirement in REQUIREMENTS:
         both.check("plugins.satisfies", lambda v=version, q=requirement: versions.satisfies(v, q), version=version,
                    requirement=requirement)
   for _ in range(RUNS * both.rounds):
      requirement = ",".join(both.random.choices(REQUIREMENTS[:5], k=both.random.randint(1, 3)))
      both.check("plugins.satisfies", lambda q=requirement: versions.satisfies(VERSIONS[1], q), version=VERSIONS[1],
                 requirement=requirement)
   sample = both.engine / "samples/plugins/party_moods"
   good = json.loads((sample / "plugin.json").read_text())

   def shown(at: Path) -> list[Any]:
      info = manifest.PluginInfo.read(at)
      return [str(info.folder), info.id, info.version, info.api, info.requires_studio or None, info.requires_plugins,
              info.extension, info.connector, info.title if isinstance(info.title, str) else info.id]

   place = folder / "one"
   for n, (key, value) in enumerate((k, v) for k in KEYS for v in VALUES):
      write(place / f"p{n}/plugin.json", {**good, key: value})
      both.check("plugins.manifest", lambda at=place / f"p{n}": shown(at), note=f"{key}: {value}",
                 folder=str(place / f"p{n}"))
   for n, text in enumerate(("", "[]", "{", "3", '{"schema": "capsule.plugin/1"}')):
      (place / f"t{n}").mkdir()
      (place / f"t{n}/plugin.json").write_text(text)
      both.check("plugins.manifest", lambda at=place / f"t{n}": shown(at), exact_errors=text in ("[]", "3"),
                 folder=str(place / f"t{n}"))
   both.check("plugins.manifest", lambda: shown(place / "none"), folder=str(place / "none"))

   for n in range(RUNS * both.rounds):
      game = folder / f"list{n}"
      names = []
      for i in range(both.random.randint(1, 4)):
         shutil.copytree(sample, game / f"plug{i}")
         changes: dict[str, Any] = {"id": both.random.choice((PLUGIN, "sample.other", f"sample.p{i}"))}
         if both.random.random() < 0.4:
            changes["requires"] = both.random.choice(VALUES[-6:])
         if both.random.random() < 0.3:
            changes["api"] = both.random.randint(1, 5)
         write(game / f"plug{i}/plugin.json", {**good, **changes})
         names.append(f"plug{i}")
      project = game / "reference/project.json"
      write(project, {"schema": "capsule.project/1", "plugins": names + ["missing"] * (n % 2)})

      def problems(project: Path = project, names: list[str] = names) -> list[Any]:
         reg = registry.Registry()
         loader.load_game_plugins(reg, None, project_path=project)
         by_folder = dict(reg.errors)
         listed = json.loads(project.read_text())["plugins"]
         return [[str(project.parent.parent / p), by_folder.get(str(project.parent.parent / p))] for p in listed]
      both.check("plugins.all", problems, note=project.read_text(), project=str(project))


def make_game(folder: Path, engine: Path) -> tuple[Path, list[str]]:
   """!A game with the sample plugin, a bestiary and a cell with data.
   @param folder  where it goes
   @param engine  the engine
   @return (project manifest, the opponents)
   """
   from capsule_studio.core import templates
   starter = next(t for t in templates.discover()[0] if t.id == "starter")
   templates.new_game(folder, starter, "Moody")
   shutil.copytree(engine / "samples/plugins/party_moods", folder / "moods")
   project = folder / "reference/project.json"
   data = json.loads(project.read_text())
   write(project, {**data, "plugins": ["moods"], "bestiary": "data/bestiary.json"})
   write(folder / "data/bestiary.json", {"schema": "capsule.bestiary/1", "areas": [{"name": "Shore"}, {"name": 3}, 4]})
   return project, [p["name"] for p in json.loads((folder / data["battle"]).read_text())["parties"]]


def compare_data(both: parity.Both, c: Any, folder: Path) -> None:
   """!Records, blocks, changes and renames in a game.
   @param both    both sides
   @param c       the engine's connectors module
   @param folder  a folder for the game
   """
   from capsule_studio.core import plugin_data
   from capsule_studio.core.document import DocumentError
   project, parties = make_game(folder / "game", both.engine)
   described = [{"id": PLUGIN, "title": c.load_plugin(folder / "game/moods").title,
                 "points": c.load_plugin(folder / "game/moods").spec.describe()}]
   both.check("plugins.ask", lambda: [[described, None], [[], None]], project=str(project),
              calls=[["connectors", {"folders": [str(folder / "game/moods")]}], ["check", {}]])
   r = both.random
   maps = list(json.loads((folder / "game/data/world.json").read_text())["maps"])

   def name_for(point: str) -> str:
      if point == "cell":
         return r.choice((*(f"{m}@{r.randint(-2, 3)},{r.randint(-2, 3)}" for m in maps), "nowhere@1,2", "x", "a@1",
                          f"{maps[0]}@ 1,+2", f"{maps[0]}@1,2,3"))
      return r.choice((*maps, "nowhere") if point == "map" else (*parties, "Nobody", "it's"))

   def block_for(point: str) -> Any:
      if r.random() < 0.2:
         return None
      mood = r.choice(("calm", "angry", "loud", 3))
      if point == "map":
         return {"music_mood": mood}
      return {"mood": mood} if point == "cell" else {
         "mood": mood, **({"bonus": r.randint(0, 25)} if r.random() < 0.5 else {}),
         **({"rival": r.choice((*parties, None))} if r.random() < 0.7 else {})}

   def step() -> list[Any]:
      point = r.choice(("party", "map", "cell"))
      kind = r.randrange(8)
      if kind == 0:
         return ["targets", r.choice((*c.ATTACH_POINTS, "nothing"))]
      if kind == 1:
         return ["names", r.choice(("party", "map", "species", "move", "item", "presenter", "asset"))]
      if kind == 2:
         return ["records", PLUGIN, r.choice(("party", "map", "cell"))]
      if kind == 3:
         return ["get", PLUGIN, point, name_for(point)]
      if kind == 4:
         return ["apply", PLUGIN, [[p, name_for(p), block_for(p)] for p in r.choices(("party", "map", "cell"), k=2)]]
      if kind == 5:
         return ["rename", r.choice(("party", "map")), r.choice(parties), r.choice((None, *parties, "Zed"))]
      return ["set", r.choice((PLUGIN,) * 9 + ("a.b",)), r.choice((point,) * 9 + ("asset",)), name_for(point),
              block_for(point)]

   def run(steps: list[list[Any]]) -> list[Any]:
      data, store = plugin_data.for_files(project)
      fmt = type("Format", (), {"plugin": PLUGIN, "id": "x", "can_import": lambda self: True})()
      answers = []
      for name, *rest in steps:
         try:
            if name == "targets":
               value: Any = [[t.name, str(t.path)] for t in data.targets(*rest)]
            elif name == "apply":
               fmt.import_data = lambda _data, _text, changes=rest[1]: changes
               value = data.apply(rest[0], data.import_changes(fmt, ""), "Apply")
            elif name == "rename":
               value = plugin_data.follow_rename(data, *rest, "Rename")
            else:
               value = getattr(data, name)(*rest)
            answers.append([value, None])
         except (plugin_data.PluginDataError, DocumentError) as e:
            answers.append([None, str(e)])
      return [answers, {str(d.path): [d.data, d.undo_label()] for d in sorted(store.opened(), key=lambda d: str(d.path))
                        if d.dirty}]

   for _ in range(RUNS * both.rounds):
      steps = [step() for _ in range(STEPS)]
      both.check("plugins.data", lambda steps=steps: run(steps), project=str(project), connectors=described,
                 steps=steps)


def compare(both: parity.Both) -> None:
   """!Compares everything.
   @param both  both sides
   """
   from capsule_studio.core import plugin_data
   c = plugin_data.tool()
   with tempfile.TemporaryDirectory() as name:
      folder = Path(name).resolve()
      compare_manifests(both, folder)
      compare_blocks(both, c)
      compare_data(both, c, folder)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
