"""!Plugins: their versions and manifests, the order they load in, the fields connectors declare, the data on a game's
records, and the Python program plugins run in for Turquoise."""
from __future__ import annotations

import argparse
import copy
import json
import random
import re
from pathlib import Path
from typing import Any

from .case import HERE, Case, JsonDict, dumped, spoiled
from .games import seen

## Versions, right and wrong.
VERSIONS = ("2026.12.28.1297", "2026.08.31.0000", "2024.02.29.1439", "2023.02.29.0001", "2026.13.01.0000", "2026.1.1.0",
            "2026.04.31.0000", "2026.10.17.1440", "0000.02.29.0000", "2000.02.29.0000", "1900.02.29.0000", "", None, 5)
## Plugin ids.
IDS = ("acme.base", "acme.moods", "acme.x.y_2", "studio.encounters", "Acme.base", "acme", "acme.", "acme.2x", 7, None)
## Files a plugin folder may hold besides its module.
ODD_FILES = ("lib/fast.so", "lib/fast.so.1", "x.dll", "wheels/a-1.0-py3-none-any.whl", "wheels/b-1-cp312-linux.whl",
             "notes.txt", "__pycache__/c.so", "Lib/Z.DYLIB", "é/thing.o")
## An extension that adds nothing.
EXTENSION = "def register(ctx):\n   pass\n"
## What references name.
KINDS = ("species", "move", "item", "party", "presenter", "map", "asset")
## Where data can be, and an unknown place.
POINTS = ("project", "world", "map", "cell", "layer", "battle", "species", "move", "item", "party", "presenter",
          "asset",
          "bestiary", "area")
## Keys of fields.
KEYS = ("mood", "bonus", "rival", "title", "größe", "a_list")
## Values of fields, right for some.
VALUES = (None, True, False, 0, 1, 5, -3, 21, 2.0, 0.5, 1e30, 10 ** 30, "", "calm", "angry", "A", "Größe 1", [], {},
          [1],
          ["A", "B"], {"mood": "calm"}, {"odd": 1, "alt": 2})
## The connectors of made-up games.
CONNECTORS = ("acme.moods", "acme.other")


# -- manifests ------------------------------------------------------------------------------------------------------

def _versions(rng: random.Random) -> Case:
   """!A version and a requirement.
   @param rng  the random source
   @return the case
   """
   version = rng.choice(VERSIONS)
   clauses = [f"{rng.choice(('>=', '<=', '==', '>', '<', '=', ' >= ', ''))}{rng.choice(('', ' '))}"
              f"{rng.choice(VERSIONS[:8])}{rng.choice(('', ' '))}" for _ in range(rng.randint(1, 3))]
   wanted = ",".join(clauses)

   def ask(_folder: Path) -> Any:
      from capsule_studio.plugins import versions
      return [versions.satisfies(version, wanted), versions.removable_from(version)]

   return Case("versions", {"version": version, "wanted": wanted}, ask)


def _manifest(rng: random.Random) -> Any:
   """!A plugin.json, often with something wrong.
   @param rng  the random source
   @return its value
   """
   data: JsonDict = {"schema": "capsule.plugin/1", "id": rng.choice(IDS[:4]), "version": "2026.10.17.0690",
                     "api": rng.choice((1, 2, 3, 3, 3, 4)), "extension": {"module": "part.extension"}}
   if rng.random() < 0.5:
      data["requires"] = {"capsule_studio": rng.choice((">=2026.10.01.0000", ">=2030.01.01.0000", "2026",
                                                        ">=2026.01.01.0000, <2027.01.01.0000"))}
   if rng.random() < 0.4:
      data.setdefault("requires", {})["plugins"] = rng.choice((["acme.base"], ["studio.encounters"], ["acme.no"], [],
                                                               ["Bad"], ["acme.base", "acme.moods"]))
   for key, values in (("title", ("Moods", "", None)), ("cli", ("moods", None)), ("editor", ({"notes": "x"},)),
                       ("pure_python_deps", ([], ["a-1.0-py3-none-any.whl"], ["b.whl"]))):
      if rng.random() < 0.2:
         data[key] = rng.choice(values)
   if rng.random() < 0.1:
      data["id"] = rng.choice(IDS)
   if rng.random() < 0.1:
      data["version"] = rng.choice(VERSIONS)
   if rng.random() < 0.1:
      data["odd"] = 1
   return spoiled(rng, data) if rng.random() < 0.2 else data


