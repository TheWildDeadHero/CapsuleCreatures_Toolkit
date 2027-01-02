"""!Compares what full-screen scenes load: tiles, tile maps and palettes, their import from PNG files and their export."""
from __future__ import annotations

import random
from collections.abc import Iterator
from pathlib import Path

from .common import Case, Json, Samples, Session, damaged, digest

## Changes made to one manifest, one after another.
STEPS = 30
NAMES = ("NEW", "tiles:NEW", "tilemap:NEW", "palette:NEW", "A.B", "", "bad key", "Two Words", "x:y")
COLORS: tuple[Json, ...] = ("#ff8800", "#123456", "#fff", "red", 0, 31, 0x7FFF, 0x8000, -1, None, True, 1.5)
ENTRIES = ("t12 p3 h", "t5", "p3", "h v", "hv", "VH t1", "12", "0x1F", "t1024", "p16", "x", "", "t300", "0b11", "012", "t", "th")
SHAPES: tuple[Json, ...] = ([], [{"shape": "rect", "x": 1, "y": 1, "w": 6, "h": 5, "color": 3}],
                            [{"shape": "circle", "x": 8, "y": 4, "r": 3, "color": 9}], {}, None, [{"shape": "none"}], [1])


class Screens:
   """!The Python editor's screen graphics."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and writes a game with screen graphics and pictures to import.
      @param samples  the samples
      """
      from capsule_studio.core import indexed_png, screen_graphics
      from capsule_studio.core.document import Document
      self.samples, self.screens, self.document = samples, screen_graphics, Document
      rng = random.Random(3)
      self.pictures = []
      for name, w, h, banks, colors in (("one", 32, 24, 1, 16), ("banks", 64, 40, 3, 48), ("wide", 512, 80, 2, 256),
                                        ("odd", 20, 8, 1, 16), ("huge", 520, 8, 1, 16), ("short", 16, 16, 1, 3)):
         tiles = [[rng.randrange(min(colors, 16)) for _ in range(64)] for _ in range(3)]
         bank = [rng.randrange(banks) * 16 for _ in range(w * h // 64 + 80)]
         pixels = bytearray(w * h)
         for y in range(h):
            for x in range(w):
               n = y // 8 * (w // 8) + x // 8
               at = (y % 8) * 8 + (7 - x % 8 if n % 5 == 1 else x % 8)
               pixels[y * w + x] = bank[n] + tiles[n % 3][at]
         plte = bytes(rng.randrange(256) for _ in range(colors * 3))
         samples.write(f"screens/{name}.png", indexed_png.encode(w, h, pixels, plte))
         self.pictures.append(f"{name}.png")
      mixed = bytearray(range(64)) * 4
      samples.write("screens/mixed.png", indexed_png.encode(16, 16, mixed, bytes(range(192))))
      samples.write("screens/raw.4bpp", bytes(rng.randrange(256) for _ in range(32 * 70)))
      samples.write("screens/raw.bin", bytes(rng.randrange(256) for _ in range(2 * 32 * 6)))
      self.pictures += ["mixed.png", "none.png", "raw.bin"]
      self.path = samples.write("screens/assets.json", {
         "schema": "capsule.assets/1", "id": "screens", "assets": [
            {"key": "tiles:RAW", "kind": "tiles", "data": "raw.4bpp", "columns": 7},
            {"key": "tiles:DRAWN", "kind": "tiles", "width": 64, "height": 32, "block": [4, 2], "bpp": 8,
             "shapes": [{"shape": "rect", "x": 3, "y": 2, "w": 40, "h": 20, "color": 5}]},
            {"key": "tilemap:RAW", "kind": "tilemap", "data": "raw.bin"},
            {"key": "tilemap:CELLS", "kind": "tilemap", "cells": [i | (i % 4) << 10 | (i % 3) << 12 for i in range(60)],
             "columns": 10},
            {"key": "tilemap:TURN", "kind": "tilemap", "cells": list(range(64)), "affine": True, "columns": 8},
            {"key": "palette:MAIN", "kind": "palette", "colors": screen_graphics.gray_ramp(2) + ["#ff0000", 31]}]})
      self.manifests = [p for p in samples.paths if '"tilemap"' in p.read_text(encoding="utf-8")] + [self.path]

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  sessions for each manifest
      @return them
      """
      for path in self.manifests:
         for _ in range(rounds * (4 if path == self.path else 1)):
            yield self.session(rng, path)

   def key(self, rng: random.Random, doc: Json, kind: str | None = None) -> str:
      """!An asset's key, mostly of a kind.
      @param rng   the random source
      @param doc   the manifest
      @param kind  the kind
      @return it
      """
      keys = [str(a.get("key")) for a in self.screens.graphics(doc, kind if rng.random() < 0.95 else None)]
      return rng.choice(keys) if keys and rng.random() < 0.97 else rng.choice(NAMES)

   def session(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a manifest's screen graphics.
      @param rng   the random source
      @param path  the manifest
      @return the case
      """
      doc = self.document.open(path)
      session = Session(self.samples, path, doc)
      for _ in range(STEPS):
         rng.choice((self.add_step, self.tiles_step, self.palette_step, self.map_step, self.map_step, self.import_step))(
            rng, session, doc)
         self.look(rng, session, doc)
      session.ask("save", doc.save)
      return session.case

   def look(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Asks for the list, a picture, an export or an entry in words.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      s, key = self.screens, self.key(rng, doc)
      palette, tiles = rng.choice((None, self.key(rng, doc, "palette"))), rng.choice((None, self.key(rng, doc, "tiles")))
      bank, first = rng.choice((0, 0, 1, 2, 15)), rng.choice((0, 0, 1, 40))
      look = {"palette": palette, "bank": bank, "tiles": tiles, "first": first}
      text, affine, file = rng.choice(ENTRIES), rng.random() < 0.3, f"out{rng.randrange(6)}.png"
      session.ask("screen list", lambda: s.lines(doc))
      session.ask("screen picture", lambda: canvas(s.preview(doc, key, palette, bank, tiles, first)), key=key, **look)
      session.ask("map entry", lambda: [s.parse_entry(text, affine), s.entry_text(s.parse_entry(text, affine), affine)],
                  text=text, affine=affine)
      if rng.random() < 0.4:
         key = self.key(rng, doc, "tiles")
         session.ask("screen export", lambda: s.export_png(doc, key, doc.base_dir / file, palette, bank), key=key,
                     file=file, **look)

   def add_step(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Adds an asset, or takes one out.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      s, name = self.screens, rng.choice(NAMES) + rng.choice(("", str(rng.randrange(9))))
      w, h, bits, affine = rng.choice((8, 32, 40, 12, 0)), rng.choice((8, 16, 3)), rng.choice((4, 8, 5)), rng.random() < 0.3
      banks = rng.choice((1, 2, 32, 33, 0))
      rng.choice((
         lambda: session.edit("add tiles", lambda: none(s.new_tiles(doc, name, w, h, bits)), key=name, w=w, h=h, value=bits),
         lambda: session.edit("add tilemap", lambda: none(s.new_tilemap(doc, name, h, w, affine)), key=name, w=w, h=h,
                              affine=affine),
         lambda: session.edit("add palette", lambda: none(s.new_palette(doc, name, banks)), key=name, value=banks)))()

   def tiles_step(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Changes a block of tiles.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      s, key = self.screens, self.key(rng, doc, "tiles")
      fields = rng.choice(({"bpp": rng.choice((4, 8, 3))}, {"columns": rng.choice((None, 4, 256))}, {"fill": rng.choice((0, 3, 200))},
                           {"width": rng.choice((8, 64, 12)), "height": 16}, {"block": rng.choice((None, [2, 2], [3, 1], [1]))},
                           {"data": rng.choice(("raw.4bpp", "../x", "none", None))}))
      shapes = rng.choice(SHAPES)
      if rng.random() < 0.6:
         session.edit("screen fields", lambda: s.set_fields(doc, key, **fields), key=key, fields=fields)
      else:
         session.edit("tile shapes", lambda: s.set_shapes(doc, key, shapes), key=key, shapes=shapes)

   def palette_step(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Changes a palette.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      s, key, value = self.screens, self.key(rng, doc, "palette"), rng.choice(COLORS)
      index, banks = rng.choice((0, 1, 15, 16, 33, 34, 35, 600, -1)), rng.choice((1, 2, 3, 32, 33, 0, -1))
      if rng.random() < 0.7:
         session.edit("palette color", lambda: s.set_color(doc, key, index, value), key=key, index=index, value=value)
      else:
         session.edit("palette banks", lambda: s.set_banks(doc, key, banks), key=key, value=banks)

   def map_step(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Changes a tile map.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      s, key = self.screens, self.key(rng, doc, "tilemap")
      area = [rng.randrange(-1, 12), rng.randrange(-1, 9), rng.randrange(1, 6), rng.randrange(1, 4)]
      entry, step, rows = rng.choice((0, 5, 0x3FF, 0x1405, 0xF800, 300)), rng.choice((0, 0, 1, 7)), rng.choice((1, 3, 20, 0, 3000))
      fields = rng.choice(({"columns": rng.choice((None, 5, 32, 0, 256))}, {"affine": rng.choice((None, True, 1))},
                           {"cells": damaged(rng, [1, 2, 3, 4])}))
      rng.choice((
         lambda: session.edit("map paint", lambda: s.paint(doc, key, area[0], area[1], entry, area[2], area[3], step),
                              key=key, area=area, value=entry, step=step),
         lambda: session.edit("map cells", lambda: s.to_cells(doc, key), key=key),
         lambda: session.edit("map rows", lambda: s.set_rows(doc, key, rows), key=key, value=rows),
         lambda: session.edit("screen fields", lambda: s.set_fields(doc, key, **fields), key=key, fields=fields)))()

   def import_step(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Imports a picture.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      s, name = self.screens, rng.choice(("Title", "x:Big One", "--", "tiles:T")) + str(rng.randrange(12))
      file, bits = rng.choice(self.pictures), rng.choice((4, 4, 8))
      make_map, make_palette, dedupe, flips = (rng.random() < 0.7 for _ in range(4))
      session.edit("screen import", lambda: s.import_png(doc, name, doc.base_dir / file, bits, make_map, make_palette,
                                                         dedupe, flips),
                   key=name, file=file, value=bits, map=make_map, colors=make_palette, shares=dedupe, flips=flips)


def none(_value: Json) -> None:
   """!Drops what a function gives.
   @param _value  it
   """


def canvas(image: Json) -> Json:
   """!A picture's size and pixels.
   @param image  (width, height, RGBA bytes)
   @return them, the pixels as a digest
   """
   w, h, pixels = image
   return [w, h, digest(pixels)]
