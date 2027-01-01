#!/usr/bin/env python3
"""!Compares Jasper's door editor with the Python editor's core module doors (see parity.py for how to run it)."""
from __future__ import annotations

import sys
from pathlib import Path
from typing import Any

import edit_run
import parity

## A parsed JSON value.
Json = Any
## The folders with doors, in the engine.
SAMPLES = ["tests/data/doors_overrides", "apps/sandbox_map/data"]
## Edits per run.
EDITS = 30
## Names given to new doors.
NEW_KEYS = ["door:SHED", "door:BIG GATE", "door:SHED ", "gate:X", "door:"]
## Entries typed.
ENTRIES = ["t0", "t1 p2", "t3 h", "t2 p0 hv", "T1 V", "0x1234", "17", "t9", "t1 x", "p1", "", "0x20000", "t1 p16",
           "-1", "t"]
## Names of sounds given.
SOUNDS = [None, "", "sound:DOOR OPEN", "sound:SE_DOOR", "door", "sound:NOWHERE"]


def look(doc: Any, key: str) -> Json:
   """!What the panel shows of a door.
   @param doc  the manifest
   @param key  the door
   @return as Jasper's probe gives it
   """
   from capsule_studio.core import doors
   from capsule_studio.core.world import Project
   a = doc.get(key)
   w, h = doors.cells_of(a)
   layers = doors.layers_of(a)
   frames = 1 if doors.show_of(a) == "tiles" else len(a["frames"])
   seen: dict[str, Json] = {
      "entries": [doors.entry_text(doors.entry(a, c, k, s, f)) for f in range(frames) for c in range(w * h)
                  for k in range(layers) for s in range(len(doors.SLOTS))],
      "open": doors.timeline(a, "open"), "close": doors.timeline(a, "close"), "reverse": doors.is_reverse(a),
      "sounds": doors.sound_problems(doc, a)}
   report = doc.compile_asset(a)
   if not report.ok:
      return seen
   compiled = report.compiled
   shown = ["closed", *range(compiled["frames"])]
   seen["alone"] = [edit_run.digest(doors.render_alone(compiled, f)) for f in shown]
   project = Project.open(doors.worlds_near(doc)[0])
   place = doors.find_anchor(project, key)
   if place is not None:
      name, x, y, how = place
      seen["place"] = [name, x, y, how]
      pictures = [doors.render_on_map(project, name, x, y, compiled, f) for f in shown]
      seen["on_map"] = [None if p is None else edit_run.digest(p) for p in pictures]
   return seen


def operations() -> dict[str, edit_run.Operation]:
   """!The Python editor's edits under the names of Jasper's probe."""
   from capsule_studio.core import doors

   def quiet(call: Any) -> edit_run.Operation:
      """!Drops a result Jasper does not give."""
      def run(*given: Any) -> None:
         call(*given)
      return run
   return {
      "create": quiet(doors.new_door), "cells": doors.set_cells, "layers": doors.set_layers, "show": doors.set_show,
      "exit": lambda d, k, v: doors.set_fields(d, k, exit=v),
      "load_at": lambda d, k, v: doors.set_fields(d, k, load_at="end" if v is None else v),
      "frame_tiles": lambda d, k, v: doors.set_fields(d, k, frame_tiles=v),
      "sounds": lambda d, k, a, b: doors.set_fields(d, k, sounds={"open": a, "close": b}),
      "entry": lambda d, k, c, m, s, text, f: doors.set_entry(d, k, c, m, s, doors.parse_entry(text), f),
      "steps": lambda d, k, which, v: doors.set_steps(d, k, which, doors.reverse_word() if v is None else v),
      "sheet": lambda d, k, path: doors.set_sheet_image(d, k, d.base_dir / path), "look": look}


def random_steps(both: parity.Both, keys: list[str], sheets: list[str]) -> list[Json]:
   """!A list of random edits, each followed by a look at the door.
   @param both    both sides
   @param keys    the doors there are
   @param sheets  palette PNG files of the folder
   @return (operation, arguments...) each
   """
   r = both.random
   out: list[Json] = []
   for _ in range(EDITS):
      key = r.choice(keys)
      frames = r.randrange(4)
      steps = [[r.choice(["closed", 0, 1, 2, 9] if r.random() < .2 else ["closed", 0, 1, 2]), r.choice([1, 4, 7, 7, 0])
                if r.random() < .3 else 3] for _ in range(r.randrange(4))]
      made = r.choice(NEW_KEYS)
      step = r.choice([
         ["create", made, r.choice([1, 2]), r.choice([1, 2, 5]), r.choice(["tiles", "override"]), r.choice([None, 0])],
         ["cells", key, r.choice([1, 2, 3]), r.choice([1, 2, 3])], ["cells", key, r.choice([1, 2]), r.choice([1, 2])],
         ["layers", key, r.choice([1, 2, 3, 5])], ["show", key, r.choice(["tiles", "override"])],
         ["exit", key, r.choice(["down", "up", "left", "right", "odd"])],
         ["load_at", key, r.choice([None, 0, 500, 1023, 2000])], ["frame_tiles", key, r.choice([1, 2, 4, 5, 8])],
         ["sounds", key, r.choice(SOUNDS), r.choice(SOUNDS)],
         ["entry", key, r.randrange(3), r.randrange(2), r.randrange(4), r.choice(ENTRIES), frames],
         ["entry", key, 0, 0, r.randrange(4), r.choice(ENTRIES), 0],
         ["steps", key, r.choice(["open", "close"]), r.choice([None, steps, steps, steps])],
         *([["sheet", key, r.choice(sheets)]] if sheets else [])])
      out += [step, ["look", key]]
      if step[0] == "create" and made.startswith("door:") and made not in keys:
         keys = [*keys, made]
   return out


def with_sheet(folder: Path) -> list[str]:
   """!Writes a palette PNG for a door of one metatile and three frames.
   @param folder  the manifest's folder
   @return its path, relative
   """
   from capsule_studio.core import indexed_png
   pixels = bytes((x // 3 + y // 5) % 16 for y in range(48) for x in range(16))
   (folder / "sheet.png").write_bytes(indexed_png.encode(16, 48, pixels, bytes(range(48))))
   return ["sheet.png"]


def compare(both: parity.Both) -> None:
   """!Edits the sample manifests' doors.
   @param both  both sides
   @return None
   """
   import json
   import shutil
   import tempfile
   for _ in range(both.rounds):
      for sample in SAMPLES:
         with tempfile.TemporaryDirectory() as made:
            folder = Path(made) / "sample"
            shutil.copytree(both.engine / sample, folder)
            sheets = with_sheet(folder)
            data = json.loads((folder / "assets.json").read_text(encoding="utf-8"))
            keys = [a["key"] for a in data["assets"] if a.get("kind") == "door"]
            edit_run.check(both, "doors.edits", folder, "assets.json", "capsule.assets/1",
                           [["look", k] for k in keys] + random_steps(both, keys, sheets), operations())


if __name__ == "__main__":
   sys.exit(parity.main(compare))