def _list(rng: random.Random) -> Case:
   """!A game's plugins, loaded in order.
   @param rng  the random source
   @return the case
   """
   files: dict[str, str | bytes] = {}
   folders = []
   for n in range(rng.randint(1, 4)):
      folder = f"plugins/p{n}"
      folders.append(HERE + folder)
      if rng.random() < 0.95:
         files[f"{folder}/plugin.json"] = "{" if rng.random() < 0.05 else dumped(_manifest(rng))
      files[f"{folder}/part/__init__.py"] = ""
      files[f"{folder}/part/extension.py"] = EXTENSION
      if rng.random() < 0.3:
         for name in rng.sample(ODD_FILES, rng.randint(1, 2)):
            files[f"{folder}/{name}"] = "x"
   if rng.random() < 0.1:
      folders.append(folders[0])

   def ask(folder: Path) -> Any:
      from capsule_studio.plugins import loader
      reg = loader.builtin_registry().copy()
      loaded = loader.load_folders(reg, [folder / f[len(HERE):] for f in folders])
      found = [reg.plugins[pid] for pid in loaded]
      return [[words for _place, words in reg.errors],
              [[p.id, str(p.title), p.version, p.api, p.cli, p.wheels, p.requires_studio, p.requires_plugins,
                p.extension,
                p.connector, str(p.folder)] for p in found]]

   return Case("plugin list", {"folders": folders}, ask, files, seen)


def _game(rng: random.Random) -> Case:
   """!Which game a file belongs to.
   @param rng  the random source
   @return the case
   """
   names = ("g/data/world.json", "g/data/battle.json", "g/data/a/b/c/deep.json", "g/reference/project.json",
            "alone.json",
            "g/data/a/b/deep.json")
   project: JsonDict = {"schema": rng.choice(("capsule.project/1",) * 5 + ("odd",)), "maps": rng.choice(names)[2:],
                        "battle": rng.choice(("data/battle.json", "", 5, "data/a/b/deep.json", "data/a/b/c/deep.json"))}
   if rng.random() < 0.7:
      project["plugins"] = rng.choice(([], ["plugins/a", "../b"], ["x", 5], "x", None, ["/abs/./x"]))
   files: dict[str, str | bytes] = {name: "{}" for name in names}
   files["g/reference/project.json"] = dumped(project)

   def ask(folder: Path) -> Any:
      from capsule_studio.plugins import project as finder
      out = []
      for name in names:
         found, game = finder.find_game(folder / name)
         world, _game_folder = finder.find_project(folder / name)
         folders, error = [], None
         if found is not None:
            try:
               folders = [str(f) for f in finder.plugin_folders(found, game)]
            except ValueError as e:
               error = str(e)
         out.append([str(found) if found else None, str(world) if world else None, folders, error])
      return out

   return Case("plugin game", {"paths": [HERE + name for name in names]}, ask, files)


# -- fields -----------------------------------------------------------------------------------------------------------

def _field(rng: random.Random, tools: Any, depth: int = 0) -> Any:
   """!A field a connector declares.
   @param rng    the random source
   @param tools  the engine's tools/connectors.py
   @param depth  how deep it is nested
   @return the field
   """
   values: JsonDict = {}
   if rng.random() < 0.6:
      values["default"] = copy.deepcopy(rng.choice(VALUES))
   if rng.random() < 0.3:
      values["title"] = "A title"
   if rng.random() < 0.3:
      values["help"] = "Some help"
   kind = rng.randrange(9 if depth < 2 else 7)
   if kind == 0:
      low = rng.choice((-5, 0, 0, 3))
      return tools.Integer(low, low + rng.choice((0, 5, 255)), **values)
   if kind == 1:
      low = rng.choice((-1.5, 0, 0.25))
      return tools.Number(low, low + rng.choice((0, 1, 2.5)), **values)
   if kind == 2:
      return tools.Boolean(**values)
   if kind == 3:
      return tools.AnyJson(**values)
   if kind == 4:
      return tools.Choice(rng.choice((("calm", "angry"), ("A",))), **values)
   if kind == 5:
      return tools.Text(rng.choice((0, 4, 20)), **values)
   if kind == 6:
      return tools.Ref(rng.choice(KINDS), **values)
   if kind == 7:
      return tools.ListOf(_field(rng, tools, depth + 1), rng.choice((0, 1, 3)), **values)
   made = _block(rng, tools, depth + 1)
   made.default = values.get("default", made.default)
   return made


