#!/usr/bin/env python3
"""!Compares the native asset compiler with the engine's: whole manifests, single assets, and damaged ones.

   python3 compare_asset_compiler.py --engine ENGINE --native PROGRAM [--rounds N] [--seed N]
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import sys
from pathlib import Path
from typing import Any

import parity_tools

## Values that suit assets.
WORDS = ["tiles", "override", "closed", "reverse", "down", "h", "hv", "always", "A", "START", "direction_grid", "stand",
         "above", "per_frame", "counter", "text", "list", {"shape": "rect", "color": 1}, {"shape": "dots", "color": 2},
         {"shape": "ring", "cx": 4, "cy": 4, "r": 3, "width": 1, "color": 1}, {"tile": 0, "palette": 1, "flip": "h"}]
## Assets of kinds the engine's data has few of.
EXTRA = [
   {"key": "background:A", "kind": "background", "palette": ["#ff0000", "#00ff00"], "affine": "both", "size": 256,
    "fill": 1, "priority": 2, "shapes": [{"shape": "checker", "colors": [1, 2], "cell": 6}]},
   {"key": "background:B", "kind": "background", "palette": "one", "affine": True, "size": 128,
    "shapes": [{"shape": "stripes", "colors": [1, 2], "dir": "v", "period": 3}]},
   {"key": "sprite:G", "kind": "sprite", "palette": ["#ff0000"], "width": 8, "height": 16, "layout": "direction_grid",
    "rows": ["stand", "walk"], "columns": 3, "stream": True, "steps": [0, 1, 2, 3],
    "grid": [[{"shapes": [{"shape": "rect", "color": 1}]}, {"shapes": []}, {"shapes": [{"shape": "dots", "color": 1}]}],
             [{"shapes": []}, {"shapes": []}, {"shapes": [{"shape": "rect", "w": 3, "color": 1}]}]],
    "animations": [{"rows": ["stand", "walk"], "period": 4}, {"rows": ["walk"], "direction": "right", "durations": [3],
                                                               "loop": False}]},
   {"key": "door:A", "kind": "door", "cells": [1, 2], "show": "tiles", "layers": 1, "frame_tiles": 2,
    "sheet": {"size": [16, 16], "shapes": [{"shape": "rect", "color": 2}]}, "load_at": 7,
    "entries": [[[{"tile": 0, "palette": 1, "flip": "h"}, 5, 6, 7]], [[{"tile": 1}, 2, 3, 4]]],
    "open": [[0, 4], [1, 5]], "close": [["closed", 2]], "sounds": {"open": "sound:A", "close": None}, "exit": "left"},
   {"key": "door:B", "kind": "door", "show": "override", "frames": [[[[1, 2, 3, 4]]], [[[5, 6, 7, 8]]]],
    "open": [[0, 4], [1, 5]]},
   {"key": "text_box:A", "kind": "text_box", "font": "font:normal", "fonts": {"0": "font:normal", "3": "font:normal"},
    "window": {"width": 20, "typing": "counter", "speedup": "none", "arrow": 5}, "frame": {"pad_top": 1,
                                                                                         "palette": ["#010203"]},
    "palette": ["#ffffff", "#000000"],
    "menu": {"wrap": "above", "cancel_keys": ["B", "START"], "arrow_sprite": "sprite:G", "top": 3}},
   {"key": "tiles:A", "kind": "tiles", "bpp": 8, "width": 32, "height": 16, "fill": 3, "block": [2, 1], "columns": 4,
    "shapes": [{"shape": "circle", "cx": 8, "cy": 8, "r": 6, "color": 200}]},
   {"key": "tilemap:A", "kind": "tilemap", "affine": True, "cells": [1, 2, 3], "columns": 3},
   {"key": "palette:A", "kind": "palette", "colors": ["#ff8000", 32767, 5]},
   {"key": "text:A", "kind": "text", "text": "Hello\n{x}"},
   {"key": "list:A", "kind": "list", "items": ["sprite:G", "$item", "a:B  c"]},
]
## Texts of a table: long ones, authored ones, ones with placeholders.
TEXTS = {
   "text:a": "A long text that needs more than a few lines of its box to be shown whole, page after page.",
   "text:b": {
      "text": "One line\nand another that is far too wide for a box{scroll}x {name} {hp}",
      "wrap": "original"
   },
   "text:c": {
      "text": "short",
      "wrap": "auto",
      "font": None
   },
   "text:d": {
      "text": "wide{page}wide wide"
   }
}
## The scripts manifest of those texts.
SCRIPTS = {"placeholders": {"name": {"name": 7}, "hp": {"term": "hp"}}, "terms": {"hp": "HP"}}


class Engine:
   """!The engine's asset compiler."""

   def __init__(self, engine: Path) -> None:
      """!Loads it.
      @param engine  the checkout
      """
      sys.path.insert(0, str(engine / "tools"))
      import asset_compiler
      import script_compiler
      ## The compiler.
      self.assets = asset_compiler
      ## The script compiler.
      self.scripts = script_compiler

   def run(self, call: dict[str, Any]) -> dict[str, Any]:
      """!Runs a call.
      @param call  the call
      @return the result
      """
      ac = self.assets
      field = self.scripts.FieldPlaceholders(call["scripts"]) if "scripts" in call else None
      try:
         done = ac.compile_manifest(call["manifest"], call.get("folder"), field=field, language=call.get("language"))
         return {"ok": json.loads(json.dumps(self._dump(*done)))}
      except (ac.ManifestError, self.scripts.ScriptError) as e:
         return {"error": str(e)}
      except (KeyError, TypeError, ValueError, AttributeError, ZeroDivisionError, IndexError, OverflowError):
         return {"crash": True}

   def _dump(self, entries: Any, bgs: Any, sprites: Any, texts: Any, lists: Any) -> dict[str, Any]:
      """!A result with the native dump's names.
      @param entries  the table
      @param bgs      backgrounds
      @param sprites  sprites
      @param texts    texts
      @param lists    lists
      @return the dump
      """
      ac = self.assets

      def hexed(words: list[int]) -> str:
         return b"".join(w.to_bytes(4, "little") for w in words).hex()

      last = ac.compile_manifest
      menus = {}
      for b in last.text_boxes:
         menu = b["menu"]
         if menu is not None:
            menus[b["key"]] = {k: self._menu_number(k, v) for k, v in menu.items()}
      return {
         "entries": [[k, ac.KIND_NAMES[kind], i, n] for k, kind, i, n in entries],
         "backgrounds": [{
            "tiles": hexed(b["tiles"]),
            "map": b["map"],
            "affine_map": b["affine_map"],
            "palette": b["palette"],
            "width": b["width"],
            "priority": int(b["priority"]),
            "other": b.get("other")
         } for b in bgs],
         "sprites": [{
            "tiles":
            hexed(s["tiles"]),
            "palette":
            s["palette"],
            "shape":
            s["shape"],
            "size":
            s["size"],
            "frames":
            s["frames"],
            "tiles_total":
            s["tiles_total"],
            "animations": [[[int(f) for f in fr], int(p), loop, d, f2] for fr, p, loop, d, f2 in s["animations"]],
            "stream":
            s["stream"],
            "steps":
            s["steps"],
            "grid_saved":
            s.get("grid_saved"),
            "rows":
            s.get("rows"),
            "columns":
            s.get("columns")
         } for s in sprites],
         "texts":
         texts,
         "lists": [[k, i] for k, i in lists],
         "fonts": [{
            **{
               k: int(v) if isinstance(v, bool) else v
               for k, v in f.items()
            }, "codes": sorted(f["codes"])
         } for f in last.fonts],
         "doors": [{
            **d, "tiles": hexed(d["tiles"])
         } for d in last.doors],
         "text_boxes": [{
            **b, "menu": menus.get(b["key"]),
            "frame_tiles": hexed(b["frame_tiles"]) if b["frame_tiles"] is not None else None,
            "arrow": {
               **b["arrow"], "rows": [r >> 4 * x & 15 for r in b["arrow"]["rows"] for x in range(8)]
            } if b["arrow"] is not None else None
         } for b in last.text_boxes],
         "tiles": [{
            "key": t["key"],
            "tiles": hexed(t["words"]),
            "count": t["count"],
            "bpp": t["bpp"],
            "columns": t["columns"]
         } for t in last.screen["tiles"]],
         "tilemaps": [{
            k: m[k]
            for k in ("key", "cells", "affine", "columns")
         } for m in last.screen["tilemap"]],
         "palettes": [{
            k: p[k]
            for k in ("key", "colors")
         } for p in last.screen["palette"]],
         "fit":
         last.fit
      }

   def _menu_number(self, key: str, value: str) -> int:
      """!A menu setting's number behind its C++ value.
      @param key    the setting
      @param value  the C++ text
      @return the number
      """
      ac = self.assets
      if key in ac.TEXT_BOX_MENU_WORDS:
         return ac.TEXT_BOX_MENU_WORDS[key].index(value.removeprefix("ui::"))
      return int(value.removeprefix("AssetKey{").rstrip("u}"), 0)


