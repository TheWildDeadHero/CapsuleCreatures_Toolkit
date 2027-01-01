#!/usr/bin/env python3
"""!Compares Jade's tileset edits with the Python editor's core/tilesets.py and world.py (see parity.py for how to run
it): random edits of the sample tilesets and of worlds whose maps follow them, and the pictures of sheets."""
from __future__ import annotations

import copy
import json
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

import parity
from worlds import copy_world

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits per tileset and round.
EDITS = 60
## Edits of a world's tilesets per round.
WORLD_EDITS = 25
## Display frames at which animations are compared.
TIMES = [0, 1, 7, 15, 16, 17, 31, 100, 255, 1000, 65537]


class Editor:
   """!Makes random edits as Jade's probe takes them, and runs them in Python."""

   def __init__(self, both: parity.Both, data: JsonDict) -> None:
      """!Starts with a tileset.
      @param both  both sides
      @param data  its manifest
      """
      from capsule_studio.core import tilesets
      from capsule_studio.core.document import Document
      ## Random numbers.
      self.random = both.random
      ## The Python editor's module.
      self.module = tilesets
      ## The document edited.
      self.doc = Document(copy.deepcopy(data), schema="capsule.tileset/2")

   def names(self, kind: str) -> list[str]:
      """!Names in a list of the tileset, and one that isn't there."""
      return [e["name"] for e in self.doc.data.get(kind, []) if "name" in e] + ["nothing"]

   def make(self) -> list[Any]:
      """!A random edit.
      @return [name, arguments...]
      """
      r, mt, sheet = self.random, self.random.choice(self.names("metatiles")), self.random.choice(self.names("sheets"))
      count = len(self.doc.data.get("animations", []))
      tile = f"{sheet}:{r.randrange(8)}{r.choice(['', '', 'h', 'v', 'hv'])}"
      target: JsonDict = {r.choice(["at", "tiles"]): r.choice([r.randrange(9), f"{sheet}:{r.randrange(9)}"]),
                          "offset": r.randrange(4), "phase": r.choice([None, 0, 5, 200])}
      change = r.choice([{"period": r.choice([0, 8, 300])}, {"phase": r.choice([None, 3, 40])},
                         {"count": r.choice([0, 2])},
                         {"from_sheet": r.choice([True, False])}, {"on_shift": r.choice(["keep", "reload", "x"])},
                         {"name": r.choice([None, "wave"])}, {"frames": sheet}, {"at": r.randrange(5)}, {"tiles": tile},
                         {"wrong": 1, "also": 2}])
      place = r.choice([{"tile": r.choice([0, 100, 1024, -1])}, {"tiles": r.choice([1, 64, 2000])}, {"sheet": sheet},
                        {"palette": r.choice([0, 3, 13])}, {"palettes": r.choice([0, 1, 5, 14])}, {"x": 1}])
      edits: list[list[Any]] = [
         ["add_metatile", mt, [tile, None, None, tile]], ["place", mt, r.randrange(4), sheet, 4, r.randrange(8),
                                                          r.randint(1, 2), r.randint(1, 2), r.random() < .5,
                                                          r.random() < .5],
         ["toggle_flip", mt, r.randrange(4), r.choice("hv")], ["rename_metatile", mt, r.choice([mt, "new", "a/b", ""])],
         ["remove_metatile", mt], ["set_transparent", sheet, r.choice([None, "#FF00ff", "red"])], ["set_place", place],
         ["set_bank_color", r.randrange(3), r.randrange(17), r.choice(["#ABCDEF", "x"])], ["remove_last_bank"],
         ["add_fixed_metatile", mt], ["set_entry", mt, r.randrange(5), r.choice([0, 5, 65535, 65536])],
         ["add_animation", "a", sheet, r.choice([None, tile])], ["set_animation", r.randint(0, count), change],
         ["remove_animation", r.randint(0, count)],
         ["set_targets", r.randint(0, count), r.choice([None, [target], [target, dict(target, offset=0)], []])],
         ["add_target", r.randint(0, count), r.choice([r.randrange(9), tile]), r.randrange(3)],
         ["remove_target", r.randint(0, count), r.randrange(3)]]
      edit = r.choice(edits)
      # Edits on something that isn't there are Python errors without a message of the editor.
      if edit[0] in ("add_target", "remove_target", "use_targets") and edit[1] >= count:
         return ["remove_last_bank"]
      return edit

   def run(self, edit: list[Any]) -> str | None:
      """!Runs an edit in Python.
      @param edit  make()'s result
      @return None or the refusal
      """
      doc, m = self.doc, self.module
      name, *given = edit
      calls: dict[str, Callable[[], Any]] = {
         "place": lambda: m.place(doc, given[0], given[1], m.block(*given[2:])),
         "set_place": lambda: m.set_place(doc, **given[0]),
         "add_animation": lambda: m.add_animation(doc, given[0], given[1], tiles=given[2]),
         "set_animation": lambda: m.set_animation(doc, given[0], **given[1])}
      try:
         with doc.edit("edit"):
            calls.get(name, lambda: getattr(m, name)(doc, *given))()
      except ValueError as e:
         return str(e)
      return None


def random_edits(both: parity.Both, data: JsonDict, note: str) -> None:
   """!Runs the same random edits on both sides.
   @param both  both sides
   @param data  a tileset
   @param note  what it is
   @return None
   """
   editor, edits, outcome = Editor(both, data), [], []
   for _ in range(EDITS):
      edits.append(copy.deepcopy(editor.make()))
      outcome.append(editor.run(copy.deepcopy(edits[-1])))
   both.check("tileset.edits", lambda: [*outcome, editor.doc.data], note=note, data=data, edits=edits)