def _block(rng: random.Random, tools: Any, depth: int = 0) -> Any:
   """!A block of fields.
   @param rng    the random source
   @param tools  the engine's tools/connectors.py
   @param depth  how deep it is nested
   @return the block
   """
   return tools.Block({key: _field(rng, tools, depth) for key in rng.sample(KEYS, rng.randint(0, 4))})


def _value(rng: random.Random, field: JsonDict) -> Any:
   """!A value for a field, mostly one that fits.
   @param rng    the random source
   @param field  its description
   @return the value
   """
   if rng.random() < 0.15:
      return copy.deepcopy(rng.choice(VALUES))
   kind = field["type"]
   if kind in ("integer", "number"):
      return rng.choice((field["minimum"], field["maximum"], field["maximum"] + 1))
   if kind == "boolean":
      return rng.random() < 0.5
   if kind == "choice":
      return rng.choice(field["choices"])
   if kind == "text":
      return rng.choice(("", "abc", "Größe und mehr als zwanzig Zeichen"))
   if kind == "ref":
      return rng.choice(("A", "B", "town"))
   if kind == "list":
      return [_value(rng, field["item"]) for _ in range(rng.randint(0, 3))]
   if kind == "block":
      return {key: _value(rng, f) for key, f in field["fields"].items() if rng.random() < 0.8}
   return copy.deepcopy(rng.choice(VALUES))


def _fields(rng: random.Random, tools: Any) -> Case:
   """!A block's checks, defaults, first values and references.
   @param rng    the random source
   @param tools  the engine's tools/connectors.py
   @return the case
   """
   block = _block(rng, tools)
   described = block.describe()
   values = [_value(rng, described) for _ in range(6)]

   def ask(_folder: Path) -> Any:
      from capsule_studio.core import plugin_data

      class Data(plugin_data.PluginData):
         """!Data whose only field is this one."""

         def _schema(self, _plugin: str, _attach: str) -> Any:
            """!See plugin_data.PluginData._schema().
            @param _plugin  a plugin
            @param _attach  an attach point
            @return the block
            """
            return block

      data = Data("none", plugin_data.FileStore())
      return [data.new_block("", ""), [plugin_data.reference_paths(described, kind) for kind in KINDS],
              [[block.check(v, "here"), json.loads(json.dumps(data.complete("", "", v), default=lambda _v: None))]
               for v in values]]

   return Case("plugin fields", {"field": described, "kinds": list(KINDS), "blocks": values}, ask,
               seen=_without_missing)


def _without_missing(answer: Any) -> Any:
   """!Python fills in a mark for a value that must be given; Turquoise leaves it out. Both are null here.
   @param answer  the answer
   @return the answer without values that are null
   """
   if isinstance(answer, dict):
      return {k: _without_missing(v) for k, v in answer.items() if v is not None}
   return [_without_missing(v) for v in answer] if isinstance(answer, list) else answer


# -- a game's data ---------------------------------------------------------------------------------------------------

def _entry(rng: random.Random, name: Any, key: str = "name") -> JsonDict:
   """!A record, sometimes with data of a plugin.
   @param rng   the random source
   @param name  its name
   @param key   the key of its name
   @return the record
   """
   out: JsonDict = {key: name}
   if rng.random() < 0.3:
      out["ext"] = {rng.choice((*CONNECTORS, "acme.gone")): {"mood": "calm", "rival": rng.choice(("A", "B"))}}
   return out


def _map(rng: random.Random) -> JsonDict:
   """!A map.
   @param rng  the random source
   @return its value
   """
   data: JsonDict = {"schema": "capsule.map/2", "id": "m", "tilesets": [],
                     "layers": [_entry(rng, n, "bg") if rng.random() < 0.8 else {} for n in (3, 2, 1)], "metatiles": [],
                     "chunks": []}
   if rng.random() < 0.6:
      data["cell_ext"] = {rng.choice(CONNECTORS): [
         {"at": [rng.randint(-2, 2), rng.randint(0, 2)], "mood": "calm", "rival": rng.choice(("A", "B"))}
         for _ in range(rng.randint(0, 4))]}
   if rng.random() < 0.3:
      data["ext"] = {CONNECTORS[0]: {"rival": "A"}}
   return data


