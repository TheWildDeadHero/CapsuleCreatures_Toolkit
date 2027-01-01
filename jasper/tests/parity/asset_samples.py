"""!Asset manifests the comparisons use: the engine's own, and a game made here with a feature of every kind."""
from __future__ import annotations

import json
import re
import zlib
from pathlib import Path
from typing import Any

## A parsed JSON value.
Json = Any
## Engine manifests: the file, its code page and its scripts manifest (or None).
ENGINE_SAMPLES = (
   ("samples/starter/assets.json", None, None), ("apps/sandbox_screen/data/assets.json", None, None),
   ("apps/sandbox_map/data/assets.json", None, None), ("apps/sandbox_sequence/data/assets.json", None, None),
   ("apps/sandbox_menu/data/assets.json", None, None),
   ("tests/data/field_options/assets.json", None, "tests/data/field_options/scripts/scripts.json"),
   ("tests/data/ui/assets.json", None, None), ("tests/data/scripts/assets.json", None, None),
   ("tests/data/screen/assets.json", None, None), ("tests/data/doors_overrides/assets.json", None, None),
   ("tests/data/assets/test_assets.json", None, None))
## A Python boolean written into C++: the engine took true for a number, which its C++ compiler refuses later.
BOOLEAN_NUMBER = re.compile(r"\b(True|False)\b")


def write(path: Path, value: Json) -> None:
   """!Writes a JSON file, its folder included.
   @param path   the file
   @param value  what it holds
   @return None
   """
   path.parent.mkdir(parents=True, exist_ok=True)
   path.write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")


