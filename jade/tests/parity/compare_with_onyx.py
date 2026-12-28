#!/usr/bin/env python3
"""!Checks that Jade and the Python editor (ProjectOnyx) do the same thing with the same files.

For every world of an engine checkout:
  - compile: every map, compiled by the engine's map compiler and by Jade, is compared field by field (tiles, map
    entries, palettes, animations, chunks, border ...); a map one refuses, the other must refuse in the same words;
  - layout: every JSON file written by both editors' writers is compared byte for byte;
  - edit: random edits (painting, filling, layers, border, tilesets, undo and redo) run in both editors on copies of
    the world, and the saved files are compared byte for byte;
  - broken: maps and tilesets damaged at random must be accepted or refused by both.

   python3 compare_with_onyx.py --engine ENGINE --toolkit TOOLKIT --jade "dotnet path/to/jade.dll" [--rounds N]
"""
from __future__ import annotations

import argparse
import copy
import json
import os
import random
import shlex
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Iterator
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits per round.
EDITS_PER_ROUND = 40
## Damaged worlds tried per round.
BROKEN_PER_ROUND = 6
## Tools of the map editor that change cells.
TOOLS = ("paint", "rectangle", "fill", "clear", "erase")
## Attribute fields the tools paint.
FIELDS = ("collision", "elevation", "behavior", "encounter", "slot", "env")
## Cells around the map's chunks edits may reach (they add chunks).
REACH = 6
## Longest side of a random rectangle, stroke or stamp, in metatiles.
MAX_SPAN = 5
## Values put into a damaged manifest.
BROKEN_VALUES = (None, True, -1, 0, 3, 99999, 1.5, "", "nothing", "a:b", [], [1], {}, {"x": 1})
## What Jade refuses in a damaged file that the engine's compiler lets through (names that aren't text, {} for a list).
STRICTER = ("must be text", "must be a list")
## Folders with worlds, below the engine checkout.
WORLD_FOLDERS = ("apps", "tests")


class Mismatch(Exception):
   """!The two editors disagree."""