## Points of polygons, right and wrong.
POLYGONS = [[[0, 0], [15, 3], [6, 14]], [[2, 1], [14, 1], [14, 9], [8, 3], [2, 9]], [[-4, -4], [20, 2], [3, 20]],
            [[0, 0, 9], [15, 3, "x"], [6, 14]], [[0, 0], [15, 3]], [], "abc", {
               "a": 1
            }, None, 5, [[0, 0], [True, 3], [6, 14]], [[0, 0], [15, False], [6, 14]], [[0, 0], [1], [6, 14]],
            [[0, 0], 7, [6, 14]], [[0, 0], [1.5, 2], [6, 14]], [[0, 0], ["1", 2], [6, 14]], [[0, 0], None, [6, 14]],
            [[0, 0], [None, 2], [6, 14]], [[5, 5], [5, 5], [5, 5]]]


def make_calls(engine: Path, rng: random.Random, rounds: int) -> list[dict[str, Any]]:
   """!The calls to compare.
   @param engine  the checkout
   @param rng     random numbers
   @param rounds  damaged copies per asset
   @return the calls
   """
   calls = []
   files = [f for f in sorted(engine.rglob("*.json")) if '"capsule.assets/1"' in f.read_text(encoding="utf-8")[:400]]
   font = next(engine.rglob("*.font.json"))
   for file in files:
      manifest = json.loads(file.read_text(encoding="utf-8"))
      folder = str(file.parent)
      calls.append({"call": "assets", "manifest": manifest, "folder": folder, "file": str(file)})
      small = {k: v for k, v in manifest.items() if k not in ("assets", "includes", "text_tables")}
      for asset in manifest["assets"]:
         for _ in range(rounds):
            changed = parity_tools.damaged(asset, rng, WORDS)
            calls.append({"call": "assets", "manifest": {**small, "assets": [changed]}, "folder": folder,
                          "asset": changed})
      for _ in range(rounds):
         empty = {**manifest, "assets": manifest["assets"][:2]}
         calls.append({"call": "assets", "manifest": parity_tools.damaged(empty, rng, WORDS), "folder": folder})
   base = {"schema": "capsule.assets/1", "palettes": {"one": ["#ff0000", "#00ff00"]}}
   fonts = {"key": "font:normal", "kind": "font", "font": font.name}
   for asset in EXTRA:
      calls.append({"call": "assets", "manifest": {**base, "assets": [asset, fonts]}, "folder": str(font.parent)})
      for _ in range(rounds * 12):
         changed = parity_tools.damaged(asset, rng, WORDS)
         calls.append({"call": "assets", "manifest": {**base, "assets": [changed, fonts]}, "folder": str(font.parent),
                       "asset": changed})
   for points in POLYGONS:
      for color in (1, 9):
         drawn = {"key": "tiles:A", "kind": "tiles", "bpp": 4, "width": 16, "height": 16, "palette": "one",
                  "shapes": [{"shape": "polygon", "points": points, "color": color}]}
         calls.append({"call": "assets", "manifest": {**base, "assets": [drawn, fonts]}, "folder": str(font.parent),
                       "asset": drawn})
   return calls


