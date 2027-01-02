"""!Compares the changes of sprites and direction grids, and the import of pictures."""
from __future__ import annotations

import copy
import random
from collections.abc import Iterator
from pathlib import Path
from typing import Any

from .common import Case, Json, JsonDict, Samples, Session, digest

## Changes made to one manifest, one after another.
STEPS = 25
## Keys, new and taken, good and bad.
KEYS = ("sprite:NEW", "sprite:new", "sprite:WALKER", "nothing", "", "sprite:A  B", "$item")
SIZES = ((8, 8), (16, 16), (16, 32), (32, 32), (64, 64), (24, 24), (8, 32))
FITS = ("center", "nearest", "smooth")
TRANSPARENCIES = ("alpha", "corner", "color")
NUMBERS = (0, 1, 2, 3, 4, 8, 255, 256, -1)
ROW_NAMES = ("stand", "step", "walk", "new", "")
DIRECTIONS = ("down", "up", "left", "right", "sideways", None)


class Sprites:
   """!The Python editor's sprite code."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and draws pictures to import.
      @param samples  the samples
      """
      from capsule_studio.core import engine, imaging, indexed_png, sprite_grid, sprites
      from capsule_studio.core.document import Document
      self.samples, self.sprites, self.grids, self.imaging = samples, sprites, sprite_grid, imaging
      self.document, self.read_png = Document, engine.bitmap().read_png
      rng = random.Random(3)
      self.pictures = []
      for n, (w, h) in enumerate([*SIZES, (13, 7), (40, 21), (90, 100)]):
         colors = [bytes((rng.randrange(256), rng.randrange(256), rng.randrange(256), rng.choice((0, 255, 255, 140))))
                   for _ in range(5)]
         pixels = bytearray(b"".join(rng.choice(colors) for _ in range(w * h)))
         path = samples.write(f"import/Picture {n}.png", b"")
         engine.bitmap().write_png(path, w, h, pixels)
         self.pictures.append(samples.write(f"import/Picture {n}.png", path.read_bytes()))
      palette = bytes(rng.randrange(256) for _ in range(48))
      self.sheets = [samples.write(f"import/sheet{n}.png", indexed_png.encode(
                        w, h, bytes(rng.randrange(16) for _ in range(w * h)), palette))
                     for n, (w, h) in enumerate(((16, 64), (32, 32), (48, 64), (20, 8)))]

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!Random changes of the sprites of every sample.
      @param rng     the random source
      @param rounds  sessions for each manifest
      @return the cases
      """
      yield {"call": "asset clock", "frames": list(range(300))}, [self.sprites.frames_to_ms(n) for n in range(300)]
      for path in self.pictures:
         for fit in FITS:
            for mode in TRANSPARENCIES:
               w, h = rng.choice(SIZES)
               image = self.read_png(path)
               color = tuple(image[2][:3]) if rng.random() < 0.7 else (255, 0, 255)
               made = self.imaging.prepare(image, w, h, fit, mode, color)
               yield ({"call": "asset picture", "image": self.samples.asked(path), "w": w, "h": h, "fit": fit,
                       "transparency": mode, "color": "#%02x%02x%02x" % color}, [w, h, digest(made[2])])
      sheet = {"key": "sprite:SHEET", "kind": "sprite", "layout": "direction_grid", "width": 16, "height": 32,
               "palette": ["#ff0000"], "rows": ["stand", "step"], "grid": {"image": "art/sheet.png", "indexed": True},
               "animations": [{"rows": ["stand"], "period": 1}, {"rows": ["stand", "step"], "durations": [3, 4]}]}
      self.samples.write("grids/art/sheet.png", self.sheets[2].read_bytes())
      own = self.samples.write("grids/assets.json", {"schema": "capsule.assets/1", "id": "grids", "assets": [
         sheet, {**sheet, "key": "sprite:WIDE", "columns": 4}, {"key": "a:list", "kind": "list", "items": ["sprite:SHEET"]},
         {"key": "sprite:BARE", "kind": "sprite", "width": 16, "height": 16, "palette": ["#123456"],
          "frames": []}]})
      for path in [own, *self.samples.paths]:
         for _ in range(rounds * (4 if path == own else 2)):
            session = Session(self.samples, path, self.document.open(path))
            for _step in range(STEPS):
               self.step(rng, session)
            session.ask("save", session.doc.save)
            yield session.case

   def step(self, rng: random.Random, session: Session) -> None:
      """!One random change.
      @param rng      the random source
      @param session  the session it is made in
      """
      doc = session.doc
      keys = [a["key"] for a in doc.assets("sprite") if isinstance(a.get("key"), str)]
      key = rng.choice(keys) if keys and rng.random() < 0.95 else rng.choice(KEYS)
      asset = doc.find(key) or {}
      if rng.random() < 0.15:
         self.asset_step(rng, session, key)
      elif self.grids.is_grid(asset) or rng.random() < 0.05:
         self.grid_step(rng, session, key, asset)
      else:
         self.sprite_step(rng, session, key, asset)

   def asset_step(self, rng: random.Random, session: Session, key: str) -> None:
      """!A change of the manifest's list of assets."""
      doc, new = session.doc, rng.choice(KEYS)
      w, h = rng.choice(SIZES)
      way = rng.randrange(4)
      if way == 0:
         session.edit("rename asset", lambda: doc.rename_asset(key, new), key=key, new=new)
      elif way == 1:
         session.edit("remove asset", lambda: doc.remove_asset(key), key=key)
      elif way == 2:
         session.edit("new sprite", lambda: self.sprites.new_sprite(doc, new, w, h) and None, key=new, w=w, h=h)
      else:
         rows = rng.sample(ROW_NAMES, rng.randrange(1, 4))
         mirrors = rng.random() < 0.5
         session.edit("new grid", lambda: self.grids.new_grid(doc, new, w, h, rows, mirrors) and None,
                      key=new, w=w, h=h, rows=rows, mirrors=mirrors)

   def sprite_step(self, rng: random.Random, session: Session, key: str, asset: JsonDict) -> None:
      """!A change of a sprite."""
      s, doc = self.sprites, session.doc
      count = len(asset.get("animations") or [None])
      anim = rng.randrange(count)
      try:
         steps = len(s.steps(asset, anim))
      except Exception:   # no such sprite
         steps = 0
      rows = sorted(rng.sample(range(steps), rng.randint(1, min(3, steps)))) if steps else [0]
      number = rng.choice(NUMBERS)
      w, h = rng.choice(SIZES)
      way = rng.randrange(15)
      common: JsonDict = {"key": key, "animation": anim}
      if way < 3:
         size = (asset.get("width"), asset.get("height")) if rng.random() < 0.95 else (8, 8)
         made = [p for p in self.pictures if self.read_png(p)[:2] == size][:1] * rng.randint(1, 3)
         images = [self.read_png(p) for p in made]
         at = rng.choice((None, 0, 1, 99))
         names = [p.stem for p in made] if rng.random() < 0.7 else None
         session.edit("add images", lambda: s.add_images(doc, key, images, anim, at, 5, None, names),
                      images=[self.samples.asked(p) for p in made], at=at, duration=5, names=names, **common)
      elif way == 3:
         made = [p for p in self.pictures if self.read_png(p)[:2] == (asset.get("width"), asset.get("height"))]
         path = rng.choice(made or self.pictures)
         frame = rng.randrange(max(1, len(asset.get("frames", []))))
         session.edit("replace image", lambda: s.replace_image(doc, key, frame, self.read_png(path), path.stem),
                      image=self.samples.asked(path), frame=frame, name=path.stem, **common)
      elif way == 4:
         path = rng.choice(self.sheets)
         session.edit("add sheet", lambda: s.add_sheet_frames(doc, key, path, anim), image=self.samples.asked(path),
                      **common)
      elif way == 5:
         session.edit("durations", lambda: s.set_durations(doc, key, rows, number, anim), rows=rows, value=number,
                      **common)
      elif way == 6:
         session.edit("duplicate", lambda: s.duplicate_steps(doc, key, rows, anim), rows=rows, **common)
      elif way == 7:
         session.edit("remove steps", lambda: s.remove_steps(doc, key, rows, anim), rows=rows, **common)
      elif way == 8:
         by = rng.choice((-1, 1, 2, -5))
         session.edit("move steps", lambda: s.move_steps(doc, key, rows, by, anim), rows=rows, value=by, **common)
      elif way == 9:
         on = rng.random() < 0.5
         session.edit("loop", lambda: s.set_loop(doc, key, on, anim), on=on, **common)
      elif way == 10:
         source = rng.choice((None, anim, 9))
         session.edit("add animation", lambda: s.add_animation(doc, key, source), copy=source, **common)
      elif way == 11:
         session.edit("remove animation", lambda: s.remove_animation(doc, key, anim), **common)
      elif way == 12:
         session.edit("flips", lambda: s.set_flips(doc, key, rows, number, anim), rows=rows, value=number, **common)
      elif way == 13 and rng.random() < 0.5:
         on = rng.random() < 0.5
         session.edit("stream", lambda: s.set_stream(doc, key, on), on=on, **common)
      elif way == 13:
         table = rng.choice((None, [0, 1, 2, 3], [0, 1, 2, 256], [1]))
         session.edit("step table", lambda: s.set_step_table(doc, key, table), table=table, **common)
      else:
         session.edit("resize", lambda: s.resize(doc, key, w, h), w=w, h=h, **common)
      session.ask("sprite", lambda: self.shown(doc.get(key), anim), **common)

   def shown(self, asset: JsonDict, anim: int) -> Json:
      """!What the panel shows of a sprite."""
      s = self.sprites
      return [s.tile_budget(asset)[0], s.steps(asset, anim), s.flips(asset, anim), s.timeline(asset, anim),
              s.step_table(asset)]

   def grid_step(self, rng: random.Random, session: Session, key: str, asset: JsonDict) -> None:
      """!A change of a direction grid."""
      g, doc = self.grids, session.doc
      names = [*g.rows(asset), rng.choice(ROW_NAMES)]
      row, new = rng.choice(names), rng.choice(ROW_NAMES)
      index = rng.randrange(max(1, len(g.animations(asset))))
      number = rng.choice(NUMBERS)
      way = rng.randrange(9)
      if way == 0:
         on = rng.random() < 0.5
         session.edit("mirror", lambda: g.set_right_mirrors_left(doc, key, on), key=key, on=on)
      elif way == 1:
         session.edit("rename row", lambda: g.rename_row(doc, key, row, new), key=key, row=row, new=new)
      elif way == 2:
         source = rng.choice([None, *g.rows(asset)])
         session.edit("add row", lambda: g.add_row(doc, key, new, source), key=key, new=new, row=source)
      elif way == 3:
         session.edit("remove row", lambda: g.remove_row(doc, key, row), key=key, row=row)
      elif way == 4:
         by = rng.choice((-1, 1))
         session.edit("move row", lambda: g.move_row(doc, key, row, by), key=key, row=row, value=by)
      elif way == 5:
         fields: JsonDict = {"rows": rng.sample(names, rng.randint(1, len(names))), "period": number,
                             "durations": rng.choice((None, [3, 4], [2])), "loop": rng.choice((None, False)),
                             "direction": rng.choice(DIRECTIONS)}
         session.edit("add grid animation", lambda: g.add_animation(doc, key, fields["rows"], *[
            fields[k] for k in ("period", "durations", "loop", "direction")]) and None, key=key,
                      fields=copy.deepcopy(fields))
      elif way == 6:
         session.edit("remove grid animation", lambda: g.remove_animation(doc, key, index), key=key, index=index)
      else:
         fields = {k: v for k, v in (("rows", rng.choices(names, k=2)), ("period", number), ("durations", [3, 4]),
                                     ("loop", rng.choice((None, True, False))), ("direction", rng.choice(DIRECTIONS)))
                   if rng.random() < 0.4}
         session.edit("set grid animation", lambda: g.set_animation(doc, key, index, **fields), key=key, index=index,
                      fields=copy.deepcopy(fields))
      session.ask("grid", lambda: self.grid_shown(doc, key), key=key)

   def grid_shown(self, doc: Any, key: str) -> Json:
      """!What the panel shows of a direction grid."""
      g, asset = self.grids, doc.get(key)
      cells, error = g.cell_frames(doc, key)
      walks = [[g.compiled_index(asset, i, d) for d in g.directions()] for i in range(len(g.animations(asset)))]
      drawn = None if cells is None else [digest(g.frame_image(cells, f, f == 2)[2]) for f in range(cells["frames"])]
      return [g.columns(asset), g.right_mirrors_left(asset), g.rows(asset), error, drawn, walks]