def _game_files(rng: random.Random) -> dict[str, Any]:
   """!The files of a small game.
   @param rng  the random source
   @return their values by path
   """
   project: JsonDict = {"schema": "capsule.project/1", "name": "G",
                        "rom": {"title": "T", "code": "CTST", "maker": "00"},
                        "sources": [], "plugins": []}
   files: dict[str, Any] = {"reference/project.json": project}
   if rng.random() < 0.9:
      project["maps"] = "data/world.json"
      files["data/world.json"] = {"schema": "capsule.world/1", "id": "w", "vehicle_classes": ["foot"],
                                  "behaviors": [{"name": "normal"}], "tilesets": {},
                                  "maps": {"town": "maps/town.json", "cave": "maps/cave.json"}}
      files["data/maps/town.json"], files["data/maps/cave.json"] = _map(rng), _map(rng)
   if rng.random() < 0.9:
      project["battle"] = "data/battle.json"
      lists = {key: [_entry(rng, name) for name in rng.sample(("A", "B", "C"), rng.randint(0, 3))]
               for key in ("species", "moves", "items", "parties", "presenters") if rng.random() < 0.8}
      files["data/battle.json"] = {"schema": "capsule.battle/1", "id": "b", **lists}
   if rng.random() < 0.7:
      project["assets"] = "data/assets.json"
      files["data/assets.json"] = {"schema": "capsule.assets/1", "id": "a",
                                   "assets": [_entry(rng, k, "key") for k in ("sprite:A", "text:b")] + [{"name": "x"}]}
   if rng.random() < 0.7:
      project["bestiary"] = "data/bestiary.json"
      files["data/bestiary.json"] = {"schema": "capsule.bestiary/1", "entries": [],
                                     "areas": [_entry(rng, n) for n in ("north", "south")]}
   return files


def _place(rng: random.Random) -> tuple[str, str]:
   """!A record's kind and name, mostly one there is.
   @param rng  the random source
   @return the attach point and the name
   """
   point = rng.choice((*POINTS, "cell", "map", "party"))
   if rng.random() < 0.05:
      return rng.choice((*POINTS, "nowhere")), rng.choice(("A", "town@1", "town@x,y", "@1,2", "town@1,2,3", "nobody"))
   names = {"map": ("town", "cave"), "layer": ("town/3", "cave/1", "town/0"), "asset": ("sprite:A", "text:b"),
            "cell": [f"{m}@{x},{y}" for m in ("town", "cave") for x in (-1, 0, 1) for y in (0, 1)],
            "area": ("north", "south")}
   whole = (point,) if point in ("project", "world", "battle", "bestiary") else ("A", "B", "C")
   return point, rng.choice(names.get(point, whole))


def _data(rng: random.Random, tools: Any) -> Case:
   """!Steps on a game's data.
   @param rng    the random source
   @param tools  the engine's tools/connectors.py
   @return the case
   """
   specs = []
   for pid in rng.sample(CONNECTORS, rng.randint(1, 2)):
      spec = tools.ConnectorSpec(pid)
      for point in rng.sample(POINTS, rng.randint(6, len(POINTS))):
         spec.attach(point, tools.Block({"mood": tools.Choice(("calm", "angry"), "calm"),
                                         "rival": tools.Ref(rng.choice(KINDS), None),
                                         "a_list": tools.ListOf(tools.Ref("species"), 9, [])}))
      specs.append(tools.Plugin(pid, Path("."), spec, rng.choice(("", "Moods"))))
   specs.sort(key=lambda p: p.plugin_id)

   def block() -> Any:
      """!Data for a record, or none.
      @return it"""
      return rng.choice((None, {}, {"mood": "angry"}, {"mood": "calm", "rival": rng.choice(("A", "town", "text:b")),
                                                       "a_list": ["A", "B", "A"]}))

   steps: list[list[Any]] = []
   for _ in range(rng.randint(2, 9)):
      pid = rng.choice((*CONNECTORS, *CONNECTORS, "acme.gone"))
      way = rng.randrange(8)
      if way == 0:
         steps.append(["targets", rng.choice((*POINTS, "nowhere"))])
      elif way == 1:
         steps.append(["records", pid, rng.choice(POINTS)])
      elif way == 2:
         steps.append(["get", pid, *_place(rng)])
      elif way <= 5:
         steps.append(["set", pid, *_place(rng), block()])
      elif way == 6:
         steps.append(["apply", pid, [[*_place(rng), block()] for _ in range(rng.randint(1, 3))]])
      else:
         steps.append(["follow", rng.choice(("species", "party", "map", "asset")), rng.choice(("A", "town")),
                       rng.choice((None, "New"))])

   def ask(folder: Path) -> Any:
      from capsule_studio.core import plugin_data
      data, store = plugin_data.for_files(folder / "reference/project.json")
      data._plugins = specs
      refusals, answers = [], []
      for step in steps:
         do, *values = step
         try:
            if do == "targets":
               answers.append([[t.name, str(t.path)] for t in data.targets(values[0])])
            elif do == "records":
               answers.append(data.records(*values))
            elif do == "get":
               answers.append(data.get(*values))
            elif do == "set":
               data.set(*values)
               answers.append(store.document(data.target(*values[1:3]).path).undo_label())
            elif do == "apply":
               answers.append(data.apply(values[0], [tuple(c) for c in values[1]], "Import"))
            else:
               answers.append(plugin_data.follow_rename(data, *values, "Rename"))
         except Exception as e:   # every refusal, whatever its class
            refusals.append(str(e))
      store.save()
      return [refusals, answers]

   described = {"plugins": [{"id": p.plugin_id, "title": p.title, "points": p.spec.describe()} for p in specs]}
   files: dict[str, str | bytes] = {name: dumped(value) for name, value in _game_files(rng).items()}
   return Case("plugin data", {"project": HERE + "reference/project.json", "connectors": described, "steps": steps},
               ask,
               files, _same_unknown)


