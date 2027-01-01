"""!Compares affine animations, effects on the screen's lines and the engine's scenes."""
from __future__ import annotations

import os
import random
from collections.abc import Iterator
from pathlib import Path

from .common import Case, Json, JsonDict, Samples, Session, answer, damaged, digest, same

## Changes made to one file, and what is asked for each round.
STEPS, FILES, EFFECTS = 25, 30, 60
NAMES = ("spin", "pulse", "turn_left", "_x", "a__b", "9lives", "two words", "", "Größe", "None", "x1")
VALUES = (0, 1, -1, 4, 16, 127, 128, -128, -129, 255, 256, 0x100, -0x100, 0x7FFC, 0x7FFD, 0x7FFF, -0x8000, 0x8000)
FIELDS = {"frame": ("x_scale", "y_scale", "rotation", "duration"), "loop": ("count",), "jump": ("target",), "end": ()}
SETTINGS = {"start_line": (0, 161), "end_line": (0, 161), "frequency": (0, 255), "amplitude": (0, 255), "delay": (0, 255),
            "base": (-256, 256), "period": (0, 256), "speed": (-256, 256), "radius": (0, 240), "growth": (-240, 240)}
## A viewer that draws frames from their numbers, or fails in one of several ways.
VIEWER = """#!/usr/bin/env python3
import sys
way = {way!r}
if sys.argv[1] == "--check":
   print("two rounds\\nscripts 2")
   print("error", file=sys.stderr)
   sys.exit(3 if way == "fails" else 0)
frames = [int(n) for n in sys.argv[2].split(",")]
if way == "fails":
   print("no  such frame ")
   sys.exit(2)
if way != "silent":
   with open(sys.argv[4], "wb") as out:
      for n in frames:
         out.write(b"".join(((n * 977 + i * 31) & 0xFFFF).to_bytes(2, "little") for i in range(240 * 160 - (way == "short"))))
"""


