"""!Compares door animations: their edits, their pictures alone and on maps, and where a world has them."""
from __future__ import annotations

import json
import random
from collections.abc import Iterator
from pathlib import Path

from .common import Case, Json, Samples, Session, damaged, digest

## Changes made to one manifest, one after another.
STEPS = 30
KEYS = ("door:NEW", "door:A B", "door:", "door", "sprite:X", "", "door:Haus", "door:x:y")
TEXTS = ("t3", "t0 p1 hv", "T12 V", "t1 p", "t1 x", "0x1004", "12", "-1", "", "  ", "t", "hello", "t3 h p2", "0b11", "012", "p1",
         "7 9", "t1 p99", "70000")
ENTRIES: tuple[Json, ...] = (0, 5, 0x1004, 0xFFFF, 0x10000, -1, "x", None, {"tile": 0}, {"tile": 1, "palette": 0, "flip": ""},
                             {"tile": 2, "palette": 3, "flip": "hv"}, {"tile": 99}, {"tile": 1, "palette": 16}, {"x": 1})
SOUNDS: tuple[Json, ...] = ({"open": "sound:SE_DOOR"}, {"open": "sound:NONE", "close": "sound:CREAK"}, {"open": None, "close": ""},
                            {}, None, {"open": "door"}, {"close": 3}, {"open": "sound:TABBED", "close": "sound:Late1"},
                            {"shut": "sound:X"})
SCRIPT = ("const SE_DOOR = 4;\n\tconst\tTABBED\t= 5;\r\n const Late1=1;\nconstX = 2;\nconst 1A = 3;\nif const Y = 1;\n"
          "const Z == 2;\nconst\nW = 1;\nconst Ä = 2;\nconst A9ä = 2;\nconst Q: 3;\n")


