"""!Compares text box styles and menus: settings, checks, and texts and menus run in them display frame by frame."""
from __future__ import annotations

import random
from collections.abc import Iterator, Sequence
from pathlib import Path

from .common import Case, Json, JsonDict, Samples, Session, digest

## Changes made to one manifest, one after another.
STEPS = 25
KEYS = ("text_box:NEW", "new", "text_box:BOX", "text_box:", "", "text_box:bad key", "sprite:A", "text_box:A.B")
NUMBERS = (0, 1, 2, 3, 4, 8, 15, 16, 20, 32, 63, 255, 256, 1023, -1)
IMAGES = ("frame.png", "arrow.png", "./frame.png", "sub//x.png", "/abs.png", "", None, "none.png", "C:/x.png")
SCRIPTS = ("down down a", "up up a", "down*60 a", "right down left up b", "wait 9 up+a", "down,down down down down a",
           "down*200", "", "jump", "wait", "down*x", "start b", "down*45 wait 3 up*50 b")
## Every how many display frames the pixels are compared.
TYPING_STEP, MENU_STEP = 23, 5
PLACEHOLDERS = {0x80: [0x41, 0x42], 0x81: [0x30], 0x82: []}
GLYPHS = list(range(0x20, 0x80))
ENDS = [0xFA, 0xFB, 0xFE, 0xFE]