def compare_pictures(both: parity.Both, path: Path, data: JsonDict) -> None:
   """!Compares sheets' pictures and running animations.
   @param both  both sides
   @param path  the tileset's file
   @param data  its manifest
   @return None
   """
   import map_compiler as mc
   from capsule_studio.core import mapview, tilesets

   def compiled() -> Any:
      return mc.compile_tileset("t", path, {"normal": 0}, [], {path: data})

   def pictures(bank: int) -> list[Any]:
      ts = compiled()
      return [[w, h, bytes(px).hex()] for w, h, px in (mapview.sheet_image(ts, s, bank) for s in ts.sheets)]

   def frames() -> list[Any]:
      ts = compiled()
      return [[tilesets.target_frames(ts, i, t) for t in TIMES] for i in range(len(ts.animations))]

   for bank in (0, 1, 5):
      both.check("tileset.pictures", lambda b=bank: pictures(b), note=str(path), path=str(path), data=data, bank=bank)
   both.check("tileset.frames", frames, note=str(path), path=str(path), data=data, times=TIMES)
   both.check("tileset.saved", lambda: compiled().target_saved, note=str(path), path=str(path), data=data)


def edit_worlds(both: parity.Both, world: Path) -> None:
   """!Edits the tilesets of a world in both editors and compares every file saved.
   @param both   both sides
   @param world  the world file
   @return None
   """
   from capsule_studio.core import tilesets
   from capsule_studio.core.world import Project
   with tempfile.TemporaryDirectory() as folder:
      copies = [copy_world(both.engine, world, Path(folder) / side).parent for side in ("python", "jade")]
      project = Project.open(copies[0] / "world.json")
      edits: list[list[str]] = []
      changed: list[Any] = []
      for _ in range(WORLD_EDITS):
         name = both.random.choice(project.tileset_names())
         mt = both.random.choice([*project.metatile_names(name), "nothing"])
         kind = both.random.choice(["rename", "remove", "add"])
         edits.append([kind, name, mt, both.random.choice(["fresh", f"{mt}_b"])])
         if tilesets.is_fixed(project.tileset(name)) and kind == "add":
            edits[-1][0] = "rename"
         kind, name, mt, new = edits[-1]
         try:
            if kind == "rename":
               changed.append(project.rename_metatile(name, mt, new))
            else:
               followed: list[str] = []
               before = project.metatile_names(name)

               def change(doc: Any, k: str = kind, m: str = mt) -> None:
                  if k == "remove":
                     tilesets.remove_metatile(doc, m)
                  else:
                     tilesets.add_metatile(doc, m, [None] * 4)

               project.edit_tileset(name, "Edit", change)
               followed = [n for n in project.map_names() if before != project.metatile_names(name)
                           and project.map_head(n)["all"] and name in project.map_head(n)["tilesets"]]
               changed.append(followed)
         except ValueError as e:
            changed.append(str(e))
      companions = {n: project.companions(n) for n in project.tileset_names()}
      checks = [project.check_events(), project.check_encounters(), project.validate()]
      project.save_all()
      both.check("world.edit_tilesets", lambda: json.loads(json.dumps([*changed, companions, *checks]).replace(
                 str(copies[0]), str(copies[1]))), note=str(world), path=str(copies[1] / "world.json"), edits=edits)
      for file in sorted(p for p in copies[0].rglob("*") if p.is_file()):
         twin = copies[1] / file.relative_to(copies[0])
         if not twin.exists() or twin.read_bytes() != file.read_bytes():
            both.failures.append(f"{world}: {file.relative_to(copies[0])} differs")
         else:
            both.counts["files alike"] = both.counts.get("files alike", 0) + 1


def compare_overviews(both: parity.Both, world: Path) -> None:
   """!Draws every map of a world small in both editors.
   @param both   both sides
   @param world  the world file
   @return None
   """
   from capsule_studio.core import mapview
   from capsule_studio.core.world import Project
   project = Project.open(world)
   # The Python editor compiles a single map without the world's map kinds and refuses one that names a kind.
   names = [n for n in project.map_names() if "kind" not in project.map(n).data]

   def overview(name: str) -> Any:
      """!A map's picture, or why it does not compile."""
      compiled, error = project.compiled_map(name)
      if compiled is None:
         return error
      w, h, rgba = mapview.minimap(compiled)
      return [w, h, bytes(rgba).hex()]
   both.check("world.overviews", lambda: [overview(n) for n in names], note=str(world), path=str(world), maps=names)


def compare(both: parity.Both) -> None:
   """!Compares edits and pictures of every sample tileset, then edits of whole worlds.
   @param both  both sides
   @return None
   """
   worlds = [both.engine / f / "world.json"
             for f in ("apps/sandbox_map/data", "tests/data/maps", "tests/data/doors_overrides")]
   for world in worlds:
      compare_overviews(both, world)
      for relative in json.loads(world.read_text(encoding="utf-8")).get("tilesets", {}).values():
         path = (world.parent / relative).resolve()
         data = json.loads(path.read_text(encoding="utf-8"))
         compare_pictures(both, path, data)
         for _ in range(both.rounds):
            random_edits(both, data, str(path))
   for _ in range(both.rounds):
      random_edits(both, {"schema": "capsule.tileset/2", "id": "empty", "sheets": [], "metatiles": []},
                   "an empty tileset")
      for world in worlds:
         edit_worlds(both, world)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
