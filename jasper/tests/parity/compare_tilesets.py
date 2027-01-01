#!/usr/bin/env python3
"""!Compares ProjectJasper's changes of tilesets with the Python editor's (editor/capsule_studio/core/tilesets.py).

Both make the same random change, fitting or not, to the engine's sample tilesets and to a fixed one with animations;
the manifests after it, or the refusals, have to be the same.

   python3 jasper/tests/parity/compare_tilesets.py --engine ENGINE --probe jasper/build/jasper_probe
"""
from __future__ import annotations

import argparse
import json
import os
import random
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]

## The toolkit's folder with the Python editor (this file is in jasper/tests/parity).
EDITOR = Path(__file__).resolve().parents[3] / "editor"
SCHEMA = "capsule.tileset/2"
FLIP_H, FLIP_V = 0x400, 0x800
## Values for fields, fitting and not.
COLORS = ("#112233", "#AABBCC", "red", "#12", "")
NUMBERS = (0, 1, 2, 5, 15, 16, 17, 31, 32, 254, 255, 256, 1023, 1024, 0xFFFF, -1, True, None, "3")
WORDS = ("keep", "reload", "restart", "jump", "main", "", None, 4)
NEW_NAMES = ("fresh", "a/b", "", "grass", "one")
## A tileset of raw entries; without its image it can be changed, not compiled.
FIXED = {"schema": SCHEMA, "id": "fixed",
         "place": {"sheet": "main", "tile": 16, "tiles": 32, "palette": 2, "palettes": 3},
         "sheets": [{"name": "main", "image": "main.png", "indexed": True}],
         "palettes": [["#000000"] * 16, ["#102030"] * 16],
         "metatiles": [{"name": "one", "entries": [16, 17, 18, 19]}, {"name": "two", "entries": [0x2410, 0, 0, 5]}],
         "animations": [{"name": "sea", "frames": "main", "at": 3, "period": 8, "phase": 2},
                        {"name": "sand", "frames": "main", "targets": [{"at": 1}, {"at": 4, "offset": 2}]}]}
## An animation added to every other sample, so each has some.
ANIMATIONS = [{"name": "sway", "count": 2, "phase": 3}, {"name": "glow", "on_shift": "reload"}]
MAX_SHOWN = 6


class Editor:
   """!The Python editor's tileset code on copies of the samples."""

   def __init__(self, engine: Path, folder: Path) -> None:
      """!Copies the samples.
      @param engine  the engine checkout
      @param folder  an empty folder for the copies
      """
      os.environ["CAPSULE_ENGINE"] = str(engine)
      sys.path.insert(0, str(EDITOR))
      from capsule_studio.core import document, tilesets
      self.document, self.tilesets = document, tilesets
      self.files: list[Path] = []
      found = [(p, json.loads(p.read_text(encoding="utf-8"))) for p in sorted(engine.glob("apps/**/*.json"))]
      for path, data in [(p, d) for p, d in found if isinstance(d, dict) and d.get("schema") == SCHEMA]:
         # beside the original: its images are found from there
         names = [s["name"] for s in data.get("sheets", [])]
         if names and "place" not in data:
            data["animations"] = [{**a, "frames": names[-1], "tiles": f"{names[0]}:0"} for a in ANIMATIONS]
         images = [s["image"] for s in data.get("sheets", []) if "image" in s]
         copied = folder / f"set{len(self.files)}" / path.name
         for image in images:
            (copied.parent / image).parent.mkdir(parents=True, exist_ok=True)
            (copied.parent / image).write_bytes((path.parent / image).read_bytes())
         self.add(copied, data)
      self.add(folder / "fixed" / "fixed.json", FIXED)
      self.add(folder / "empty" / "empty.json", {"schema": SCHEMA, "id": "empty", "sheets": [], "metatiles": []})

   def add(self, path: Path, data: JsonDict) -> None:
      """!Writes a sample.
      @param path  its file
      @param data  its manifest
      """
      path.parent.mkdir(parents=True, exist_ok=True)
      path.write_text(json.dumps(data), encoding="utf-8")
      self.files.append(path)

   def change(self, rng: random.Random) -> tuple[JsonDict, Any]:
      """!A random change.
      @param rng  the random source
      @return (request, answer)
      """
      t = self.tilesets
      path = rng.choice(self.files)
      doc = self.document.Document.open(path, SCHEMA)
      sheet = rng.choice([s["name"] for s in doc.data.get("sheets", [])] + ["missing"])
      metatile = rng.choice([m["name"] for m in doc.data.get("metatiles", [])] + ["missing"])
      slot, index = rng.randrange(4), rng.randrange(3)
      flips = rng.choice((0, FLIP_H, FLIP_V, FLIP_H | FLIP_V))
      w, h, color = rng.randint(1, 2), rng.randint(1, 2), rng.choice(COLORS)
      place = {k: rng.choice(NUMBERS) for k in ("tile", "tiles", "palette", "palettes") if rng.random() < 0.4}
      place = {k: v for k, v in place.items() if v is not None}
      fields = {k: rng.choice(NUMBERS) for k in ("count", "period", "phase", "at") if rng.random() < 0.3}
      fields.update({k: rng.choice(WORDS) for k in ("on_shift", "frames") if rng.random() < 0.3})
      fields.update({"from_sheet": rng.choice((True, False, None, 1))} if rng.random() < 0.3 else {})
      ref = t.target_ref_key(doc)
      items = [{ref: rng.choice((1, 7, "main:3")), "offset": rng.choice(NUMBERS[:-1]), "phase": rng.choice(NUMBERS)}
               for _ in range(rng.randrange(4))]
      flags = {"hflip": bool(flips & FLIP_H), "vflip": bool(flips & FLIP_V)}

      def fixed_entry() -> None:
         t.set_entry(doc, metatile, slot, entry)

      entry = rng.choice((0, 5, 0x3FF, 0x2C10, 0xFFFF))
      runs: dict[str, tuple[JsonDict, Callable[[], object]]] = {
         "transparent": ({"name": sheet, "color": rng.choice((color, None))}, lambda: None),
         "place": ({"name": sheet, "index": index, "w": w, "h": h, "columns": 7, "flips": flips, "slot": slot,
                    "metatile": metatile},
                   lambda: t.place(doc, metatile, slot, t.block(sheet, 7, index, w, h, **flags))),
         "flip": ({"name": metatile, "slot": slot, "flips": rng.choice((FLIP_H, FLIP_V))}, lambda: None),
         "add": ({"name": rng.choice((metatile, "new"))}, lambda: None),
         "rename": ({"name": metatile, "new": rng.choice(NEW_NAMES)}, lambda: None),
         "remove": ({"name": metatile}, lambda: t.remove_metatile(doc, metatile)),
         "blocks": ({"name": sheet}, lambda: None),
         "set place": ({"fields": place}, lambda: t.set_place(doc, **place)),
         "bank color": ({"index": index, "slot": rng.choice((0, 3, 15, 16)), "color": color}, lambda: None),
         "remove bank": ({}, lambda: t.remove_last_bank(doc)),
         "add fixed": ({"name": "new"}, lambda: t.add_fixed_metatile(doc, "new")),
         "set entry": ({"name": metatile, "slot": slot, "index": entry}, fixed_entry),
         "set animation": ({"index": index, "fields": fields}, lambda: t.set_animation(doc, index, **fields)),
         "remove animation": ({"index": index}, lambda: t.remove_animation(doc, index)),
         "targets": ({"index": index, "targets": items}, lambda: t.set_targets(doc, index, items)),
         "drop targets": ({"index": index}, lambda: t.set_targets(doc, index, None)),
         "use targets": ({"index": index}, lambda: t.use_targets(doc, index)),
         "remove target": ({"index": index, "slot": slot}, lambda: t.remove_target(doc, index, slot)),
      }
      call = rng.choice(list(runs))
      values, run = runs[call]
      # changes whose values are drawn where the request is made
      run = {"transparent": lambda: t.set_transparent(doc, sheet, values["color"]),
             "flip": lambda: t.toggle_flip(doc, metatile, slot, "h" if values["flips"] == FLIP_H else "v"),
             "add": lambda: t.add_metatile(doc, values["name"], [None] * 4),
             "rename": lambda: t.rename_metatile(doc, metatile, values["new"]),
             "bank color": lambda: t.set_bank_color(doc, index, values["slot"], color),
             "blocks": lambda: t.metatiles_from_sheet(doc, sheet, self.compiled(path, sheet))}.get(call, run)
      try:
         with doc.edit("change"):
            run()
         answer: Any = json.dumps(doc.data)
      except Exception as error:   # every refusal, whatever its class
         answer = {"error": str(error), "kind": type(error).__name__}
      return {"call": "tileset", "path": str(path), "do": call, **values}, answer

   def compiled(self, path: Path, sheet: str) -> Any:
      """!A sheet of a tileset, compiled by the engine.
      @param path   the tileset
      @param sheet  the sheet
      @return the compiled sheet
      """
      return self.tilesets._mc().compile_tileset("t", path, {}, [], None, None).sheets[sheet]