class Boxes:
   """!The Python editor's text box code."""

   def __init__(self, samples: Samples) -> None:
      """!Loads the editor and writes a game with many kinds of boxes.
      @param samples  the samples
      """
      from capsule_studio.core import asset_tables, engine, menu_styles, text_boxes, text_window
      from capsule_studio.core.document import Document
      self.samples, self.boxes, self.menus, self.window = samples, text_boxes, menu_styles, text_window
      self.document, self.engine, self.lists, self.fonts = Document, engine, asset_tables, {}
      data = samples.theirs / "tests/data/ui"
      for name in ("arrow.png", "frame.png", "ui.font.json"):
         samples.write("boxes/" + name, (data / name).read_bytes())
      font = {"font": "font:UI", "kind": "text_box"}
      self.path = samples.write("boxes/assets.json", {
         "schema": "capsule.assets/1", "id": "boxes", "assets": [
            {"key": "font:UI", "kind": "font", "font": "ui.font.json"},
            {"key": "text_box:BOX", **font, "window": {"x": 2, "y": 15, "width": 26, "height": 4, "lines": 2, "top": 1}},
            {"key": "text_box:COUNT", **font, "fonts": {"2": "font:UI"}, "frame": {"image": "frame.png", "pad_top": 1},
             "window": {"x": 1, "y": 1, "width": 12, "height": 6, "lines": 3, "typing": "counter", "char_delay": 2,
                        "speedup": "per_frame", "lead_frames": 5, "left": 3, "background": 1, "ink": 2, "shadow": 3,
                        "arrow_image": {"image": "arrow.png", "steps": [0, 1], "delay": 4}}},
            {"key": "text_box:MENU", **font, "window": {"width": 10, "height": 10, "arrow": 65, "background": 4},
             "menu": {"option_x": 8, "row_height": 10, "cursor": 62, "cursor_width": 8, "cursor_height": 8,
                      "arrow_sprite": "sprite:ARROW", "arrow_amplitude": 5, "arrow_speed": 9}}],
         "editor": {"text_boxes": [
            {"name": "Old Box", "font": "font:UI", "window": {"x": 3, "arrow": 255, "font_count": 2, "width": 99},
             "frame": {"pad_left": 2}, "preview": {"colors": ["#ff0000"]}},
            {"name": "old-box", "window": {"typing": 1}}, {}]}})
      self.manifests = [p for p in samples.paths if '"text_box"' in p.read_text(encoding="utf-8")] + [self.path]

   def cases(self, rng: random.Random, rounds: int) -> Iterator[Case]:
      """!The cases.
      @param rng     the random source
      @param rounds  sessions for each manifest
      @return them
      """
      for path in self.manifests:
         for _ in range(rounds * (3 if path == self.path else 1)):
            yield self.session(rng, path)

   def font(self, doc: Json, key: str) -> Json:
      """!A compiled font of a manifest.
      @param doc  the manifest
      @param key  its key
      @return it, or None
      """
      path = dict(self.lists.fonts(doc)).get(key)
      if path is None:
         return None
      if path not in self.fonts:
         from capsule_studio.core import text_tables
         self.fonts[path] = text_tables.TextContext.for_manifest(path).font(path)
      return self.fonts[path]

   def codes(self, rng: random.Random, length: int) -> list[int]:
      """!Random codes of a text.
      @param rng     the random source
      @param length  about how many
      @return them
      """
      out: list[int] = []
      controls = [(code, sum(widths)) for code, widths in self.window.text_render.encoder().CONTROL_CODES.values()]
      for _ in range(length):
         way = rng.random()
         if way < 0.85:
            out.append(rng.choice(GLYPHS))
         elif way < 0.92:
            out.append(rng.choice(ENDS))
         elif way < 0.94:
            out += [0xFD, rng.choice((0x80, 0x81, 0x82, 0x83, 1))]
         else:
            code, count = rng.choice(controls)
            out += [0xFC, code] + [rng.randrange(20) for _ in range(count - (rng.random() < 0.02))]
      return out

   def session(self, rng: random.Random, path: Path) -> Case:
      """!Random changes of a manifest's boxes.
      @param rng   the random source
      @param path  the manifest
      @return the case
      """
      doc = self.document.open(path)
      session = Session(self.samples, path, doc)
      for _ in range(STEPS):
         keys = self.boxes.keys(doc)
         key = rng.choice(keys) if keys and rng.random() < 0.95 else rng.choice(KEYS)
         rng.choice((self.window_step, self.window_step, self.art_step, self.style_step, self.menu_step, self.menu_step))(
            rng, session, doc, key)
         session.ask("box styles", lambda: [self.boxes.keys(doc), len(self.boxes.legacy_styles(doc))])
         keys = self.boxes.keys(doc)
         if keys:
            self.look(rng, session, doc, rng.choice(keys))
      session.ask("save", doc.save)
      return session.case

   def look(self, rng: random.Random, session: Session, doc: Json, key: str) -> None:
      """!Asks for a style's checks and pictures.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      @param key      the style
      """
      b, base = self.boxes, doc.base_dir
      style = b.find(doc, key)
      font = self.font(doc, str(style.get("font")))

      def checks() -> Json:
         box = b.fit_box(style, None)
         return [b.check(style, font, b.font_keys(doc), base), box["width"], box["lines"]]

      session.ask("box checks", checks, key=key)
      way = rng.random()
      if way < 0.3:
         session.ask("box picture", lambda: [canvas(b.preview(style, None, base=base)), canvas(b.arrow_strip(style, base))],
                     key=key)
      elif way < 0.6:
         keys, codes = rng.choice(self.window.KEY_POLICIES), self.codes(rng, rng.choice((5, 30, 60)))
         session.ask("box typing", lambda: self.typing(doc, style, font, codes, keys), key=key, codes=codes, keys=keys,
                     placeholders={str(k): v for k, v in PLACEHOLDERS.items()})
      elif way < 0.95:
         items = [self.codes(rng, rng.randrange(1, 9)) for _ in range(rng.choice((0, 1, 2, 5, 7, 9)))]
         items = [[c for c in item if c not in ENDS] for item in items]
         frame = rng.randrange(60)
         session.ask("menu run", lambda: self.run(style, font, items, base, frame), key=key, items=items, frame=frame)
      else:
         codes = self.codes(rng, 12)
         session.ask("line width", lambda: self.window.line_width(font, codes, PLACEHOLDERS) if font else None,
                     font=str(style.get("font")), codes=codes, placeholders={str(k): v for k, v in PLACEHOLDERS.items()})

   def typing(self, doc: Json, style: JsonDict, font: Json, codes: list[int], keys: str) -> Json:
      """!A text typed in a style.
      @param doc    the manifest
      @param style  the style
      @param font   its font
      @param codes  the text
      @param keys   the key policy
      @return what happened
      """
      if font is None:
         return None
      b = self.boxes
      control = {n: self.font(doc, k) for n, k in b.control_fonts(style).items()}
      run = b.typing(style, font, codes, keys, {n: f for n, f in control.items() if f}, PLACEHOLDERS, doc.base_dir)
      stops = b.wait_frames(run)
      return [*run.size, len(run.frames), frames(run.frames, TYPING_STEP), run.waits, stops, run.done, run.typed,
              canvas(b.preview(style, None, None, 0, doc.base_dir, None, stops[0], run))]

   def run(self, style: JsonDict, font: Json, items: list[list[int]], base: Path, frame: int) -> Json:
      """!A menu run in a style.
      @param style  the style
      @param font   its font
      @param items  the options
      @param base   the manifest's folder
      @param frame  the display frame drawn
      @return what happened
      """
      if font is None:
         return None
      m = self.menus
      run = m.run(style, font, items, base=base)
      arrows = [n for a in run.arrows for n in (int(a.up), int(a.down), a.up_dy, a.down_dy)]
      return [*run.size, frames(run.frames, MENU_STEP), run.cursors, run.scrolls, arrows, m.describe(run),
              canvas(m.preview(run, frame, base))]

   def window_step(self, rng: random.Random, session: Session, doc: Json, key: str) -> None:
      """!Changes a setting of a window or a frame.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      @param key      the style
      """
      field = rng.choice(self.boxes.config_fields())
      if field.words:
         word = rng.choice((*field.words, "other", None))
         session.edit("box setting", lambda: self.boxes.set_value(doc, key, field.group, field.name, word), key=key,
                      group=field.group, name=field.name, text=word)
         return
      value = rng.choice((*NUMBERS, None, rng.randint(field.low, field.high), rng.randint(0, 12)))
      session.edit("box setting", lambda: self.boxes.set_value(doc, key, field.group, field.name, value), key=key,
                   group=field.group, name=field.name, value=value)

   def art_step(self, rng: random.Random, session: Session, doc: Json, key: str) -> None:
      """!Changes colors, pictures or fonts.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      @param key      the style
      """
      b = self.boxes
      colors = [f"#{rng.randrange(1 << 24):06x}" for _ in range(rng.choice((15, 15, 3, 16, 0)))]
      colors = rng.choice((colors, colors, None))
      group, image = rng.choice(("window", "frame")), rng.choice(IMAGES)
      steps, delay = [rng.randrange(6) for _ in range(rng.randrange(4))], rng.choice((0, 3, 300))
      height, number = rng.choice((None, 1, 4, 8, 40)), rng.choice((0, 1, 7, 254, 255, -1))
      font, entries = rng.choice(("font:UI", "font:NONE", None)), [rng.choice((1, 5, 15, 16)) for _ in range(2)]
      arrow = {"image": image, "steps": steps, "delay": delay, **({"height": height} if height is not None else {})}
      rng.choice((
         lambda: session.edit("box palette", lambda: b.set_value(doc, key, "" if group == "window" else group, "palette",
                                                                 colors), key=key, group=group, colors=colors),
         lambda: session.edit("box frame image", lambda: b.set_value(doc, key, "frame", "image", image), key=key,
                              text=image),
         lambda: session.edit("box arrow", lambda: b.set_value(doc, key, "window", "arrow_image", arrow), key=key,
                              text=image, steps=steps, delay=delay, value=height),
         lambda: session.edit("box arrow gone", lambda: b.set_value(doc, key, "window", "arrow_image", None), key=key),
         lambda: session.edit("box colors", lambda: b.set_value(doc, key, "preview", "colors", colors or []), key=key,
                              colors=colors or []),
         lambda: session.edit("box frame entries", lambda: b.set_value(doc, key, "preview", "frame_entries", entries),
                              key=key, entries=entries),
         lambda: session.edit("box font", lambda: b.set_value(doc, key, "", "font", font), key=key, text=font),
         lambda: session.edit("box control font", lambda: b.set_control_font(doc, key, number, font), key=key,
                              value=number, text=font),
      ))()

   def style_step(self, rng: random.Random, session: Session, doc: Json, key: str) -> None:
      """!Adds, copies, renames or removes a style, or moves the old ones.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      @param key      the style
      """
      b, new, font = self.boxes, rng.choice(KEYS), rng.choice(("font:UI", None))
      rng.choice((
         lambda: session.edit("add box", lambda: b.add_style(doc, new, font) and None, key=new, text=font),
         lambda: session.edit("add box", lambda: b.add_style(doc, new, None, key) and None, key=new, like=key),
         lambda: session.edit("rename box", lambda: b.set_value(doc, key, "", "key", new), key=key, text=new),
         lambda: session.edit("remove box", lambda: b.remove_style(doc, key), key=key),
         lambda: session.edit("move old boxes", lambda: b.migrate(doc)),
      ))()

   def menu_step(self, rng: random.Random, session: Session, doc: Json, key: str) -> None:
      """!Changes a menu or its preview.
      @param rng      the random source
      @param session  the session
      @param doc      the manifest
      @param key      the style
      """
      m, way = self.menus, rng.random()
      if way < 0.15:
         has = rng.random() < 0.8
         session.edit("has menu", lambda: m.set_menu(doc, key, has), key=key, value=has)
      elif way < 0.6:
         field = rng.choice(m.menu_fields())
         value: Json = rng.choice((*NUMBERS, None, rng.randint(field.low, field.high), rng.randrange(20)))
         if field.kind == "word":
            value = rng.choice((*field.words, "other", None))
         elif field.kind == "keys":
            value = rng.choice((["B"], ["START", "B"], [], ["Q"], ["R", "A", "R"], None))
         elif field.kind == "sprite":
            value = rng.choice(("sprite:ARROW", "font:UI", None, ""))
         session.edit("menu setting", lambda: m.set_value(doc, key, field.name, value), key=key, name=field.name,
                      value=value)
      else:
         name = rng.choice(("kind", "columns", "option_width", "shown", "cursor", "cancel", "script", "script", "repeat",
                            "fit", "x", "y"))
         value = {"kind": rng.choice(m.KINDS), "cancel": rng.random() < 0.5, "fit": rng.random() < 0.6,
                  "script": rng.choice(SCRIPTS), "repeat": rng.choice(([40, 5], [0, 3], [2, 1], [5, 0]))}.get(
                     name, rng.choice((0, 1, 2, 3, 5, 9, 14)))
         value = rng.choice((value, value, value, value if name == "script" else None))   # Python can't leave it out
         session.edit("menu preview", lambda: m.set_preview(doc, key, name, value), key=key, name=name, value=value)


def canvas(made: Json) -> Json:
   """!A picture as the probe shows it.
   @param made  the canvas, or None
   @return its size and digest
   """
   if made is None:
      return None
   w, h, pixels = made.image()
   return [w, h, digest(pixels)]


def frames(made: Sequence[bytes], step: int) -> str:
   """!Every so many display frames and the last one.
   @param made  their pixels
   @param step  how many
   @return a digest
   """
   return digest(n for frame in [*made[::step], made[-1]] for n in frame)