def write_indexed(path: Path, w: int, h: int, colors: int = 16) -> None:
   """!Writes a palette PNG of a pattern without equal tiles.
   @param path    the file
   @param w       width
   @param h       height
   @param colors  palette entries used
   @return None
   """
   from capsule_studio.core import indexed_png
   pixels = bytes((x * 7 + y * 3 + x * y // 5) % colors for y in range(h) for x in range(w))
   palette = b"".join(bytes((i * 16 % 256, 255 - i * 16 % 256, i * 40 % 256)) for i in range(colors))
   path.parent.mkdir(parents=True, exist_ok=True)
   path.write_bytes(indexed_png.encode(w, h, pixels, palette))


def write_picture(path: Path, w: int, h: int, seed: int, colors: int) -> None:
   """!Writes an RGBA PNG with soft edges and some clear pixels.
   @param path    the file
   @param w       width
   @param h       height
   @param seed    changes the picture
   @param colors  about how many colors
   @return None
   """
   import bitmap
   pixels = bytearray()
   for y in range(h):
      for x in range(w):
         v = zlib.crc32(bytes((x // 2, y // 2, seed))) % colors
         pixels += bytes((v * 37 % 256, v * 91 % 256, v * 151 % 256, 0 if (x + y) % 9 == 0 else 255 - v % 3 * 60))
   path.parent.mkdir(parents=True, exist_ok=True)
   bitmap.write_png(path, w, h, pixels)


def font(height: int = 8, name: str = "test") -> Json:
   """!A font of the capital letters, digits and some marks.
   @param height  its cell's height
   @param name    its name
   @return the manifest
   """
   glyphs = {}
   for n, c in enumerate(" ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789.,!?'-{}:"):
      rows = ["".join(str((x * (n + 1) + y * n) % 4) for x in range(8)) for y in range(height)]
      glyphs[c] = {"width": 3 + n % 6, "rows": rows}
   del glyphs["?"]["width"]
   return {"schema": "capsule.font/2", "name": name, "cell": [8, height], "line_height": height + 2,
           "letter_spacing": 1, "glyph_height": height - 1, "glyphs": glyphs}


def make_game(folder: Path) -> Path:
   """!Writes a game's assets with everything the compiler knows.
   @param folder  an empty folder
   @return the asset manifest
   """
   write_indexed(folder / "img/hero_sheet.png", 48, 64)
   write_indexed(folder / "img/walk.png", 64, 32)
   write_indexed(folder / "img/door.png", 32, 16)
   write_indexed(folder / "img/arrow.png", 8, 24)
   write_indexed(folder / "img/frame.png", 24, 24)
   write_indexed(folder / "img/wide.png", 64, 32, 20)
   for n in range(3):
      write_picture(folder / f"img/photo_{n}.png", 32, 32, n, 5 + n * 20)
   (folder / "raw").mkdir()
   (folder / "raw/tiles.bin").write_bytes(bytes(i * 7 % 256 for i in range(128)))
   (folder / "raw/map.bin").write_bytes(bytes(i * 5 % 256 for i in range(64)))
   write(folder / "fonts/small.font.json", font())
   write(folder / "fonts/tall.font.json", font(16, "tall"))
   original = {"text": "HELLO THERE WORLD AND ALL\nSECOND LINE{scroll}THIRD {player} {thing}", "wrap": "original"}
   texts = {"text:Greeting": original, "text:Auto": "ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN TWELVE",
            "text:Paged": {"text": "A{page}B{prompt} {colors:1,2,3}COLOR", "font": "tall", "wrap": "original"}}
   for language in ("en", "de"):
      own = dict(texts, **({"text:Only": "ONLY HERE"} if language == "en" else {}))
      write(folder / f"text/{language}/main.json",
            {"schema": "capsule.texts/1", "language": language, "box": {"font": "small", "width": 90, "lines": 2},
             "fonts": {"small": "../../fonts/small.font.json", "tall": "../../fonts/tall.font.json"}, "texts": own})
   write(folder / "text/names.json", {"schema": "capsule.texts/1", "texts": {"text:Name": "NAME"}, "editor": {"a": 1}})
   write(folder / "scripts.json",
         {"schema": "capsule.scripts/1", "placeholders": {"player": {"name": 7}, "thing": {"term": "thing"}},
          "terms": {"thing": {"one": "BOX", "many": "BOXES"}, "other": "IT"}})
   write(folder / "more/inner.json",
         {"schema": "capsule.assets/1", "includes": ["deep/deepest.json"],
          "palettes": {"inner": ["#112233", "#445566"]},
          "text_tables": ["../text/names.json"],
          "assets": [{"key": "sprite:INNER", "kind": "sprite", "width": 32, "height": 32, "palette": "auto",
                      "frames": [{"image": "../img/photo_0.png"}]}]})
   write(folder / "more/deep/deepest.json",
         {"schema": "capsule.assets/1", "assets": [
            {"key": "font:DEEP", "kind": "font", "font": "../../fonts/tall.font.json"},
            {"key": "tiles:DEEP", "kind": "tiles", "data": "../../raw/tiles.bin", "columns": 2}]})
   shapes = [{"shape": "vgradient", "colors": [1, 2, 3]}, {"shape": "circle", "cx": 40, "cy": 40, "r": 20, "color": 4},
             {"shape": "ring", "cx": 90, "cy": 60, "r": 25, "width": 4, "color": 2},
             {"shape": "dots", "x": 10, "y": 80, "w": 100, "h": 30, "color": 1, "count": 40, "seed": 5, "size": 2},
             {"shape": "polygon", "points": [[5, 100], [60, 70], [100, 125]], "color": 3},
             {"shape": "stripes", "x": 100, "y": 0, "w": 20, "h": 40, "colors": [1, 4], "period": 3, "dir": "v"}]
   colors = ["#ff0000", "#00ff00", "#0000ff", "#808080"]
   entry = [{"tile": 0, "palette": 2}, {"tile": 1, "flip": "h"}, {"tile": 2, "flip": "hv"}, 5]
   assets = [
      {"key": "image:SKY", "kind": "background", "palette": colors, "shapes": shapes, "priority": 3, "fill": 1},
      {"key": "image:BOTH", "kind": "background", "palette": "two", "affine": "both", "size": 128,
       "shapes": shapes[2:3]},
      {"key": "image:TURN", "kind": "background", "palette": "two", "affine": True, "size": 256, "shapes": shapes[2:3]},
      {"key": "sprite:PHOTO", "kind": "sprite", "width": 32, "height": 32, "palette": "auto", "stream": True,
       "frames": [{"image": f"img/photo_{n}.png"} for n in range(3)], "steps": [0, 1, 2, 1],
       "animations": [{"frames": [0, 1, 2], "durations": [3, 4, 5], "flips": [0, 1, 3]},
                      {"frames": [1], "period": 9, "loop": False}]},
      {"key": "sprite:MIXED", "kind": "sprite", "width": 32, "height": 32, "palette": colors,
       "frames": [{"image": "img/photo_1.png"}, {"shapes": [{"shape": "rect", "color": 2, "w": 9}]},
                  {"image": "img/walk.png", "frame": 1, "indexed": True}]},
      {"key": "sprite:HERO", "kind": "sprite", "layout": "direction_grid", "width": 16, "height": 32, "palette": "two",
       "grid": {"image": "img/hero_sheet.png", "indexed": True}, "rows": ["stand", "step"],
       "animations": [{"rows": ["stand"], "period": 1}, {"rows": ["step", "stand"], "durations": [4, 6]},
                      {"rows": ["step"], "direction": "right", "loop": False}]},
      {"key": "sprite:SQUARE", "kind": "sprite", "layout": "direction_grid", "width": 8, "height": 8, "palette": "two",
       "columns": 4, "rows": ["a"], "grid": [[{"shapes": []}, {"shapes": [{"shape": "rect", "color": 1}]}, {}, {}]]},
      {"key": "door:HOUSE", "kind": "door", "cells": [1, 1], "sheet": {"image": "img/door.png", "indexed": True},
       "frame_tiles": 4, "entries": [[entry]], "open": [["closed", 4], [0, 4], [1, 5]],
       "sounds": {"open": "sound:DOOR", "close": None}, "exit": "left"},
      {"key": "door:GATE", "kind": "door", "cells": [2, 1], "show": "override", "layers": 2, "load_at": 3,
       "frames": [[[[1, 2, 3, 4], [5, 6, 7, 8]], [[1, 2, 3, 4], [5, 6, 7, 8]]]], "open": [[0, 9]],
       "close": [["closed", 1]]},
      {"key": "text:PLAIN", "kind": "text", "text": "Hi\nthere"},
      {"key": "list:ALL", "kind": "list", "items": ["sprite:HERO", "$item", "text:PLAIN"]},
      {"key": "font:SMALL", "kind": "font", "font": "fonts/small.font.json"},
      {"key": "text_box:MESSAGE", "kind": "text_box", "font": "font:SMALL",
       "fonts": {"0": "font:DEEP", "3": "font:SMALL"},
       "window": {"bg": 1, "x": 1, "y": 14, "width": 28, "height": 4, "lines": 2, "typing": "counter", "arrow": 40,
                  "speedup": "none", "arrow_image": {"image": "img/arrow.png", "height": 8, "steps": [0, 8, 16],
                                                     "delay": 6}},
       "frame": {"first_tile": 20, "pad_left": 1, "image": "img/frame.png", "palette": colors}, "palette": colors,
       "menu": {"option_x": 8, "wrap": "always", "cancel_keys": ["B", "START"], "arrow_sprite": "sprite:HERO",
                "sound_move": 300, "order": "every_key"}},
      {"key": "text_box:PLAIN", "kind": "text_box", "font": "font:DEEP", "ext": {"a.b": {}}},
      {"key": "tiles:DRAWN", "kind": "tiles", "bpp": 8, "width": 32, "height": 16, "fill": 9, "block": [2, 1],
       "shapes": [{"shape": "checker", "colors": [1, 200], "cell": 5}]},
      {"key": "tilemap:RAW", "kind": "tilemap", "data": "raw/map.bin"},
      {"key": "tilemap:TURN", "kind": "tilemap", "data": "raw/map.bin", "affine": True, "columns": 8},
      {"key": "tilemap:CELLS", "kind": "tilemap", "cells": [0, 1, 65535]},
      {"key": "palette:SCREEN", "kind": "palette", "colors": ["#ffffff", 0, 32767, "#102030"]}]
   del assets[8]["load_at"]
   write(folder / "assets.json",
         {"schema": "capsule.assets/1", "id": "made", "includes": ["more/inner.json"],
          "text_tables": ["text/en/main.json", "text/de/main.json"], "language": "de", "fallback_language": "en",
          "palettes": {"two": ["#ff0000", "#00ff00"]}, "editor": {"x": 1}, "assets": assets})
   return folder / "assets.json"