## A point that is unknown is refused before the plugin's own places in Turquoise.
UNKNOWN_POINT = re.compile(r"there is no attach point 'nowhere'.*|\S+ does not attach at nowhere .*|"
                           r"the game has no plugin .*")


def _same_unknown(answer: Any) -> Any:
   """!An answer with the refusals of unknown places and plugins made the same.
   @param answer  the answer
   @return the answer
   """
   if "ok" in answer:
      return {"ok": [[UNKNOWN_POINT.sub("unknown", r) for r in answer["ok"][0]], answer["ok"][1]]}
   return answer


# -- the program -----------------------------------------------------------------------------------------------------

def _program(rng: random.Random, engine: Path) -> Case:
   """!Questions to the program plugins run in, about the engine's sample plugin.
   @param rng     the random source
   @param engine  the engine checkout
   @return the case
   """
   plugin = engine / "samples/plugins/party_moods"
   values = _game_files(rng)
   project = values["reference/project.json"]
   project["plugins"] = ["plugins/party_moods"]
   project.pop("battle", None)   # its merged view needs a whole battle
   files: dict[str, str | bytes] = {name: dumped(value) for name, value in values.items()}
   files.update({f"plugins/party_moods/{p.relative_to(plugin).as_posix()}": p.read_bytes()
                 for p in plugin.rglob("*") if p.is_file() and p.parent.name != "__pycache__"})
   changed = _map(rng)
   changed["cell_ext"] = {"sample.party_moods": [{"at": [0, 0], "mood": rng.choice(("calm", "odd"))}]}
   changed["ext"] = {"sample.party_moods": {"music_mood": rng.choice(("angry", "odd"))}}
   text = rng.choice(("odd\n1", "party,mood,bonus,rival\nA,calm,1,\n", "party,mood,bonus,rival\n"))
   sources = {HERE + "data/maps/town.json": changed} if "maps" in project else {}
   questions: list[JsonDict] = [{"do": "check"}, {"do": "check", "sources": sources}, {"do": "names", "kind": "map"},
                                {"do": "export", "id": "sample.party_moods/moods-csv", "sources": sources},
                                {"do": "names", "kind": "odd"}, {"do": "import", "id": "moods-csv", "text": text}]

   def ask(folder: Path) -> Any:
      from capsule_studio.core import plugin_data
      from capsule_studio.core.document import Document
      from capsule_studio.plugins import loader
      path = folder / "reference/project.json"
      reg = loader.builtin_registry().copy()
      loader.load_game_plugins(reg, None, project_path=path)
      out: list[Any] = []
      for question in questions:
         store = plugin_data.FileStore()
         for name, source in question.get("sources", {}).items():
            place = (folder / name[len(HERE):]).resolve()
            store._docs[place] = Document(copy.deepcopy(source), place, source["schema"])
         data = plugin_data.PluginData(path, store)
         try:
            if question["do"] == "check":
               out.append([{"severity": p.severity, "plugin": p.plugin, "message": p.message, "point": p.record[0],
                            "name": p.record[1]} for p in data.check().problems])
            elif question["do"] == "names":
               out.append(data.names(question["kind"]))
            elif question["do"] == "export":
               out.append(data.export(reg.find("format", question["id"])))
            else:
               out.append(data.import_changes(reg.find("format", question["id"]), question["text"]))
         except Exception:   # every refusal, whatever its class
            out.append("refused")
      return out

   return Case("plugin program", {"project": HERE + "reference/project.json", "questions": questions}, ask, files)