def same(ours: Any, theirs: Any) -> bool:
   """!Whether two answers mean the same: Python's own errors (a missing key, a wrong index) have no wording to keep.
   @param ours    Jasper's answer
   @param theirs  the Python editor's
   @return whether they agree
   """
   if isinstance(theirs, dict):
      return isinstance(ours, dict) and (theirs["kind"] not in ("ValueError", "DocumentError") or
                                         ours["error"] == theirs["error"])
   return bool(ours == theirs)


def main() -> int:
   """!Runs the comparison.
   @return process exit status
   """
   parser = argparse.ArgumentParser(description="Compare Jasper's tileset changes with the Python editor's")
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--probe", type=Path, required=True)
   parser.add_argument("--rounds", type=int, default=1500)
   parser.add_argument("--seed", type=int, default=1)
   options = parser.parse_args()
   rng = random.Random(options.seed)
   with tempfile.TemporaryDirectory() as folder:
      editor = Editor(options.engine.resolve(), Path(folder))
      asked = [editor.change(rng) for _ in range(options.rounds)]
      lines = "".join(json.dumps(request) + "\n" for request, _answer in asked)
      done = subprocess.run([str(options.probe.resolve())], input=lines, capture_output=True, text=True,
                            encoding="utf-8", check=False)
   lines = map(json.loads, filter(None, done.stdout.split("\n")))
   answers = [json.dumps(found["ok"]) if "ok" in found else found for found in lines]
   if len(answers) != len(asked):
      print(f"the probe stopped after {len(answers)} answers\n{done.stderr[:2000]}\n{asked[len(answers)][0]}")
      return 1
   bad = [(q, a, b) for (q, a), b in zip(asked, answers) if not same(b, a)]
   refused = sum(1 for _q, a in asked if isinstance(a, dict))
   print(f"{len(asked)} asked on {len(editor.files)} tilesets, {refused} refused, {len(bad)} mismatches")
   for q, a, b in bad[:MAX_SHOWN]:
      start = max(0, next((i for i, (x, y) in enumerate(zip(str(a), str(b))) if x != y), 0) - 80)
      print(f"   {q}\n   python:    {str(a)[start:start + 300]}\n   jasper:    {str(b)[start:start + 300]}")
   return 1 if bad else 0


if __name__ == "__main__":
   sys.exit(main())