class Doors:
   """!The Python editor's doors."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and writes games with doors.
      @param samples  the samples
      """
      from capsule_studio.core import doors, indexed_png
      from capsule_studio.core.document import Document
      from capsule_studio.core.world import Project
      self.samples, self.doors, self.document = samples, doors, Document
      rng = random.Random(4)
      for name, w, h in (("one", 16, 48), ("two", 32, 96), ("odd", 20, 8)):
         pixels = bytes(rng.randrange(16) for _ in range(w * h))
         samples.write(f"sheets/{name}.png", indexed_png.encode(w, h, pixels, bytes(rng.randrange(256) for _ in range(48))))
      samples.write("sheets/bad.png", b"none")
      self.sheets = ["one", "two", "odd", "bad", "none"]
      own = [p for p in samples.paths if '"door"' in p.read_text(encoding="utf-8")]
      found = [a for p in own for a in json.loads(p.read_text(encoding="utf-8"))["assets"] if a["kind"] == "door"]
      simple = [a for a in found if "image" not in a.get("sheet", {})]
      assets = simple + [{"key": "sound:CREAK", "kind": "sound"}] if simple else []
      samples.write("game/reference/project.json", {"maps": "none.json", "assets": "data/assets.json", "scripts": "s/scripts.json"})
      samples.write("game/s/scripts.json", {"sources": ["a.cscript", "none.cscript", 3]})
      samples.write("game/s/a.cscript", SCRIPT.encode())
      samples.write("near/w/world.json", {"schema": "capsule.world/1", "scripts": "../scripts.json"})
      samples.write("near/scripts.json", {"sources": ["a.cscript"]})
      samples.write("near/a.cscript", SCRIPT.encode())
      self.manifests = own + [samples.write(p, {"schema": "capsule.assets/1", "id": "d", "assets": assets})
                              for p in ("game/data/assets.json", "near/data/assets.json")]
      for i in range(6):
         self.manifests.append(samples.write(f"damaged{i}/assets.json", {
            "schema": "capsule.assets/1", "id": "d", "assets": [damaged(rng, a) for a in simple]}))
      self.worlds = {}
      for path in own:
         world = path.parent / "world.json"
         if world.is_file():
            self.worlds[world] = Project.open(world)

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  sessions for each manifest
      @return them
      """
      for path in self.manifests:
         for _ in range(rounds):
            yield self.session(rng, path)

   def key(self, rng: random.Random, doc: Json) -> str:
      """!A door's key.
      @param rng  the random source
      @param doc  the manifest
      @return it
      """
      keys = [str(a.get("key")) for a in self.doors.doors(doc)]
      return rng.choice(keys) if keys and rng.random() < 0.97 else rng.choice(KEYS)

   def is_whole(self, doc: Json, key: str) -> bool:
      """!Whether a door is there and compiles.
      @param doc  the manifest
      @param key  the door
      @return True when it does
      """
      return bool(doc.find(key)) and bool(doc.compile_asset(doc.get(key)).ok)

   def session(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a manifest's doors.
      @param rng   the random source
      @param path  the manifest
      @return the case
      """
      doc = self.document.open(path)
      session = Session(self.samples, path, doc)
      session.ask("door worlds", lambda: [self.samples.asked(p) for p in self.doors.worlds_near(doc)])
      for _ in range(STEPS):
         self.change(rng, session, doc)
         self.look(rng, session, doc)
         self.look_on_map(rng, session, doc)
      session.ask("save", doc.save)
      return session.case

   def change(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Changes a door.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      d, key, name, which = self.doors, self.key(rng, doc), rng.choice(KEYS), rng.choice(("open", "close", "close", "shut"))
      w, h, layers, show = rng.choice((1, 1, 2, 3, 0)), rng.choice((1, 2, 4)), rng.choice((1, 2, 3, 5, 0)), rng.choice(
         ("tiles", "override", "override", "x"))
      step = [rng.choice(("closed", 0, 1, 2, 7)), rng.choice((1, 4, 8, 0, 300))]
      if not self.is_whole(doc, key):
         w = max(w, 1)
      asset = doc.find(key)
      steps: Json = rng.choice(("reverse", [step], [["closed", 2], step, [1, 3]], []))
      if asset is not None and isinstance(asset.get("open"), list) and rng.random() < 0.4:
         steps = asset["open"] + [step]
      fields = {rng.choice(("exit", "load_at", "frame_tiles", "sounds", "sounds")): None}
      for name_ in fields:
         fields[name_] = rng.choice({"exit": ("down", "left", "up", "x", None), "load_at": ("end", 0, 700, 1023, 9999, None),
                                     "frame_tiles": (1, 4, 8, 0, None), "sounds": SOUNDS}[name_])
      cell, layer, slot, frame = rng.randrange(5), rng.randrange(3), rng.randrange(4), rng.choice((0, 0, 1, 2, 5))
      entry = rng.choice(ENTRIES)
      sheet = session.samples.theirs / "sheets" / f"{rng.choice(self.sheets)}.png"
      rng.choice((
         lambda: session.edit("add door", lambda: none(d.new_door(doc, name, w, h, show)), key=name, w=w, h=h, show=show),
         lambda: session.edit("door size", lambda: d.set_cells(doc, key, w, h), key=key, w=w, h=h),
         lambda: session.edit("door layers", lambda: d.set_layers(doc, key, layers), key=key, value=layers),
         lambda: session.edit("door show", lambda: d.set_show(doc, key, show), key=key, show=show),
         lambda: session.edit("door fields", lambda: d.set_fields(doc, key, **fields), key=key, fields=fields),
         lambda: session.edit("door steps", lambda: d.set_steps(doc, key, which, steps), key=key, which=which, steps=steps),
         lambda: session.edit("set door entry", lambda: d.set_entry(doc, key, cell, layer, slot, entry, frame), key=key,
                              cell=cell, layer=layer, slot=slot, frame=frame, entry=entry),
         lambda: session.edit("door sheet", lambda: none(d.set_sheet_image(doc, key, sheet)), key=key,
                              path=self.samples.asked(sheet))))()

   def look(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Asks for the list, the entries, a movement and a picture.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      d, key, text, which = self.doors, self.key(rng, doc), rng.choice(TEXTS), rng.choice(("open", "close"))
      frame, shown = rng.choice((None, 0, 1, 2, 9)), rng.randrange(3)

      def entries() -> Json:
         asset = doc.get(key)
         (w, h), layers = d.cells_of(asset), d.layers_of(asset)
         return [slot_text(d, asset, r // layers, r % layers, s, shown) for r in range(w * h * layers) for s in range(4)]

      session.ask("door list", lambda: d.lines(doc))
      session.ask("door entry", lambda: [d.parse_entry(text), d.entry_text(d.parse_entry(text))], text=text)
      if self.is_whole(doc, key):   # of a broken door Python reads letters as entries and stops at a broken step
         session.ask("door entries", entries, key=key, frame=shown)
         session.ask("door timeline", lambda: d.timeline(doc.get(key), which), key=key, which=which)
      session.ask("door picture", lambda: canvas(d.render_alone(d.check(doc, doc.get(key)), frame)), key=key, frame=frame)

   def look_on_map(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Asks for a picture on a map and for the cells with doors.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      """
      if not self.worlds:
         return
      d, key = self.doors, self.key(rng, doc)
      path, project = rng.choice(list(self.worlds.items()))
      name, frame = rng.choice(project.map_names()), rng.choice((None, 0, 1, 2))
      x, y, wanted = rng.randrange(-2, 20), rng.randrange(-2, 20), rng.choice((None, key, key))
      where = {"world": self.samples.asked(path), "map": name}

      def place() -> Json:
         found = d.find_anchor(project, key, name)
         return found and [found[0], [found[1], found[2], key, found[3]]]

      session.ask("door on map", lambda: canvas(d.render_on_map(project, name, x, y, d.check(doc, doc.get(key)), frame)),
                  key=key, frame=frame, x=x, y=y, **where)
      session.ask("door cells", lambda: d.bound_cells(project, name, wanted), key=wanted, **where)
      session.ask("door place", place, key=key, **where)


def slot_text(doors: Json, asset: Json, cell: int, layer: int, slot: int, frame: int) -> str:
   """!An entry as the panel shows it.
   @param doors  the editor's doors
   @param asset  the door
   @param cell   the cell
   @param layer  the layer
   @param slot   the entry
   @param frame  the frame
   @return its words
   """
   try:
      entry = doors.entry(asset, cell, layer, slot, frame)
      return "?" if isinstance(entry, bool) else str(doors.entry_text(entry))
   except (IndexError, KeyError, TypeError, ValueError):
      return "?"


def none(_: Json) -> None:
   """!Drops what an edit gives.
   @param _  it
   """


def canvas(image: Json) -> Json:
   """!A picture's size and pixels.
   @param image  (width, height, RGBA bytes), or None
   @return them, the pixels as a digest
   """
   return image and [image[0], image[1], digest(image[2])]