def table_calls(engine: Path, folder: Path, rng: random.Random, rounds: int) -> list[dict[str, Any]]:
   """!Calls with text tables, languages and includes.
   @param engine  the checkout
   @param folder  a folder for the files
   @param rng     random numbers
   @param rounds  how many
   @return the calls
   """
   calls = []
   for number, font in enumerate(sorted(engine.rglob("*.font.json"))[:3]):
      (folder / f"f{number}.font.json").write_bytes(font.read_bytes())
   table = {"schema": "capsule.texts/1", "language": "en", "box": {"font": "f", "width": 90, "lines": 2},
            "fonts": {"f": "f0.font.json", "g": "f1.font.json"}, "texts": TEXTS}
   inner = {
      "schema":
      "capsule.assets/1",
      "palettes": {
         "p": ["#123456"]
      },
      "assets": [{
         "key": "sprite:I",
         "kind": "sprite",
         "width": 8,
         "height": 8,
         "palette": "p",
         "frames": [{
            "image": "../i.png"
         }]
      }, {
         "key": "tiles:I",
         "kind": "tiles",
         "data": "raw.bin"
      }, {
         "key": "font:I",
         "kind": "font",
         "font": "../f0.font.json"
      }]
   }
   for i in range(rounds):
      place = folder / f"c{i}"
      (place / "inner").mkdir(parents=True, exist_ok=True)
      one = parity_tools.damaged(table, rng, ["original", "de", "g"]) if i % 3 else copy.deepcopy(table)
      if isinstance(one, dict) and isinstance(one.get("box"), dict) and isinstance(one["box"].get("width"), int):
         one["box"]["width"] = rng.choice([one["box"]["width"], 40, 90, 200, "90", 0])
      two = {**table, "language": rng.choice(["de", "en", None]), "texts": {"text:a": "Hallo", "text:z": "Welt"},
             "fonts": {"f": "../f0.font.json"}}
      if isinstance(one, dict) and one.get("fonts") == table["fonts"]:
         one["fonts"] = {k: f"../{v}" for k, v in table["fonts"].items()}
      (place / "one.json").write_text(json.dumps(one), encoding="utf-8")
      (place / "two.json").write_text(json.dumps(two), encoding="utf-8")
      changed = parity_tools.damaged(inner, rng, ["p"]) if i % 4 == 3 else inner
      (place / "inner" / "assets.json").write_text(json.dumps(changed), encoding="utf-8")
      (place / "inner" / "raw.bin").write_bytes(bytes(range(64)))
      manifest = {"schema": "capsule.assets/1", "assets": [], "text_tables": rng.choice(
         [["one.json"], ["one.json", "two.json"], ["two.json"], ["none.json"], None]),
                  "includes": rng.choice([[], ["inner/assets.json"], ["inner/assets.json", "inner/assets.json"],
                                          ["none.json"], None])}
      if rng.random() < 0.4:
         manifest["language"] = rng.choice(["en", "de", "fr"])
      if rng.random() < 0.3:
         manifest["fallback_language"] = rng.choice(["en", "de", "fr"])
      if rng.random() < 0.2:
         manifest["palettes"] = {"p": ["#000000"]}
      call = {"call": "assets", "manifest": manifest, "folder": str(place), "shown": manifest, "one": str(one)[:300]}
      if rng.random() < 0.7:
         call["scripts"] = SCRIPTS
      if rng.random() < 0.3:
         call["language"] = rng.choice(["en", "de", ""])
      calls.append(call)
   return calls


def main() -> int:
   """!Runs the comparison.
   @return exit status: 1 when something differs
   """
   import tempfile
   parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=6)
   parser.add_argument("--seed", type=int, default=1)
   options = parser.parse_args()
   root = options.engine.resolve()
   engine, rng = Engine(root), random.Random(options.seed)
   with tempfile.TemporaryDirectory() as holder:
      folder = Path(holder).resolve()
      sys.path.insert(0, str(root / "tools"))
      import bitmap
      bitmap.write_png(folder / "i.png", 8, 8, bytes([200, 10, 10, 255] * 64))
      for i in range(options.rounds * 40):
         (folder / f"c{i}").mkdir()
         bitmap.write_png(folder / f"c{i}" / "i.png", 8, 8, bytes([200, 10, 10, 255] * 64))
         (folder / f"c{i}" / "f0.font.json").write_bytes(next(root.rglob("*.font.json")).read_bytes())
      calls = make_calls(root, rng, options.rounds) + table_calls(root, folder, rng, options.rounds * 40)
      return int(parity_tools.compare(calls, parity_tools.native_results(options.native, root, calls), engine.run) != 0)


if __name__ == "__main__":
   sys.exit(main())