class Motion:
   """!The Python editor's affine animations, scanline effects and scenes."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and writes engines with viewers.
      @param samples  the samples
      """
      from capsule_studio.core import anim_affine, anim_scanline, anim_scene, document, paths
      self.samples, self.affine, self.scanline, self.scene = samples, anim_affine, anim_scanline, anim_scene
      self.document, self.relative = document, paths.relative
      self.viewers = {way: self.viewer(f"motion/engine/build/{way}/capsule_anim_view", way) for way in ("good", "fails", "silent", "short")}
      for name in ("build-b/capsule_anim_view.exe", "build/capsule_anim_view_old", "build-b/x/y/capsule_anim_view",
                   "build-b/x/y/z/capsule_anim_view", "other/capsule_anim_view", "build/a/capsule_anim_view.txt"):
         samples.write(f"motion/engine/{name}", b"")
      self.count = 0

   def viewer(self, name: str, way: str) -> Path:
      """!Writes a viewer.
      @param name  its file
      @param way   how it behaves
      @return its file in Python's copy
      """
      path = self.samples.write(name, VIEWER.format(way=way).encode())
      for made in (path, Path(self.samples.asked(path))):
         made.chmod(0o755)
      return path

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  how often each is asked for
      @return them
      """
      for _ in range(rounds):
         for _ in range(FILES):
            yield self.changed(rng)
            yield self.broken(rng)
         for _ in range(EFFECTS):
            yield self.effect(rng)
      yield from self.scenes()

   # -- affine animations -----------------------------------------------------------------------------------------

   def opened(self, data: JsonDict) -> tuple[Session, Json]:
      """!Writes and opens a file of animations.
      @param data  its data
      @return the session and its document
      """
      self.count += 1
      path = self.samples.write(f"motion/{self.count}/anims.affine.json", data)
      doc = self.document.Document.open(path, self.affine.SCHEMA)
      session = Session(self.samples, path, doc, engine=str(self.samples.engine))
      session.request["call"] = "asset affine edits"
      return session, doc

   def command(self, rng: random.Random) -> JsonDict:
      """!A random command.
      @param rng  the random source
      @return it
      """
      op = rng.choice(("frame", "frame", "frame", "loop", "loop", "jump", "end"))
      ranges = {"x_scale": 40, "y_scale": 40, "rotation": 30, "duration": 9, "count": 4, "target": 6}
      low = {"x_scale": -40, "y_scale": -40, "rotation": -30}
      return {"op": op, **{key: rng.randint(low.get(key, 0), ranges[key]) for key in FIELDS[op]}}

   def look(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!Asks for what the page shows.
      @param rng      the random source
      @param session  the session
      @param doc      its document
      """
      session.ask("affine problems", lambda: self.affine.check_data(doc.data))
      index, count, every = rng.randrange(max(1, len(doc.data.get("anims") or [0]))), rng.choice((5, 60, 300)), rng.choice((7, 40))
      shape, double = rng.choice(("ball", "box")), rng.random() < 0.5
      session.ask("affine run", lambda: self.ran(doc, index, count, every, shape, double),
                  index=index, count=count, every=every, shape=shape, double=double)
      to, named = doc.path.parent / rng.choice(("a.h", "../b.h", "inc/deep/c.h")), rng.random() < 0.7
      source = self.relative(doc.path, to.parent) if named else ""
      session.ask("affine export", lambda: self.affine.write_if_changed(to, self.affine.export_cpp(doc.data, source)),
                  to=self.samples.asked(Path(os.path.normpath(to))), named=named)

   def ran(self, doc: Json, index: int, count: int, every: int, shape: str, double: bool) -> Json:
      """!A run of an animation as the probe describes it.
      @param doc     the document
      @param index   the animation
      @param count   its steps
      @param every   how often a picture is drawn
      @param shape   the sprite's shape
      @param double  whether its area is doubled
      @return the steps
      """
      made = []
      for s in self.affine.simulate(doc.data["anims"][index]["cmds"], count):
         m = s.matrix
         w, h, pixels = self.affine.render_sprite(m, shape, double) if s.step % every == 0 else (0, 0, b"")
         made.append([[s.step, s.cmd, s.delay, s.loop, s.x_scale, s.y_scale, s.rotation, m.pa, m.pb, m.pc, m.pd], s.ended, s.problem,
                      [w, h, digest(pixels)] if w else None])
      return made

   def broken(self, rng: random.Random) -> Case:
      """!Looks at a file with wrong or odd values.
      @param rng  the random source
      @return the case
      """
      data: JsonDict = {"schema": self.affine.SCHEMA, "anims": [
         {"name": rng.choice(NAMES), "cmds": [self.command(rng) for _ in range(rng.randrange(1, 9))]} for _ in range(rng.randrange(1, 4))]}
      for _ in range(rng.choice((0, 0, 1, 2))):
         data = damaged(rng, data, ("schema", "anims", "cmds"))
      data["schema"] = self.affine.SCHEMA
      session, doc = self.opened(data)
      for _ in range(3):
         self.look(rng, session, doc)
      return session.case

   def changed(self, rng: random.Random) -> Case:
      """!Random changes of a file, as the page makes them.
      @param rng  the random source
      @return the case
      """
      session, doc = self.opened(self.affine.sample())
      session.ask("affine sample", lambda: self.formatted(self.affine.sample()))
      for _ in range(STEPS):
         self.change(rng, session, doc)
         if rng.random() < 0.3:
            self.look(rng, session, doc)
      session.ask("save", doc.save)
      return session.case

   def formatted(self, data: JsonDict) -> str:
      """!A file's text as the editor writes it.
      @param data  its data
      @return the text
      """
      path = self.samples.theirs / "sample.tmp"
      self.document.Document(data, None, self.affine.SCHEMA).save(path)
      text = path.read_text(encoding="utf-8")
      path.unlink()
      return text.rstrip("\n")

   def change(self, rng: random.Random, session: Session, doc: Json) -> None:
      """!One change.
      @param rng      the random source
      @param session  the session
      @param doc      its document
      """
      core, anims = self.affine, doc.data["anims"]
      way = rng.randrange(8) if anims else 0
      if way == 0:
         name, at = rng.choice(NAMES), rng.randint(0, len(anims))
         session.edit("affine add", lambda: self.add(doc.data, name or self.free(anims), at), index=at, name=name)
         return
      i = rng.randrange(len(anims))
      cmds = anims[i]["cmds"]
      kind, row = rng.choice(core.OPS), rng.randrange(max(1, len(cmds)))
      if way == 1 and len(anims) > 1:
         session.edit("affine remove", lambda: void(anims.pop(i)), index=i)
      elif way == 2:
         name = rng.choice(NAMES[:7])
         session.edit("affine rename", lambda: self.rename(doc.data, i, name), index=i, name=name)
      elif way == 3 or not cmds:
         at = rng.randint(0, len(cmds))
         session.edit("affine insert", lambda: cmds.insert(at, core.default_entry(kind)), index=i, row=at, kind=kind)
      elif way == 4:
         session.edit("affine drop", lambda: void(cmds.pop(row)), index=i, row=row)
      elif way == 5:
         other = rng.randrange(len(cmds))
         session.edit("affine swap", lambda: self.swap(cmds, row, other), index=i, row=row, other=other)
      elif way == 6 or not FIELDS[cmds[row]["op"]]:
         session.edit("affine kind", lambda: cmds.__setitem__(row, core.default_entry(kind)), index=i, row=row, kind=kind)
      else:
         key, value = rng.choice(FIELDS[cmds[row]["op"]]), rng.choice((*VALUES, rng.randrange(8), rng.randrange(8)))
         session.edit("affine field", lambda: self.set_field(cmds, row, key, value), index=i, row=row, name=key, value=value)

   # The changes below are written as the panel ui/editors/anim_affine.py makes them.

   @staticmethod
   def free(anims: list[Json]) -> str:
      """!A new animation's name.
      @param anims  the animations
      @return it
      """
      name, n, taken = "anim", 1, {a.get("name") for a in anims}
      while name in taken:
         n += 1
         name = f"anim{n}"
      return name

   def add(self, data: JsonDict, name: str, at: int) -> None:
      """!Adds an animation.
      @param data  the file's data
      @param name  its name
      @param at    its place
      """
      if name in {a.get("name") for a in data["anims"]}:
         raise ValueError(f"an animation is called {name!r} already")
      data.setdefault("anims", []).insert(at, {"name": name, "cmds": [self.affine.end()]})

   @staticmethod
   def rename(data: JsonDict, i: int, name: str) -> None:
      """!Renames an animation.
      @param data  the file's data
      @param i     the animation
      @param name  its new name
      """
      if any(o.get("name") == name for o in data["anims"]):
         raise ValueError(f"an animation is called {name!r} already")
      data["anims"][i]["name"] = name

   @staticmethod
   def swap(cmds: list[Json], a: int, b: int) -> None:
      """!Swaps two commands.
      @param cmds  the commands
      @param a     one
      @param b     the other
      """
      cmds[a], cmds[b] = cmds[b], cmds[a]

   def set_field(self, cmds: list[Json], row: int, key: str, value: int) -> None:
      """!Sets a command's field.
      @param cmds   the commands
      @param row    the command
      @param key    the field
      @param value  its value
      """
      entry = {**cmds[row], key: value}
      self.affine.to_cmd(entry)
      cmds[row] = entry

   # -- effects and scenes ----------------------------------------------------------------------------------------

   def effect(self, rng: random.Random) -> Case:
      """!An effect with random settings.
      @param rng  the random source
      @return the case
      """
      core = self.scanline
      settings = {key: rng.randint(low, high) for key, (low, high) in SETTINGS.items() if rng.random() < 0.5}
      frames, register, source = rng.choice((1, 7, 40)), rng.choice(list(core.REGISTERS)), rng.choice(list(core.SOURCES))
      effect = core.Effect(register, source, **settings)

      def shown() -> Json:
         problems = effect.problems()
         if problems:
            return [problems]
         tables = core.tables(effect, frames)
         last, pixels = tables[-1], core.render(register, tables[-1])
         rgba = bytes(b for i in range(0, len(pixels), 3) for b in (*pixels[i:i + 3], 255))
         plotted = [core.signed(v) if register in ("bg_x", "bg_y") else v & 0xFF for v in last]
         return [problems, [digest(t) for t in tables], last, [self.meaning(register, v) for v in last], plotted,
                 [core.SCREEN_WIDTH, core.SCREEN_HEIGHT, digest(rgba)]]

      return ({"call": "asset scanline", "engine": str(self.samples.engine), "register": register, "source": source,
               "frames": frames, **settings}, answer(shown))

   def meaning(self, register: str, value: int) -> str:
      """!What an entry means, as the panel tells it.
      @param register  the register
      @param value     the entry
      @return it in words
      """
      core = self.scanline
      if register in ("bg_x", "bg_y"):
         return f"scroll {core.signed(value)}"
      upper, lower = value >> core.WINDOW_LINE_SHIFT, value & core.BYTE_MASK
      if register == "win0_h":
         return f"x {upper} to {lower}" if lower > upper else "closed"
      return f"eva {lower}, evb {upper}"

   def scenes(self) -> Iterator[Case]:
      """!The scenes, the places of viewers, and what viewers give.
      @return the cases
      """
      core, ours = self.scene, Path(self.samples.asked(self.samples.theirs / "motion/engine"))
      yield ({"call": "asset scenes", "engine": str(self.samples.engine)},
             [[[s.index, s.name, s.first, s.frames] for s in core.scenes()], [str(p) for p in core.viewer_candidates()], None])
      root, core.engine.root = core.engine.root, lambda *_a: self.samples.theirs / "motion/engine"
      os.environ[core.VIEWER_ENV] = "/nowhere/viewer"
      found = [[s.index, s.name, s.first, s.frames] for s in core.scenes()]
      yield ({"call": "asset scenes", "engine": str(ours), "variable": "/nowhere/viewer"},
             [found, [str(p) for p in core.viewer_candidates()], str(core.find_viewer())])
      core.engine.root = root
      del os.environ[core.VIEWER_ENV]
      for path in (*self.viewers.values(), self.samples.theirs / "motion/none"):
         asked = {"call": "asset scenes", "viewer": self.samples.asked(path)}
         frames = [1, 5, 60, 61, 700]
         yield {**asked, "check": True}, answer(lambda: core.Viewer(path).check())
         yield {**asked, "frames": frames}, answer(lambda: self.drawn(core.Viewer(path), frames))

   @staticmethod
   def drawn(viewer: Json, frames: list[int]) -> Json:
      """!Frames of a viewer as digests.
      @param viewer  the viewer
      @param frames  the frames
      @return them
      """
      pictures = [viewer.frame(n) for n in frames]
      return [[240, 160, digest(b for i in range(0, len(p), 3) for b in (*p[i:i + 3], 255))] for p in pictures]


def void(_value: Json) -> None:
   """!Drops a value.
   @param _value  it
   """


def agrees(ours: Json, theirs: Json) -> bool:
   """!Whether two answers mean the same: Python's own words for a value that is no number have no wording to keep.
   @param ours    Turquoise's answer
   @param theirs  the Python editor's
   @return whether they agree
   """
   python = ("invalid literal", "argument must be")
   # A command that is no object and weights below 0 stop the Python editor.
   if isinstance(theirs, dict) and (theirs.get("kind") == "AttributeError" or "bytes must be in range" in theirs.get("error", "")):
      return True
   if isinstance(theirs, dict) and "error" in theirs:
      return isinstance(ours, dict) and "error" in ours and (
         ours["error"] == theirs["error"] or theirs["kind"] in ("TypeError", "KeyError", "AttributeError", "IndexError") or
         any(words in theirs["error"] for words in python))
   if isinstance(theirs, str) and isinstance(ours, str) and any(words in theirs for words in python):
      return "is no number" in ours
   if isinstance(theirs, list) and isinstance(ours, list):
      return len(ours) == len(theirs) and all(agrees(a, b) for a, b in zip(ours, theirs))
   return same(ours, theirs)
