"""!Compares the asset compiler: each asset of the samples, whole and damaged, and whole manifests."""
from __future__ import annotations

import json
import random
import re
from collections.abc import Iterator
from typing import Any

from .common import SCHEMA, Case, Json, JsonDict, Samples, damaged, digest

## Assets of no sample.
EXTRA: tuple[JsonDict, ...] = (
   {"key": "a:list", "kind": "list", "items": ["sprite:x", "$item", "song:door"]},
   {"key": "a:list", "kind": "list", "items": ["nothing"]},
   {"key": "a:text", "kind": "text", "text": "{user} é"},
   {"key": "a:text", "kind": "text", "text": "HELLO {user}\nB", "ext": {"x": 1}, "_note": 1},
   {"key": "a:affine", "kind": "background", "affine": "both", "palette": ["#ff0000", "#00ff00"], "size": 128,
    "fill": 1, "shapes": [{"shape": "circle", "cx": 40, "cy": 40, "r": 20, "color": 2}]},
   {"key": "a:affine", "kind": "background", "affine": 1, "palette": ["#ff0000"], "shapes": []},
   {"key": "a:tiles", "kind": "tiles", "bpp": 8, "width": 32, "height": 32, "block": [2, 2], "fill": 200, "columns": 4,
    "shapes": []},
   {"key": "a:tiles", "kind": "tiles", "width": 24, "height": 16, "block": [2, 2], "shapes": []},
   {"key": "a:map", "kind": "tilemap", "cells": [1, 2, 65535]},
   {"key": "a:map", "kind": "tilemap", "affine": True, "cells": [1, 256]},
   {"key": "a:palette", "kind": "palette", "colors": ["#ff8800", 32767, "#abc"]},
   {"key": "a:palette", "kind": "palette", "colors": ["#ff8800", 32767]},
   {"key": "a:nothing", "kind": "nothing"},
   {"key": 5, "kind": "text", "text": ""},
   {"kind": "text", "text": ""},
)
## A direction grid of drawn frames.
GRID: JsonDict = {
   "key": "sprite:grid", "kind": "sprite", "layout": "direction_grid", "width": 16, "height": 16,
   "palette": ["#ff0000", "#00ff00"], "rows": ["stand", "walk"],
   "grid": [[{"shapes": [{"shape": "rect", "x": n, "y": 0, "w": 4, "h": 4, "color": 1}]} for n in (0, 1, 2)],
            [{"shapes": [{"shape": "rect", "x": n, "y": 0, "w": 4, "h": 4, "color": 1}]} for n in (0, 5, 6)]],
   "animations": [{"rows": ["stand"], "period": 1}, {"rows": ["stand", "walk"], "durations": [3, 4]},
                  {"rows": ["walk"], "direction": "right", "loop": False}]}
## Damaged copies of each asset per round.
DAMAGED = 2
## The message about a file that can't be read; the system's own words follow.
NOT_READ = "cannot read the font ("
## Something else where a list belongs: Python reads a text's letters or an object's keys there.
NO_LIST = re.compile(r'"(shapes|animations)": [^\[]')


def shown(kind: str, compiled: Any) -> Json:
   """!What the probe shows of a compiled asset.
   @param kind      the asset's kind
   @param compiled  the engine's results: (the manifest's results, compile_manifest itself)
   @return it as JSON
   """
   results, function = compiled
   _entries, backgrounds, sprites, texts, lists = results
   if kind == "sprite":
      s = sprites[0]
      return [s["shape"], s["size"], s["palette"], s["frames"], s["tiles_total"], digest(s["tiles"]),
              [[f, p, bool(loop), d, m] for f, p, loop, d, m in s["animations"]], s["stream"], s["steps"],
              s.get("rows"), s.get("columns", 0), s.get("grid_saved", 0)]
   if kind == "door":
      d = function.doors[0]
      return [d["width"], d["height"], d["layers"], bool(d["show"]), d["frames"], d["frame_tiles"], d["load_at"],
              digest(d["tiles"]), d["entries"], d["open"], d["close"], d["sounds"], d["exit"]]
   if kind == "background":
      return [[b["count"], digest(b["tiles"]), digest(b["affine_map"] if b["affine"] else b["map"]), b["palette"],
               b["width"], bool(b["affine"]), b["priority"]] for b in backgrounds]
   if kind == "font":
      f = function.fonts[0]
      codes = sorted(f["codes"])
      return [*f["cell"], f["line_height"], f["letter_spacing"], f["glyph_height"], codes,
              [f["widths"][c - f["first"]] for c in codes]]
   if kind == "tiles":
      t = function.screen["tiles"][0]
      data = b"".join(w.to_bytes(4, "little") for w in t["words"])
      return [digest(data), t["count"], t["bpp"], t["columns"]]
   if kind == "tilemap":
      return [function.screen["tilemap"][0][k] for k in ("cells", "affine", "columns")]
   if kind == "palette":
      return function.screen["palette"][0]["colors"]
   return texts[0] if kind == "text" else lists[0][0]