class Checker:
   """!Runs the comparisons and counts them."""

   def __init__(self, engine: Path, toolkit: Path, jade: str, seed: int) -> None:
      """!Loads the Python editor.
      @param engine   engine checkout
      @param toolkit  toolkit checkout
      @param jade     command line that starts Jade
      @param seed     random seed
      """
      ## Engine checkout.
      self.engine = engine
      ## Command that starts Jade.
      self.jade = shlex.split(jade)
      ## Random numbers.
      self.random = random.Random(seed)
      ## Comparisons made, by kind.
      self.counts: dict[str, int] = {}
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(toolkit / "editor"))
      from capsule_studio.core import engine as studio_engine, manifest_io, maps, world
      ## The Python editor's map functions.
      self.maps = maps
      ## The Python editor's world module.
      self.world = world
      ## The Python editor's JSON files.
      self.manifest_io = manifest_io
      ## The engine's map compiler.
      self.compiler = studio_engine.tool("map_compiler")

   def count(self, kind: str) -> None:
      """!Notes a comparison that agreed.
      @param kind  what was compared
      @return None
      """
      self.counts[kind] = self.counts.get(kind, 0) + 1

   def run_jade(self, *arguments: str | Path) -> str:
      """!Runs Jade's command line.
      @param arguments  its arguments
      @return what it printed
      """
      done = subprocess.run([*self.jade, *map(str, arguments)], capture_output=True, text=True, check=False)
      if done.returncode != 0:
         raise Mismatch(f"jade {arguments[0]} failed: {done.stderr.strip()[:2000]}")
      return done.stdout

   def worlds(self) -> list[Path]:
      """!The worlds of the engine checkout.
      @return world files
      """
      return sorted(p for folder in WORLD_FOLDERS for p in (self.engine / folder).rglob("world.json"))

   # -- compiling ----------------------------------------------------------------------------------------------------

   def python_dump(self, path: Path) -> JsonDict:
      """!Every map of a world compiled by the engine's map compiler, in the form `jade dump` prints.
      @param path  world file
      @return map name -> compiled map, or the error's text
      """
      project = self.world.Project.open(path)
      out: JsonDict = {}
      mc = self.compiler
      w = project.world.data
      behaviors = project.behavior_names() or None
      for name in project.map_names():
         doc = project.map(name)
         uses = [t for t in self.maps.tilesets_of(doc.data, project.tileset_names()) if t in project.tileset_names()]
         tilesets, error = project.compiled_tilesets(uses)
         if error is not None:
            out[name] = error
            continue
         try:
            compiled = mc.compile_map(name, doc.path, tilesets, behaviors, sources={doc.path: doc.data},
                                      tags=mc.map_tags(w), darkest=len(mc.darkness_levels(w)), kinds=mc.map_kinds(w))
            out[name] = self.shaped(compiled)
         except Exception as e:   # the compiler's own errors, and Python's on input it does not expect
            out[name] = str(e)
      return out

   @staticmethod
   def shaped(m: JsonDict) -> JsonDict:
      """!A compiled map in the form `jade dump` prints.
      @param m  compile_map() result
      @return JSON object
      """
      def tile(t: Any) -> str:
         """!A tile as 64 hex digits."""
         return "".join(f"{v:x}" for row in t for v in row)

      return {
         "key": m["key"], "layers": [list(ly) for ly in m["layers"]], "dictionary": m["dictionary"],
         "metatiles": m["metatiles"], "tiles": [tile(t) for t in m["tiles"]], "palettes": m["palettes"],
         "anims": [[a["name"], a["count"], a["period"], a["flags"], [[tile(t) for t in f] for f in a["frames"]],
                    [[a["first"], 0, a["phase"]]] + [list(t) for t in a["targets"]]] for a in m["anims"]],
         "chunks": [[c[0], c[1], c[2], c[3]] for c in m["chunks"]],
         "grid": [m["grid_x0"], m["grid_y0"], m["grid_w"], m["grid_h"]],
         "border_area": [*m["phase"], m["border_w"], m["border_h"]], "border": m["border"],
         "backdrop": m["backdrop"], "flags": m["flags"], "darkness": m["darkness"], "tags": m["tags"],
         "object_view": list(m["object_view"]),
         "override_sets": [[s["name"], *s["persist"],
                            [[x, y, k, None if e is None else list(e), mt] for x, y, k, e, mt in s["cells"]]]
                           for s in m["override_sets"]],
      }

   def compare_compiles(self, path: Path, exact_errors: bool = True) -> None:
      """!Compares both compilers on a world.
      @param path          world file
      @param exact_errors  whether refusals must use the same words (else both must refuse)
      @return None
      """
      ours = self.python_dump(path)
      theirs = json.loads(self.run_jade("dump", path))
      if list(ours) != list(theirs):
         raise Mismatch(f"{path}: different maps")
      for name, a in ours.items():
         b = theirs[name]
         if not exact_errors and isinstance(b, str) and any(words in b for words in STRICTER):
            self.count("refusals" if isinstance(a, str) else "refused by Jade alone")
            continue
         if isinstance(a, str) or isinstance(b, str):
            if type(a) is not type(b) or (exact_errors and a != b):
               raise Mismatch(f"{path} {name}:\n  python: {a if isinstance(a, str) else 'compiles'}\n"
                              f"  jade:   {b if isinstance(b, str) else 'compiles'}")
            self.count("refusals")
            continue
         for key in a:
            if json.loads(json.dumps(a[key])) != b[key]:
               raise Mismatch(f"{path} {name}: {key} differs")
         self.count("maps compiled")

   # -- editing ------------------------------------------------------------------------------------------------------

   def random_cells(self, data: JsonDict) -> list[list[int]]:
      """!A random stroke around a map's painted area.
      @param data  map manifest
      @return [x, y] cells, neighbours in order
      """
      box = self.maps.bounds(data) or (0, 0, 0, 0)
      x = self.random.randint(box[0] - REACH, box[2] + REACH)
      y = self.random.randint(box[1] - REACH, box[3] + REACH)
      w, h = self.random.randint(1, MAX_SPAN), self.random.randint(1, MAX_SPAN)
      return [[cx, cy] for cx, cy in self.maps.rect_cells(x, y, x + w - 1, y + h - 1)]

   def random_stamp(self, names: list[str]) -> list[list[str | None]]:
      """!A random stamp with at least one metatile.
      @param names  metatiles offered
      @return rows of names
      """
      w, h = self.random.choice([(1, 1), (1, 1), (2, 2), (3, 1), (2, 3)])
      rows: list[list[str | None]] = [[self.random.choice([*names[:MAX_SPAN], None, self.random.choice(names)])
                                       for _ in range(w)] for _ in range(h)]
      rows[0][0] = self.random.choice(names)
      return rows

   def random_action(self, project: Any, name: str) -> JsonDict:
      """!One random edit that fits the map's current state.
      @param project  the Python editor's world
      @param name     map name
      @return an action of `jade edit`
      """
      data = project.map(name).data
      layers = len(self.maps.layers_of(data))
      uses = [t for t in self.maps.tilesets_of(data, project.tileset_names()) if t in project.tileset_names()]
      names = [f"{t}/{m}" for t in uses for m in project.metatile_names(t)]
      kind = self.random.choice(["apply"] * 10 + ["undo", "undo", "redo", "border", "border", "resize_border",
                                                  "add_layer", "remove_layer", "set_layer", "set_uses_all", "trim",
                                                  "set_tilesets", "set_backdrop"])
      if kind == "apply" and names:
         action: JsonDict = {"action": "apply", "tool": self.random.choice(TOOLS), "cells": self.random_cells(data)}
         if layers and self.random.random() < 0.7:
            action |= {"layer": self.random.randrange(layers), "stamp": self.random_stamp(names)}
         else:
            known = project.behavior_names()
            field = self.random.choice([f for f in FIELDS if known or f != "behavior"])
            action |= {"layer": None, "field": field,
                       "value": self.random.randint(0, self.maps.cell_fields()[field][0]),
                       "behavior": self.random.choice(known) if known else None}
         return action
      if kind == "border" and layers:
         w, h, _patterns = self.maps.border_of(data)
         return {"action": "paint_border", "layer": self.random.randrange(layers), "tool": "clear",
                 "cells": [[self.random.randrange(w), self.random.randrange(h)]]}
      if kind == "resize_border":
         return {"action": kind, "w": self.random.randint(1, 4), "h": self.random.randint(1, 4)}
      if kind == "add_layer" and self.maps.free_bgs(data):
         return {"action": kind, "bg": self.random.choice(self.maps.free_bgs(data))}
      if kind == "remove_layer" and layers > 1:
         return {"action": kind, "layer": self.random.randrange(layers)}
      if kind == "set_layer" and layers:
         k = self.random.randrange(layers)
         return {"action": kind, "layer": k, "purpose": self.random.choice(self.maps.PURPOSES),
                 "bg": self.random.choice([*self.maps.free_bgs(data), self.maps.layers_of(data)[k]["bg"]]),
                 "priority": self.random.randint(0, 3)}
      if kind == "set_uses_all":
         return {"action": kind, "all": self.random.random() < 0.5}
      if kind == "set_tilesets" and project.tileset_names():
         all_names = project.tileset_names()
         return {"action": kind, "tilesets": self.random.sample(all_names, self.random.randint(1, len(all_names)))}
      if kind == "set_backdrop":
         return {"action": kind, "color": f"#{self.random.randrange(1 << 24):06x}"}
      return {"action": kind if kind in ("undo", "redo", "trim") else "undo"}

   def python_action(self, project: Any, name: str, a: JsonDict) -> None:
      """!Runs an action as the Python editor's map panel does (ui/editors/mapedit.py).
      @param project  its world
      @param name     map name
      @param a        the action
      @return None
      """
      maps, doc = self.maps, project.map(name)
      names_of = project.metatile_names
      kind = a["action"]
      if kind in ("undo", "redo"):
         doc.undo() if kind == "undo" else doc.redo()
         return

      def change() -> None:
         """!The edit's content."""
         if kind == "apply":
            self.python_apply(project, doc, a)
         elif kind == "paint_border":
            maps.paint_border(doc, a["layer"], a["cells"], None, names_of)
         elif kind == "resize_border":
            maps.resize_border(doc, a["w"], a["h"], names_of)
         elif kind == "add_layer":
            maps.add_layer(doc, a["bg"])
         elif kind == "remove_layer":
            maps.remove_layer(doc, a["layer"])
         elif kind == "set_layer":
            maps.set_layer(doc, a["layer"], a["bg"], a["priority"], a["purpose"])
         elif kind == "set_uses_all":
            (maps.set_all if a["all"] else maps.set_listed)(doc, names_of)
         elif kind == "set_tilesets" and project.tileset_names():
            world_names = project.tileset_names()
            maps.set_tilesets(doc, sorted(a["tilesets"], key=world_names.index), world_names, names_of)
         elif kind == "set_backdrop":
            doc.data["backdrop"] = a["color"]
         elif kind == "trim":
            maps.trim(doc)

      try:
         with doc.edit(kind):
            change()
      except ValueError:
         pass   # refused: the panel shows the reason and changes nothing

   def python_apply(self, project: Any, doc: Any, a: JsonDict) -> None:
      """!The panel's apply_tool() and apply_attribute().
      @param project  the world
      @param doc      map Document
      @param a        the action
      @return None
      """
      maps, tool, layer = self.maps, a["tool"], a["layer"]
      cells = [tuple(c) for c in a["cells"]]
      if tool == "erase":
         for x, y in cells:
            maps.erase(doc, x, y)
         maps.trim(doc)
         maps.compact_dictionary(doc)
         maps.compact_behaviors(doc)
         return
      if layer is None:
         if tool == "clear" or not any(maps.is_painted(doc.data, x, y) for x, y in cells):
            return
         field, value = a["field"], a["value"]
         if field == "behavior":
            value = maps.behavior_index(doc, a["behavior"], project.behavior_names())
         elif field == "encounter":
            value = bool(value)
         for x, y in cells:
            if tool == "fill":
               maps.fill_attributes(doc, x, y, field, value)
            else:
               maps.set_attributes(doc, x, y, **{field: value})
         maps.compact_behaviors(doc)
         return
      if tool == "clear":
         for x, y in cells:
            maps.paint(doc, layer, x, y, None)
      else:
         stamp = a["stamp"]
         pattern = [[None if n is None else maps.dictionary_index(doc, n, project.metatile_names) for n in row]
                    for row in stamp]
         if tool == "fill":
            maps.fill(doc, layer, *cells[0], None, pattern)
         else:
            covered = cells
            if tool == "paint" and (len(stamp), len(stamp[0])) != (1, 1):
               covered = list(dict.fromkeys(c for x, y in cells for c in maps.stamp_cells(stamp, x, y)))
            maps.stamp(doc, layer, covered, pattern, *cells[0])
      maps.compact_dictionary(doc)

   @staticmethod
   def copy_world(path: Path, target: Path) -> Path:
      """!Copies a world's folder, with the folders beside it when the world names files there.
      @param path    world file
      @param target  folder to make
      @return the copy's world file
      """
      w = json.loads(path.read_text(encoding="utf-8"))
      outside = any(rel.startswith("..") for rel in [*w["maps"].values(), *w.get("tilesets", {}).values()])
      root = path.parent.parent if outside else path.parent
      shutil.copytree(root, target)
      return target / path.relative_to(root)

   def write_out_empty_grids(self, path: Path) -> None:
      """!Replaces the null grids of a world's maps ("this layer shows nothing in this chunk") by empty ones: the
      Python editor stops with a TypeError when such a layer is painted, Jade paints it.
      @param path  world file of a copy
      @return None
      """
      size = self.maps.CHUNK
      for rel in json.loads(path.read_text(encoding="utf-8"))["maps"].values():
         file = path.parent / rel
         data = json.loads(file.read_text(encoding="utf-8"))
         for chunk in data.get("chunks", []):
            chunk["layers"] = [g if g is not None else [[None] * size for _ in range(size)]
                               for g in chunk.get("layers", [])]
         file.write_text(json.dumps(data), encoding="utf-8")

   def compare_edits(self, path: Path, scratch: Path) -> None:
      """!Runs the same random edits in both editors on copies of a world and compares the files.
      @param path     world file
      @param scratch  empty folder to work in
      @return None
      """
      ours, theirs = scratch / "python", scratch / "jade"
      our_world, their_world = self.copy_world(path, ours), self.copy_world(path, theirs)
      self.write_out_empty_grids(our_world)
      self.write_out_empty_grids(their_world)
      project = self.world.Project.open(our_world)
      name = self.random.choice(project.map_names())
      actions = []
      for _ in range(EDITS_PER_ROUND):
         action = self.random_action(project, name)
         self.python_action(project, name, action)
         actions.append(action)
      for doc in project.documents():
         if doc.dirty:
            doc.save()
      script = scratch / "actions.json"
      script.write_text(json.dumps(actions), encoding="utf-8")
      self.run_jade("edit", their_world, name, script)
      for file in sorted(p for p in ours.rglob("*") if p.is_file()):
         twin = theirs / file.relative_to(ours)
         if not twin.is_file() or twin.read_bytes() != file.read_bytes():
            raise Mismatch(f"{path} {name}: {file.relative_to(ours)} differs after the same edits "
                           f"(kept in {self.keep(scratch)})")
      self.counts["edits"] = self.counts.get("edits", 0) + len(actions)
      self.compare_compiles(our_world)

   @staticmethod
   def keep(scratch: Path) -> Path:
      """!Keeps a failed round's files.
      @param scratch  its folder
      @return where they are
      """
      kept = Path(tempfile.mkdtemp(prefix="jade-parity-"))
      shutil.copytree(scratch, kept, dirs_exist_ok=True)
      return kept

   # -- damaged files ------------------------------------------------------------------------------------------------

   def places(self, node: Any) -> Iterator[tuple[Any, Any]]:
      """!Every (container, key) below a JSON value.
      @param node  the value
      @return generator
      """
      if isinstance(node, (dict, list)):
         for key in list(node) if isinstance(node, dict) else range(len(node)):
            yield node, key
            yield from self.places(node[key])

   def compare_broken(self, path: Path, scratch: Path) -> None:
      """!Damages one value of a map or tileset and checks that both compilers take or refuse it.
      @param path     world file
      @param scratch  empty folder to work in
      @return None
      """
      damaged = self.copy_world(path, scratch / "broken")
      w = json.loads(damaged.read_text(encoding="utf-8"))
      files = [*w["maps"].values(), *w.get("tilesets", {}).values()]
      file = damaged.parent / self.random.choice(files)
      good = json.loads(file.read_text(encoding="utf-8"))
      for _ in range(BROKEN_PER_ROUND):
         data = copy.deepcopy(good)
         # cells are most of a map: pick the depth first, so the other keys get their turn
         top = self.random.choice([k for k in data if k != "schema" and (k != "chunks" or self.random.random() < 0.3)])
         container, key = self.random.choice([(data, top), *self.places(data[top])])
         value = self.random.choice(BROKEN_VALUES)
         if isinstance(container, dict) and self.random.random() < 0.2:
            container[self.random.choice(["oops", "editor", "_note", key])] = value
         else:
            container[key] = value
         file.write_text(json.dumps(data), encoding="utf-8")
         try:
            self.compare_compiles(damaged, exact_errors=False)
         except Mismatch as e:
            raise Mismatch(f"{e}\n  damaged: {file.name} {key!r} = {value!r} in "
                           f"{json.dumps(container)[:300]}") from None
         self.count("damaged files")

   # -- file layout --------------------------------------------------------------------------------------------------

   def compare_layouts(self, scratch: Path) -> None:
      """!Compares both writers on every map of the engine, and on numbers and texts that are easy to get wrong.
      @param scratch  empty folder to work in
      @return None
      """
      tricky = {"numbers": [0, -1, 10**30, 1.0, -0.0, 0.1, 1e16, 1.5e-7, 123456789.125, 1e22, 1e-5, 5e-324],
                "text": "quote \" slash \\ tab \t \x01 \x7f \u00e9 \u6f22 \U0001f600 \u2028", "empty": {}, "none": [],
                "wide": ["\U0001f600" * 25, "\u6f22" * 25, "x" * 25], "nested": {"a": {"b": [None, True, False]}}}
      world = self.engine / "apps" / "sandbox_map" / "data"
      folder = scratch / "layout"
      shutil.copytree(world, folder)
      w = json.loads((folder / "world.json").read_text(encoding="utf-8"))
      for name, rel in w["maps"].items():
         data = json.loads((folder / rel).read_text(encoding="utf-8"))
         data["editor"] = tricky
         data.pop("backdrop", None)
         (folder / rel).write_text(json.dumps(data), encoding="utf-8")
         script = scratch / "backdrop.json"
         script.write_text('[{"action": "set_backdrop", "color": "#123456"}]', encoding="utf-8")
         self.run_jade("edit", folder / "world.json", name, script)
         data["backdrop"] = "#123456"
         if (folder / rel).read_text(encoding="utf-8") != self.manifest_io.dumps(data) + "\n":
            raise Mismatch(f"{rel}: written differently")
         self.count("files written")


def main() -> int:
   """!Runs every comparison.
   @return exit status
   """
   parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--jade", required=True)
   parser.add_argument("--rounds", type=int, default=2, help="random rounds per world")
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   checker = Checker(args.engine.resolve(), args.toolkit.resolve(), args.jade, args.seed)
   failures = []

   def attempt(run: Any, *arguments: Any) -> None:
      """!Runs one comparison in a scratch folder, noting a disagreement."""
      with tempfile.TemporaryDirectory() as scratch:
         try:
            run(*arguments, Path(scratch))
         except Mismatch as e:
            failures.append(str(e))

   attempt(checker.compare_layouts)
   for path in checker.worlds():
      attempt(lambda p, _scratch: checker.compare_compiles(p), path)
      for _ in range(args.rounds):
         attempt(checker.compare_edits, path)
         attempt(checker.compare_broken, path)
   print(", ".join(f"{n} {kind}" for kind, n in checker.counts.items()))
   for text in failures:
      print(f"MISMATCH {text}")
   print(f"{len(failures)} mismatches")
   return 1 if failures else 0


if __name__ == "__main__":
   sys.exit(main())