# -- commands --------------------------------------------------------------------------------------------------------

def _command(rng: random.Random) -> Case:
   """!A command's form: the words made of it must be read as what was filled in.
   @param rng  the random source
   @return the case
   """
   parser = argparse.ArgumentParser(add_help=False)
   values: dict[str, str] = {}
   expected: JsonDict = {}
   for n in range(rng.randint(0, 2)):
      name = f"place{n}"
      parser.add_argument(name)
      values[name] = expected[name] = rng.choice(("a", "-x", "--y", "two words", "it's", "-5"))
   if rng.random() < 0.3:
      parser.add_argument("rest", nargs=rng.choice("*+"))
      values["rest"], expected["rest"] = rng.choice((("a 'b c'", ["a", "b c"]), ("x", ["x"])))
   if rng.random() < 0.5:
      parser.add_argument("-o", "--out", default="d")
      expected["out"] = "d"
      if rng.random() < 0.7:
         values["--out"] = expected["out"] = rng.choice(("f", "-f", "a b"))
   if rng.random() < 0.5:
      parser.add_argument("--dry-run", action="store_true")
      expected["dry_run"] = rng.random() < 0.5
      values["--dry-run"] = "on" if expected["dry_run"] else ""
   if rng.random() < 0.5:
      parser.add_argument("--field", action="append")
      values["--field"], expected["field"] = rng.choice((("a=1 'b=x y'", ["a=1", "b=x y"]), ("", None), ("-q", ["-q"])))

   class Command:
      """!A command as a plugin registers it."""

      group, name = "acme.moods", "do"

      @staticmethod
      def setup(target: argparse.ArgumentParser) -> None:
         """!Adds the arguments.
         @param target  the parser
         @return None
         """
         target._actions = parser._actions

   described = {"group": Command.group, "name": Command.name, "arguments": _host().arguments(Command)}

   def read(answer: Any) -> Any:
      """!An answer's words, read as the command line reads them.
      @param answer  the answer
      @return what was filled in
      """
      if not isinstance(answer.get("ok"), list):
         return answer
      words = answer["ok"]
      top = argparse.ArgumentParser()
      top.add_argument("--project")
      group = top.add_subparsers(dest="g").add_parser(Command.group)
      group.add_subparsers(dest="n").add_parser(Command.name, parents=[parser], add_help=False)
      try:
         found = vars(top.parse_args(words))
      except SystemExit:
         return words
      return {"ok": {k: v for k, v in found.items() if k in expected}}

   return Case("plugin command", {"command": described, "values": values}, lambda _folder: expected, seen=read)


def _host() -> Any:
   """!The program plugins run in for Turquoise, as a module.
   @return the module
   """
   import importlib.util
   import sys
   if "plugin_host" not in sys.modules:
      path = Path(__file__).resolve().parents[3] / "python/plugin_host.py"
      spec = importlib.util.spec_from_file_location("plugin_host", path)
      module = importlib.util.module_from_spec(spec)
      sys.modules["plugin_host"] = module
      spec.loader.exec_module(module)
   return sys.modules["plugin_host"]


def cases(rng: random.Random, count: int, engine: Path) -> list[Case]:
   """!The cases of this subject.
   @param rng     the random source
   @param count   how many
   @param engine  the engine checkout
   @return the cases
   """
   from capsule_studio.core import plugin_data
   tools = plugin_data.tool()
   out = []
   for _ in range(count):
      way = rng.randrange(20)
      out.append(_versions(rng) if way < 2 else _list(rng) if way < 6 else _game(rng) if way < 7 else
                 _fields(rng, tools) if way < 11 else _command(rng) if way < 13 else _data(rng, tools))
   return out + [_program(rng, engine) for _ in range(max(1, count // 60))]