def box_shown(box: JsonDict) -> Json:
   """!What the probe shows of a compiled text box style.
   @param box  the engine's record
   @return it as JSON
   """
   arrow = box["arrow"]
   pixels = [row >> (4 * x) & 15 for row in arrow["rows"] for x in range(8)] if arrow else []
   return [box["font"], sorted(box["fonts"].items()), box["window"], box["frame"],
           [digest(pixels), arrow["height"], arrow["steps"], arrow["delay"]] if arrow else None,
           # the engine writes its menu as C++; the words and keys among its values are compared by name only
           None if box["menu"] is None else {k: int(v) if v.isdigit() else None for k, v in box["menu"].items()},
           box["palette"], box["frame_palette"], None if box["frame_tiles"] is None else digest(box["frame_tiles"])]


class Compiler:
   """!The Python editor's answers about assets."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor.
      @param samples  the samples
      """
      from capsule_studio.core import engine, text_boxes
      from capsule_studio.core.document import Document
      self.samples, self.engine, self.boxes, self.document = samples, engine.asset_compiler(), text_boxes, Document

   def compiled(self, doc: Any, asset: JsonDict) -> Json:
      """!An asset as the probe shows it.
      @param doc    its Document
      @param asset  the asset
      @return [the refusal or None, what it became]; None when Python fails by itself
      """
      ac = self.engine
      if asset.get("kind") == self.boxes.KIND:
         report = doc.compile_asset(asset)
         return None if report.error == "'key'" else [report.error, box_shown(report.compiled) if report.compiled else None]
      try:
         page = {"codepage": doc.codepage} if doc.codepage is not None else {}
         results = ac.compile_manifest({"schema": SCHEMA, "palettes": doc.data.get("palettes", {}), "assets": [asset]},
                                       doc.base_dir, None, {}, **page)
      except ac.ManifestError:
         return [doc.compile_asset(asset).error, None]
      except Exception:   # a value Python can't use
         return None
      return [doc.compile_asset(asset).error, shown(asset["kind"], (results, ac.compile_manifest))]

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!Every asset of the samples, whole and damaged.
      @param rng     the random source
      @param rounds  how many times each is damaged DAMAGED times
      @return the cases
      """
      for path in self.samples.paths:
         doc = self.document.open(path)
         problems, _reports = doc.validate()
         yield ({"call": "asset check", "path": self.samples.asked(path)},
                [problems, [self.compiled(doc, a) for a in doc.data["assets"]], self.boxes.font_keys(doc)])
         given = [damaged(rng, a) for a in doc.data["assets"] for _ in range(rounds * DAMAGED)]
         yield from self.each(doc, given + [damaged(rng, a) for a in given if rng.random() < 0.3])
      whole = [*EXTRA, GRID, {**GRID, "stream": True}]
      yield from self.each(doc, whole + [damaged(rng, a) for a in whole for _ in range(rounds * DAMAGED * 5)])

   def each(self, doc: Any, assets: list[JsonDict]) -> Iterator[Case]:
      """!Assets that are not in their manifest.
      @param doc     the Document
      @param assets  the assets
      @return the cases
      """
      for asset in assets:
         answer = self.compiled(doc, json.loads(json.dumps(asset)))
         said = answer[0] if answer else None
         if NO_LIST.search(json.dumps(asset)) or said and NOT_READ in said:
            continue
         yield {"call": "asset compile", "path": self.samples.asked(doc.path), "asset": asset}, answer if answer else ANY_REFUSAL


## The settings of a compiled menu that the engine writes as C++ words.
MENU_WORDS = ("wrap", "move_keys", "move_sound", "order", "cancel_keys", "arrow_sprite")

## The answer to something Python fails at by itself: any refusal will do.
ANY_REFUSAL = {"any": "refusal"}


def agrees(ours: Json, theirs: Json) -> bool:
   """!Whether the probe's answer fits one of this part.
   @param ours    the probe's
   @param theirs  Python's
   @return whether they agree
   """
   if theirs == ANY_REFUSAL:
      return isinstance(ours, dict) or bool(ours and ours[0])
   # where an object belongs Python looks at a text's letters, or finds another fault first
   if isinstance(ours, list) and isinstance(ours[0], str) and ours[0].endswith("expected an object") and theirs[0]:
      return True
   return bool(without_words(ours) == without_words(theirs))


def without_words(value: Json) -> Json:
   """!An answer whose menus have no values that the engine writes as C++ words.
   @param value  the answer
   @return a copy
   """
   if isinstance(value, list):
      return [without_words(v) for v in value]
   if isinstance(value, dict):
      return {k: None if k in MENU_WORDS else without_words(v) for k, v in value.items()}
   return value
