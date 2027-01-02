#!/usr/bin/env python3
"""!Compares ProjectTurquoise's bestiary with the Python editor's (editor/capsule_studio/core/bestiary.py).

Both open the same random games (the engine's fixture with a part of its features, its battle data and a random worlds
tree) and make the same random steps: every edit with arguments that fit and that don't, typed values, damage to the
manifest and to the unsaved world, encounter tables and battle data, undo, redo and saving. After each step the result
or the refusal, the manifest and the problems have to be the same; the views, the compiled values and the saved bytes
too. The names scripts may use are compared for every saved manifest.

   python3 turquoise/Tests/parity/compare_bestiary.py --engine ENGINE --probe .build/debug/TurquoiseProbe
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import shutil
import subprocess
import sys
import tempfile
from collections import Counter
from collections.abc import Callable
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## A step: an edit's name and its arguments.
Step = list[Any]

## The toolkit's folder with the Python editor (this file is in turquoise/Tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
## The fixture's place in the engine.
FIXTURE = Path("tests/data/bestiary")
BATTLE = Path("samples/starter")
## Worlds of the engine whose maps are drawn small.
WORLDS = ("apps/*/data/world.json", "tests/data/*/world.json")
## The games' data folders, where the two editors write what they saved.
PYTHON, TURQUOISE = "python", "turquoise"
STEPS = 24
MAX_SHOWN = 6
## Characters shown before the first difference, and in all.
SHOWN_BEFORE, SHOWN = 80, 400

NAMES = ("extra", "Two words", "é", "", " ", "habitat", "height", "pond", "x" * 40)
KINDS = ("number", "text", "choice", "flags", "species", "area", "list", "colour")
FUNCTION_KINDS = ("habitat", "reveal", "held_items", "research", "odd")
SPECIES = ("Sproutle", "voltmink", "Tidepup", "Glimmet", "Nobody", "")
SHARES = ("60%", "3/10", "0.2", "0", "1/0", "120%", "x", " 5 % ", "1", "0x10", "-1", "12.5%", "1/3", "")
WHENS = ("seen", "caught", "seen, caught", "defeated>=3", "met >= 1", "temper>=-3", "research_level>=2",
         "caught,defeated>=0x5",
         "", "odd", "defeated>=x", "height>=2", "research_level>=99", "seen,,caught", "defeated>3")
NUMBERS = ("1", "1, 3, 10", "3, 1", "", "x", "0", "70000", "2,5", "1,1", "-1")
EVENTS = ("seen", "defeated", "recruited", "move_used", "transformed", "odd")
MOVES = ("Strike", "Fireball", "", "Nothing")
VALUES: tuple[Any, ...] = (0, 1, -5, 7, 255, 256, 70000, True, None, "green", "brown", "", "Seed",
                           "a text that is far too long",
                           "Sproutle", "pond", ["footprint"], ["glows", "glows"], [1, 2, 3], [1, 2, 3, 4], [], ["x"],
                           {"a": 1}, 1.5)
TYPED = ("3", "0x10", "-4", "green", "footprint, glows", "", "1, 2", "a+b, c", "footprint+glows", "Seed", "pond", "x",
         "1.5", "é",
         " 7 ", "1_000", "Sproutle")
SETTINGS: dict[str, tuple[Any, ...]] = {
   "bits": (8, 16, 32, 0, 33, "8"), "min": (0, -8, 5, -2**31, "x"), "max": (10, 255, 3, 2**31, 64), "default": VALUES,
   "choices": (["a", "b"], ["a", "a"], [], "a"), "flags": (["a", "b"], [f"f{i}" for i in range(33)], [""]),
   "of": ("number", "flags", "species", "text", "area", "choice"), "length": (1, 3, 0, 16, 300),
   "storage": ("rom", "save", "odd")}
## What damage puts in place of a value.
DAMAGE: tuple[Any, ...] = (None, 0, -1, 1, 1.5, "", "x", " ", True, [], {}, [1], ["x"], [None], {"x": 1}, [[]], [{}],
                           "all",
                           "habitat", 2**40, "seen", ["seen", "seen"], {"param": "defeated"}, {"research_level": 1})


def words(values: Any) -> str:
   """!A list as Swift describes it.
   @param values  texts, or anything with its own words
   @return the words
   """
   return "[" + ", ".join(json.dumps(v, ensure_ascii=False) if isinstance(v, str) else word(v) for v in values) + "]"


def word(value: Any) -> str:
   """!One value as Swift describes it.
   @param value  the value
   @return its word
   """
   if isinstance(value, bool):
      return "true" if value else "false"
   return words(value) if isinstance(value, (list, tuple)) else str(value)


class Game:
   """!A random game opened in the Python editor."""

   def __init__(self, editor: Editor, rng: random.Random, folder: Path) -> None:
      """!Writes the game twice and opens it.
      @param editor  the Python editor
      @param rng     the random source
      @param folder  a new folder for it
      """
      self.editor, self.rng, self.folder = editor, rng, folder
      self.is_new = rng.random() < 0.06
      self.write(folder / PYTHON)
      shutil.copytree(folder / PYTHON, folder / TURQUOISE)
      project = folder / PYTHON / "reference/project.json"
      self.world = editor.world.Project.open(folder / PYTHON / "data/world.json")
      self.steps: list[Step] = []
      self.answers: list[Any] = []
      ## Why no bestiary was made, or None.
      self.refusal: str | None = None
      try:
         self.bestiary = editor.bestiary.create(project, self.world) if self.is_new else editor.bestiary.Bestiary.open(
            project, self.world)
      except editor.error as refusal:
         self.refusal = str(refusal)

   def write(self, folder: Path) -> None:
      """!Writes the game's files.
      @param folder  its folder
      """
      rng, fixture = self.rng, self.editor.engine / FIXTURE
      shutil.copytree(fixture, folder / "data")
      shutil.copytree(self.editor.engine / BATTLE, folder / "battle")
      (folder / "reference").mkdir()
      project: JsonDict = {"schema": "capsule.project/1", "name": "g", "maps": "data/world.json",
                           "bestiary": "data/bestiary.json"}
      if rng.random() < 0.3:
         project["battle"] = "battle/battle.json"
      if rng.random() < 0.05:
         project["dex"] = {"entries": rng.choice((7, 3))}
      if self.is_new:
         del project["bestiary"]
         (folder / "data/bestiary.json").unlink()
      world = json.loads((fixture / "world.json").read_text(encoding="utf-8"))
      world["battle"] = "../battle/battle.json"
      scope: list[JsonDict] = []
      if rng.random() < 0.6:
         world["worlds"] = self.tree(list(world["maps"]))
         scope = [{"subregion": "coast"}, {"region": "north"}, {"world": "land"}, {"region": "gone"}]
      if rng.random() < 0.04:
         del world["battle"]
      (folder / "reference/project.json").write_text(json.dumps(project, indent=1) + "\n", encoding="utf-8")
      (folder / "data/world.json").write_text(json.dumps(world, indent=1) + "\n", encoding="utf-8")
      if self.is_new:
         return
      data = json.loads((fixture / "bestiary.json").read_text(encoding="utf-8"))
      if scope and rng.random() < 0.7:
         data["dexes"].append({"name": "here", "scope": rng.choice(scope),
                               "entries": rng.choice(("habitat", "habitat", "all"))})
      if rng.random() < 0.5:
         data["functions"].append({"name": "held", "kind": "held_items"})
      if rng.random() < 0.3:
         for key in rng.sample(("dexes", "parameters", "areas", "functions", "values"), rng.randint(1, 3)):
            del data[key]
      if rng.random() < 0.3:
         self.damage(data)
      text = json.dumps(data, indent=1) if rng.random() < 0.7 else self.editor.bestiary_text(data)
      (folder / "data/bestiary.json").write_text(text.rstrip("\n") + "\n", encoding="utf-8")

   def tree(self, maps: list[str]) -> list[JsonDict]:
      """!A random worlds tree over the maps.
      @param maps  the maps
      @return the worlds
      """
      rng = self.rng
      maps = rng.sample(maps, len(maps))
      cut, other = sorted((rng.randint(0, len(maps)), rng.randint(0, len(maps))))
      coast, inland, deep = maps[:cut], maps[cut:other], maps[other:]
      low = {"subregions": [{"name": "deep", "maps": deep}]}
      regions = [{"name": "north", "subregions": [{"name": "coast", "maps": coast},
                                                  {"name": "inland", "maps": inland}]}]
      if rng.random() < 0.5:
         return [{"name": "land", "regions": [*regions, {"name": "south", "label": "The south", **low}]}]
      return [{"name": "land", "regions": regions}, {"name": "isles", "regions": [{"name": "south", **low}]}]

   def damage(self, data: JsonDict) -> None:
      """!Changes one random value of a manifest, its place or its key.
      @param data  the manifest
      """
      rng, owner, at = self.rng, data, None
      for _ in range(rng.randint(1, 6)):
         keys = list(owner) if isinstance(owner, dict) else range(len(owner))
         if not keys:
            break
         at = rng.choice(keys)
         if not isinstance(owner[at], (dict, list)) or not owner[at] or rng.random() < 0.15:
            break
         owner, at = owner[at], None
      if at is None:
         owner.update(odd=1) if isinstance(owner, dict) else owner.append(copy.deepcopy(rng.choice(DAMAGE)))
         return
      way = rng.random()
      if way < 0.2:
         del owner[at]
      elif way < 0.3 and isinstance(owner, list):
         owner.append(copy.deepcopy(owner[at]))
      elif way < 0.4 and isinstance(owner, dict):
         owner[at + "_x"] = owner.pop(at)
      else:
         owner[at] = copy.deepcopy(rng.choice(DAMAGE))

   # -- steps -----------------------------------------------------------------------------------------------------

   def pick(self, known: list[Any]) -> str:
      """!Mostly a known name.
      @param known  the names there are
      @return a name
      """
      known = [n for n in known if isinstance(n, str)]
      return self.rng.choice(known) if known and self.rng.random() < 0.92 else self.rng.choice(NAMES)

   def some(self, known: list[Any]) -> list[str]:
      """!A few names, now and then one twice.
      @param known  the names there are
      @return names
      """
      return [self.pick(known) for _ in range(self.rng.randrange(4))]

   def settings(self, kind: str) -> JsonDict:
      """!Settings of a parameter, mostly ones its kind takes.
      @param kind  the kind
      @return the settings
      """
      rng = self.rng
      try:
         keys = [k for k in self.editor.bestiary.setting_keys(kind) if k in SETTINGS]
      except (self.editor.error, TypeError):
         keys = []
      keys = list(SETTINGS) if rng.random() < 0.05 or not keys else keys
      made = {k: copy.deepcopy(rng.choice((None, *SETTINGS[k])))
              for k in rng.sample(keys, rng.randint(0, min(3, len(keys))))}
      for key in ("choices", "flags"):
         if key == kind.rstrip("s") + "s" and rng.random() < 0.8:
            made[key] = ["a", "b"]
      if kind == "list" and rng.random() < 0.8:
         made["of"] = "number"
      return made

   def misleads(self, problems: list[str]) -> bool:
      """!Whether the manifest is one the Python editor crashes on inside its checks, or edits in the wrong place.
      @param problems  what its checks say
      @return True for an exception's own text among the problems, functions that share a name (an edit changes the
              first one, whatever its kind) and dexes that share one
      """
      functions = [f.get("name") for f in self.bestiary.functions()]
      dexes = [d.get("name") for d in self.bestiary.dexes()]
      return (any("expected str instance" in p for p in problems) or
              any(len(names) != len({json.dumps(n) for n in names}) for names in (functions, dexes)))

   def step(self) -> Step:
      """!A random step for the bestiary as it is now.
      @return the step
      """
      rng, b, bs = self.rng, self.bestiary, self.editor.bestiary
      keys, dexes = b.entry_keys(), [d.get("name") for d in b.dexes()]
      # the Python editor takes the word "habitat" of a dex for a list of its letters
      listing = [d.get("name") for d in b.dexes() if d.get("entries") == "all" or not isinstance(d.get("entries"), str)]
      params, areas = [p.get("name") for p in b.params()], b.area_names()
      functions, maps = [f.get("name") for f in b.functions()], b.map_names()
      tiers, tasks = [t.get("name") for t in b.tiers()], b.task_names()
      entry, dex, own = self.pick(keys), self.pick(dexes), self.pick(listing)
      param, area = self.pick(params), self.pick(areas)
      tier, task, delta = self.pick(tiers), self.pick(tasks), rng.choice((-1, 1, 1, 3))
      at = rng.choice((None, 0, 2, 99, -1))
      new, rule, kind = rng.choice((*NAMES, "fresh", "fresh")), rng.choice((0, 1, 2, 4, 9, -1)), rng.choice(KINDS)
      species = rng.choice((*SPECIES, None))
      counters = [self.pick(b.counters()), rng.choice(NUMBERS), rng.choice((*NUMBERS, None))]
      made = [
         ["add_entry", new, species, at], ["remove_entry", entry], ["move_entry", entry, delta],
         ["rename_entry", entry, new],
         ["set_species", entry, rng.choice((*SPECIES, None)) or None], ["fill_entries"],
         ["add_dex", new, rng.choice((None, self.some(keys)))], ["remove_dex", dex], ["rename_dex", dex, new],
         ["move_dex", dex, delta], ["set_dex", dex, rng.choice((None, self.some(keys)))],
         ["dex_add_entry", own, entry, at], ["dex_remove_entry", own, entry], ["dex_move_entry", own, entry, delta],
         ["add_param", new, kind, self.settings(kind), at], ["remove_param", param], ["rename_param", param, new],
         ["move_param", param, delta], ["add_area", new, self.some(maps)], ["remove_area", area],
         ["rename_area", area, new],
         ["move_area", area, delta], ["set_area_maps", area, self.some(maps)],
         ["set_area_map", area, self.pick(maps), rng.random() < 0.5],
         ["add_function", new, rng.choice(FUNCTION_KINDS)], ["remove_function", self.pick(functions)],
         ["rename_function", self.pick(functions), new],
         ["set_override", entry, self.some(areas), self.some(areas), self.some(areas),
          rng.choice((None, None, True, False))],
         ["add_tier", new, rng.choice(SHARES), at], ["remove_tier", tier],
         ["set_tier", tier, rng.choice((None, new)), rng.choice((None, *SHARES))], ["move_tier", tier, delta],
         ["add_rule", self.some(b.subjects()), rng.choice(WHENS), at], ["remove_rule", rule],
         ["set_rule", rule, rng.choice((None, self.some(b.subjects()))), rng.choice((None, *WHENS))],
         ["move_rule", rule, delta],
         ["add_task", new, rng.choice(EVENTS), *counters[:2], counters[2] or "10", rng.choice((None, *MOVES)),
          rng.choice((None, self.some(keys))), at],
         ["remove_task", task], ["move_task", task, delta],
         ["set_task", task, rng.choice((None, *EVENTS)), rng.choice((None, counters[0])),
          rng.choice((None, counters[1])), counters[2],
          rng.choice((None, *MOVES)), rng.choice((None, self.some(keys))), None, rng.choice((None, new))],
         ["set_levels", rng.choice(NUMBERS)], ["undo"], ["redo"],
         ["follow", "species", rng.choice(SPECIES[:4]), rng.choice(("", "Breezle"))],
         ["follow", "moves", "Strike", rng.choice(("", "Fireball"))]]
      if rng.random() < 0.02:
         return ["clear_tiers"]
      if rng.random() < 0.15:
         decl = next((p for p in b.params() if p.get("name") == param), {})
         value = self.fitting(decl) if rng.random() < 0.6 else copy.deepcopy(rng.choice(VALUES))
         return rng.choice((["set_value", entry, param, value], ["type_value", entry, param, rng.choice(TYPED)],
                            ["set_param", param, rng.choice((None, decl.get("kind"), kind)),
                             self.settings(str(rng.choice((decl.get("kind"), kind)) or "number")), rng.random() < 0.3]))
      if rng.random() < 0.12:
         return self.damaged()
      return rng.choice(made)

   def fitting(self, decl: JsonDict) -> Any:
      """!A value a parameter mostly takes.
      @param decl  the parameter
      @return the value
      """
      rng, kind = self.rng, decl.get("kind")
      if kind == "list":
         return [self.fitting({**decl, "kind": decl.get("of")}) for _ in range(rng.randrange(4))]
      if kind in ("choice", "flags"):
         names = [n for n in decl.get("choices" if kind == "choice" else "flags") or ["x"]
                  if isinstance(n, str)] or ["x"]
         return rng.choice(names) if kind == "choice" else rng.sample(names, rng.randint(0, len(names)))
      return {"number": rng.choice((0, 3, 9)), "text": rng.choice(("Seed", "é", "long text")), "species": "Tidepup",
              "area": self.pick(self.bestiary.area_names())}.get(str(kind), 1)

   def is_named(self) -> bool:
      """!Whether everything in the manifest has a name.
      @return False for a manifest the Python editor's tabs fail on
      """
      b = self.bestiary
      try:
         return all(isinstance(a.get("maps", []), list) for a in b.areas()) and all(isinstance(n, str) for n in [
            *b.entry_keys(), *b.area_names(), *b.subjects(), *b.task_names(),
            *(x.get("name") for x in (*b.dexes(), *b.tiers())),
            *(m for a in b.areas() for m in a.get("maps", [])), *(b.data.get("values") or {})])
      except (AttributeError, TypeError):
         return False

   def damaged(self) -> Step:
      """!A manifest with one thing changed, mostly the bestiary.
      @return the step
      """
      name = self.rng.choice(("bestiary.json",) * 6 + ("world.json", "pond.json", "cave.json", "battle.json"))
      data = copy.deepcopy(self.document(name).data)
      if name == "battle.json":
         self.damage({"species": data["species"], "moves": data["moves"]})
      elif name == "world.json":   # other missing files are the World page's to report
         files = {k: data.pop(k) for k in ("battle", "tilesets", "maps") if k in data}
         self.damage(data)
         data.update(files)
      else:
         self.damage(data)
      return ["raw", name, data]

   def document(self, name: str) -> Any:
      """!The open document of a file.
      @param name  the end of its path
      @return the Document
      """
      folder = self.folder / PYTHON
      path = {"bestiary.json": "data", "world.json": "data", "battle.json": "battle"}.get(name, "data/encounters")
      if name == "bestiary.json":
         return self.bestiary.doc
      if name == "world.json":
         return self.world.world
      file = (folder / path / name).resolve()
      return self.world._doc(file, json.loads(file.read_text(encoding="utf-8"))["schema"])

   def perform(self, step: Step) -> Any:
      """!Makes a step.
      @param step  the step
      @return what it gave
      """
      b, bs, (name, *given) = self.bestiary, self.editor.bestiary, step
      if name in ("undo", "redo"):
         return bool(getattr(b.doc, name)())
      if name == "save":
         return b.save()
      if name == "raw":
         with self.document(given[0]).edit("raw") as data:
            data.clear()
            data.update(copy.deepcopy(given[1]))
         return None
      if name == "views":
         return self.views(*given)
      if name == "follow":
         uses = bs.species_uses if given[0] == "species" else bs.move_uses
         with b.doc.edit("Rename") as data:
            return uses(data, b.path.name, given[1], given[2] or None)
      if name == "type_value":
         value = bs.parse_value(b.param(given[1]), given[2])
         bs.set_value(b, given[0], given[1], value)
         return value
      if name == "set_override":
         made = bs.set_override(b, *given)
         return [made.get("add", []), made.get("remove", []), bool(made.get("hidden"))]
      function = "set_entry" if name in ("rename_entry", "set_species") else name
      return getattr(bs, function)(b, *self.arguments(name, given))

   def arguments(self, name: str, given: list[Any]) -> list[Any]:
      """!The arguments as the Python edit takes them.
      @param name   the edit
      @param given  the step's arguments
      @return the arguments
      """
      bs = self.editor.bestiary
      if name in ("add_dex", "set_dex"):
         return [given[0], "all" if given[1] is None else given[1]]
      if name == "set_species":
         return [given[0], None, given[1], given[1] is None]
      if name in ("add_tier", "set_tier"):
         at = 1 if name == "add_tier" else 2
         return [*given[:at], bs.parse_share(given[at]) if given[at] is not None else None, *given[at + 1:]]
      if name in ("add_rule", "set_rule"):
         at = 1 if name == "add_rule" else 2
         return [*given[:at], bs.parse_when(given[at]) if given[at] is not None else None, *given[at + 1:]]
      if name in ("add_task", "set_task"):
         task, event, counter, steps, points, move, entries, at = given[:8]
         steps = bs.parse_numbers(steps, "steps") if steps is not None else None
         points = bs.parse_points(points) if points is not None else None
         if name == "add_task":
            return [task, event, counter, steps, points, move, entries, at]
         return [task, given[8], event, counter, steps, points, move, entries]
      if name == "set_levels":
         return [bs.parse_numbers(given[0], "levels")]
      return given

   def make(self, step: Step) -> bool:
      """!Makes a step and keeps what it gave with the state after it.
      @param step  the step
      @return False when the Python editor crashed instead of refusing it: such a game ends before it
      """
      b, error = self.bestiary, self.editor.error
      try:
         try:
            answer = {"ok": self.perform(step)}
         except (error, ValueError) as refusal:
            answer = {"error": str(refusal)}
         state = [json.dumps(b.data, indent=2, ensure_ascii=False),
                  [f"{d.level}: {d.message}" for d in b.diagnostics()]]
         json.dumps(answer)
         if self.misleads(state[1]):
            raise TypeError("the Python editor takes this manifest for another")
         # what a tab reads before it can offer a step
         self.step()
      except (AttributeError, TypeError, KeyError, IndexError):
         self.editor.crashes[step[0]] += 1
         return False
      self.steps.append(step)
      self.answers.append([answer, *state])
      return True

   # -- views -----------------------------------------------------------------------------------------------------

   def attempt(self, text: Callable[[], str]) -> str:
      """!A view's line, or why it is refused.
      @param text  gives the line
      @return the line
      """
      try:
         return text()
      except self.editor.error as refusal:
         return f"refused: {refusal}"

   def views(self, counters: dict[str, int], preview: str | None) -> list[str]:
      """!Everything the tabs show.
      @param counters  the previews' counters
      @param preview   the previews' entry
      @return the lines
      """
      b, bs = self.bestiary, self.editor.bestiary
      lines = [f"maps {words(b.map_names())} {words(b.encounter_maps())} {words(b.unplaced_maps())}",
               f"areas {words(f'{m} {words(a)}' for m, a in b.area_of_maps().items())}",
               f"subjects {words(b.subjects())} counters {words(b.counters())}",
               f"places {words(f'{a} {p}' for a, p in sorted(b.area_places().items()))}",
               self.attempt(lambda: f"species {words(b.species_names())}"), *self.compiled()]
      for p in b.params():
         shown = (self.attempt(lambda k=k: bs.shown_value(b, k, p["name"])) for k in b.entry_keys())
         lines.append(f"shown {p['name']} {words(shown)}")
      for state in bs.DEX_STATES:
         for entry in (None, preview):
            lines.append(self.attempt(
               lambda: f"{state} {words(f'{n} {word(on)}' for n, on in b.reveal_preview(state, counters, entry))}"))
      for key in b.entry_keys():
         lines += [self.attempt(lambda: self.habitat(key)),
                   self.attempt(lambda: words(f"{k} {n} {word(lives)} {words(a)}"
                                              for k, n, lives, a in b.habitat_levels(key))),
                   self.attempt(lambda: words(f"{a} {'-' if t is None else t}" for a, t in b.area_tiers(key).items())),
                   self.attempt(lambda: words(f"{a} {'-' if t is None else t}" for a, t in b.map_tints(key).items())),
                   self.attempt(lambda: self.held_items(key)), self.attempt(lambda: self.research(key, counters))]
      return lines

   def held_items(self, key: str) -> str:
      """!An entry's held items.
      @param key  the entry
      @return the line
      """
      items = self.bestiary.held_items(key)
      return "no" if items is None else words(f"{h.item} {h.chance} {h.share}/{h.out_of}" for h in items)

   def habitat(self, key: str) -> str:
      """!An entry's habitat.
      @param key  the entry
      @return the line
      """
      view, bs = self.bestiary.habitat(key), self.editor.bestiary
      if view is None:
         return f"{key} no habitat"

      def text(records: Any) -> str:
         """!The records of a habitat."""
         return words(f"{r.area} {words(r.methods)} {words(r.conditions)} {words(r.tiers)} "
                      f"{words(map(bs.percent, r.shares))}"
                      for r in records)
      return (f"{key} {text(view.computed)} {text(view.records)} {words(view.added)} "
              f"{words(view.removed)} {word(view.hidden)}")

   def research(self, key: str, counters: dict[str, int]) -> str:
      """!An entry's research.
      @param key       the entry
      @param counters  its counters
      @return the line
      """
      view = self.bestiary.research_preview(key, counters)
      if view is None:
         return f"{key} no research"
      tasks = words(f"{t.task} {t.counter} {t.value} {t.reached}/{t.steps} {t.points}" for t in view.tasks)
      return f"{key} {tasks} {view.points} {view.level} {words(view.levels)}"

   def compiled(self) -> list[str]:
      """!What the engine gets.
      @return the lines
      """
      made = self.bestiary.compile()[0]
      if made is None:
         return ["not compiled"]
      params = [" ".join(map(word, (p["name"], p["kind"], p["list"], p["storage"] == "save", p["bytes"], p["signed"],
                                    p["min"],
                                    p["max"], p.get("choices", []), p.get("flags", []),
                                    p.get("max_items", p.get("text_max", 0)), p["key"]))) for p in made["params"]]
      values = [[str(v) for v in column] for column in made["values"]]
      dexes = [f"{d['name']} {'all' if d['entries'] in (None, 'all') else words(d['entries'])}" for d in made["dexes"]]
      return [f"species {words(made['species'])} save {made['save_bytes']} "
              f"functions {words(f['name'] for f in made['functions'])}",
              f"parameters {words(params)}", f"values {words(values)}", f"dexes {words(dexes)}"]


class Editor:
   """!The Python editor's bestiary code."""

   def __init__(self, engine: Path, folder: Path) -> None:
      """!Loads the editor.
      @param engine  the engine checkout
      @param folder  an empty folder for the games
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      from capsule_studio.core import bestiary, document, manifest_io, world
      self.engine, self.folder = engine, folder
      self.bestiary, self.world, self.error = bestiary, world, document.DocumentError
      self.manifests = manifest_io
      ## Steps the Python editor crashed at, by name.
      self.crashes: Counter[str] = Counter()

   def bestiary_text(self, data: JsonDict) -> str:
      """!A manifest in the editors' own layout.
      @param data  the manifest
      @return the text
      """
      return self.manifests.dumps(data)

   def play(self, rng: random.Random, number: int) -> Game:
      """!Makes a game and its steps.
      @param rng     the random source
      @param number  the game's number
      @return the game with its answers
      """
      game = Game(self, rng, self.folder / str(number))
      try:
         _ = game.refusal or game.step()
      except (AttributeError, TypeError, KeyError, IndexError):
         self.crashes["opening"] += 1
         return game
      if game.refusal is not None:
         return game
      b = game.bestiary
      for turn in range(STEPS):
         if not game.is_named():
            # no tab of the Python editor can show it: what the compiler says was compared
            if not game.make(["undo"]) or not game.is_named():
               break
            continue
         if turn % 6 == 0:
            counters = {c: rng.choice((0, 1, 3, 12)) for c in b.counters() if isinstance(c, str) and rng.random() < 0.7}
            counters.update({"gone": 1} if rng.random() < 0.05 else {})
            if not game.make(["views", counters, game.pick(b.entry_keys()) or None]):
               break
         if not game.make(game.step()):
            break
      else:
         game.make(["save"])
      return game


def difference(ours: str, theirs: str) -> str:
   """!The places around the first difference of two texts.
   @param ours    Turquoise's
   @param theirs  Python's
   @return the two excerpts
   """
   at = next((i for i, (x, y) in enumerate(zip(ours, theirs)) if x != y), min(len(ours), len(theirs)))
   start = max(0, at - SHOWN_BEFORE)
   return f"      python:    {theirs[start:start + SHOWN]}\n      turquoise: {ours[start:start + SHOWN]}"


def compare(game: Game, answer: JsonDict) -> tuple[str, str] | None:
   """!The first step of a game with another result.
   @param game    the game
   @param answer  the probe's answer
   @return (what it was, the difference), or None
   """
   if game.refusal is not None:
      return None if answer == {"error": game.refusal} else ("opening", f"{game.refusal}\n{str(answer)[:SHOWN]}")
   if "ok" not in answer:
      return "opening", str(answer)
   if len(answer["ok"]) != len(game.answers):
      return "answers", f"{len(answer['ok'])} of {len(game.answers)}"
   for step, theirs, ours in zip(game.steps, game.answers, answer["ok"]):
      ours = [ours[0], ours[1], ours[2]]
      theirs = json.loads(json.dumps(theirs).replace(f"/{PYTHON}/", f"/{TURQUOISE}/"))
      ours[1] = json.dumps(json.loads(ours[1]), indent=2, ensure_ascii=False)
      if ours != theirs or json.dumps(ours) != json.dumps(theirs):
         part = next(i for i in range(3) if json.dumps(ours[i]) != json.dumps(theirs[i]))
         return json.dumps(step)[:SHOWN], difference(json.dumps(ours[part], ensure_ascii=False),
                                                     json.dumps(theirs[part], ensure_ascii=False))
   return None


def ask(probe: Path, requests: list[JsonDict]) -> list[JsonDict]:
   """!Runs requests.
   @param probe     the probe program
   @param requests  the requests
   @return its answers
   """
   lines = "".join(json.dumps(r) + "\n" for r in requests)
   done = subprocess.run([str(probe)], input=lines, capture_output=True, text=True, encoding="utf-8", check=False)
   answers = [json.loads(line) for line in done.stdout.split("\n") if line]
   if len(answers) != len(requests):
      raise SystemExit(f"the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}")
   return answers


def differing_files(game: Game) -> list[str]:
   """!The files of a game the two editors saved with other bytes.
   @param game  the game
   @return their names
   """
   ours, theirs = game.folder / TURQUOISE, game.folder / PYTHON
   names = [p.relative_to(theirs) for p in theirs.rglob("*.json")]
   # the world's other documents are saved by their own pages
   names = [n for n in names if n.name in ("bestiary.json", "project.json")]
   return [f"{game.folder.name}/{n}" for n in names
           if not (ours / n).exists() or (ours / n).read_bytes() != (theirs / n).read_bytes()]


def differing_names(editor: Editor, probe: Path, games: list[Game]) -> list[str]:
   """!The manifests whose names for scripts differ.
   @param editor  the Python editor
   @param probe   the probe program
   @param games   the games
   @return what differs
   """
   compiler = editor.bestiary.compiler()
   asked = [str(g.folder / TURQUOISE / "data/bestiary.json") for g in games
            if (g.folder / TURQUOISE / "data/bestiary.json").exists()]
   bad = []
   for path, answer in zip(asked, ask(probe, [{"call": "bestiary names", "path": p} for p in asked])):
      try:
         found = compiler.script_names(path)
         wanted: Any = {"ok": [found[k] for k in ("entries", "params", "functions", "areas", "dexes", "save_params")] +
                        [dict(sorted(found["ids"].items()))]}
      except compiler.ManifestError as error:
         wanted = {"error": str(error)}
      except (TypeError, AttributeError, KeyError):
         continue
      if wanted != answer:
         given, right = json.dumps(answer, ensure_ascii=False), json.dumps(wanted, ensure_ascii=False)
         bad.append(f"{path}\n{difference(given, right)}")
   return bad


def differing_maps(editor: Editor, probe: Path) -> tuple[int, list[str]]:
   """!Compares the small pictures of the maps of the engine's own worlds.
   @param editor  the Python editor
   @param probe   Turquoise's program for the comparisons
   @return how many maps were drawn, and those whose pictures differ
   """
   from capsule_studio.core import mapview
   from capsule_studio.core.world import Project
   count, bad = 0, []
   worlds = sorted(path for place in WORLDS for path in editor.engine.glob(place))
   for path, answer in zip(worlds, ask(probe, [{"call": "small maps", "path": str(p)} for p in worlds])):
      world = Project.open(path)
      for name in world.map_names():
         made, error = world.compiled_map(name)
         if made is None and "map_kinds" in str(error):
            # The Python editor compiles a map without the world's kinds, so it refuses one that has a kind.
            continue
         picture = mapview.minimap(made) if made is not None else None
         wanted = None if picture is None else [picture[0], picture[1], list(picture[2])]
         count += wanted is not None
         if answer["ok"].get(name) != wanted:
            bad.append(f"{path.relative_to(editor.engine)} {name}")
   return count, bad


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Turquoise's bestiary with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--games", type=int, default=150)
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--show", type=int, default=MAX_SHOWN)
   options = parser.parse_args()
   rng, probe = random.Random(options.seed), options.probe.resolve()
   with tempfile.TemporaryDirectory() as folder:
      editor = Editor(options.engine.resolve(), Path(folder).resolve())
      games = [editor.play(rng, n) for n in range(options.games)]
      requests = [{"call": "bestiary", "folder": str(g.folder / TURQUOISE), "engine": str(editor.engine),
                   "create": g.is_new,
                   "steps": g.steps, "open": ["data/world.json", "data/encounters/pond.json",
                                              "data/encounters/cave.json",
                                              "battle/battle.json"]} for g in games]
      answers = ask(probe, requests)
      found = [(g, compare(g, a)) for g, a in zip(games, answers)]
      bad = [(g, b) for g, b in found if b is not None]
      saved = [g for g, b in found if b is None and g.steps and g.steps[-1] == ["save"]]
      files = [n for g in saved for n in differing_files(g)]
      names = differing_names(editor, probe, games)
      drawn, pictures = differing_maps(editor, probe)
   steps = [(s, a) for g in games for s, a in zip(g.steps, g.answers)]
   refused = sum("error" in a[0] for _s, a in steps)
   compiling = sum(not any(p.startswith("error") for p in a[2]) for _s, a in steps)
   print(f"{len(games)} games, {len(steps)} steps ({refused} refused, {compiling} compiling after), "
         f"{len(bad)} games differ, "
         f"{len(saved)} saved, {len(files)} files differ {files[:options.show]}, {len(names)} name lists differ; "
         f"{drawn} small maps, {len(pictures)} differ {pictures[:options.show]}; "
         f"Python crashes: {dict(editor.crashes)}")
   for game, (step, text) in bad[:options.show]:
      print(f"   game {game.folder.name}: {step}\n{text}")
   for text in names[:options.show]:
      print(f"   names {text}")
   done = Counter(s[0] for s, a in steps if "ok" in a[0])
   missing = sorted({s[0] for s, _a in steps} - set(done))
   print(f"   made: {dict(sorted(done.items()))}" + (f"\n   always refused: {missing}" if missing else ""))
   return 1 if bad or files or names or pictures else 0


if __name__ == "__main__":
   sys.exit(main())
