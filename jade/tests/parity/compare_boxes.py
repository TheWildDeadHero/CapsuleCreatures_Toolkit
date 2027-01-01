"""!Compares text boxes and menus: their settings, edits, checks and pictures, typed texts and menus run by keys."""
from __future__ import annotations

import copy
import hashlib
import shutil
import sys
import tempfile
from collections.abc import Callable, Iterable
from pathlib import Path
from typing import Any

import asset_samples
import edit_run
import parity

## A parsed JSON value.
Json = Any
## Steps in a run of edits.
STEPS = 25
## Texts typed and menus run in a round.
TYPED, MENUS = 40, 40
## The fonts of the made folder.
FONTS = {"font:UI": "ui.font.json", "font:MENU": "menu.font.json", "font:DEEP": "deep.font.json"}
## The styles of the made folder.
KEYS = ("text_box:UI_COLUMN", "text_box:UI_LIST", "text_box:SANDBOX_COLUMN", "text_box:SANDBOX_GRID", "text_box:NEW",
        "text_box:SANDBOX_LIST")
## Every n-th frame of a menu is drawn.
DRAWN_FRAMES = 7
## Most frames of a typed text.
MOST_FRAMES = 700


def digest(canvas: Any) -> str | None:
   """!@return a canvas of the Python editor as its size and a hash of its pixels, None for none"""
   return None if canvas is None else edit_run.digest(canvas.image())


def hashes(frames: Iterable[bytes]) -> list[str]:
   """!@return a hash of each frame"""
   return [hashlib.md5(f).hexdigest() for f in frames]


def make_folder(engine: Path, folder: Path) -> Path:
   """!Makes a manifest of the engine's text boxes and menus.
   @param engine  engine checkout
   @param folder  where
   @return the manifest
   """
   import json
   assets = []
   for source, font in ((engine / "tests/data/ui", "font:UI"), (engine / "apps/sandbox_menu/data", "font:MENU")):
      folder.mkdir(parents=True, exist_ok=True)
      for file in source.iterdir():
         if file.name != "assets.json":
            shutil.copy(file, folder / file.name)
      for asset in json.loads((source / "assets.json").read_text(encoding="utf-8"))["assets"]:
         if asset["kind"] == "text_box":
            assets.append(dict(asset, font=font))
   asset_samples.write(folder / "deep.font.json", asset_samples.font(12, "deep"))
   asset_samples.write_indexed(folder / "tall.png", 8, 24)
   asset_samples.write_indexed(folder / "nine.png", 24, 24)
   assets += [{"key": key, "kind": "font", "font": file} for key, file in FONTS.items()]
   old = {"name": "my box", "font": "font:UI", "window": {"x": 2, "arrow": 255, "typing": 1, "font_count": 1, "bg": 9},
          "frame": {"pad_left": 2}, "preview": {"frame_entries": [1, 2]}}
   path = folder / "assets.json"
   asset_samples.write(path, {"schema": "capsule.assets/1", "id": "boxes", "assets": assets,
                              "editor": {"text_boxes": [old, {"name": "my box"}, {"name": "??"}]}})
   return path


def font_of(folder: Path, key: str | None) -> Json:
   """!@return a compiled font of the made folder, or None"""
   from capsule_studio.core import codepage
   import font_compiler
   return font_compiler.compile_proportional(folder / FONTS[key], codepage.default_page()) if key in FONTS else None


def operations() -> dict[str, edit_run.Operation]:
   """!@return the Python editor's operations on text box styles"""
   from capsule_studio.core import menu_styles, text_boxes as b

   def look(doc: Any, key: str) -> Json:
      style = b.find(doc, key)
      numbers = {k: v for k, v in menu_styles.numbers(style).items() if k != "arrow_sprite"}
      box = b.fit_box(style, None)
      return [b.check(style, None, b.font_keys(doc), doc.base_dir),
              b.check(style, font_of(doc.base_dir, style.get("font")), None, doc.base_dir),
              digest(b.preview(style, None, None, 0, doc.base_dir)), digest(b.arrow_strip(style, doc.base_dir)),
              [box["width"], box["lines"]], b.storage(style).text(), numbers]

   return {
      "add": lambda d, k, font, like: b.add_style(d, k, font, like)["key"], "remove": b.remove_style,
      "key": lambda d, k, v: b.set_value(d, k, "", "key", v), "font": lambda d, k, v: b.set_value(d, k, "", "font", v),
      "value": b.set_value, "palette": lambda d, k, v: b.set_value(d, k, "", "palette", v),
      "frame_palette": lambda d, k, v: b.set_value(d, k, "frame", "palette", v),
      "frame_image": lambda d, k, v: b.set_value(d, k, "frame", "image", v),
      "arrow": lambda d, k, v: b.set_value(d, k, "window", "arrow_image", v), "control_font": b.set_control_font,
      "colors": lambda d, k, v: b.set_value(d, k, "preview", "colors", v),
      "entries": lambda d, k, v: b.set_value(d, k, "preview", "frame_entries", v), "move_old": b.migrate,
      "menu": menu_styles.set_menu, "menu_value": menu_styles.set_value, "menu_preview": menu_styles.set_preview,
      "look": look}


def step(both: parity.Both) -> list[Json]:
   """!A random edit.
   @param both  both sides (its random numbers)
   @return the operation and its arguments
   """
   from capsule_studio.core import menu_styles, text_boxes
   r = both.random
   key = r.choice(KEYS)
   setting, menu = r.choice(text_boxes.config_fields()), r.choice(menu_styles.menu_fields())
   value = r.choice((None, 0, 1, 3, setting.high, setting.high + 1, *setting.words, "x",
                     *([] if setting.words else [2, 5])))
   menu_value = r.choice((None, 0, 1, 8, menu.high + 1, *(menu.words or ()), ["A", "L", "A"], ["Q"], "sprite:X",
                          "door:X"))
   colors = r.choice((None, ["#ff0000", "00ff00"], ["#112233"] * 15, ["#112233"] * 17, [], ["red"]))
   arrow = r.choice((None, {"image": "tall.png"},
                     {"image": "tall.png", "height": 8, "steps": [0, 8, 16, 20], "delay": 3},
                     {"image": "./arrow.png", "steps": [0]}, {"image": "nine.png"}, {"image": ""}, {"pic": 1, "a": 2}))
   shown = r.choice((["kind", r.choice(("grid", "list", "x"))], ["columns", 3], ["items", ["A", "B"]], ["items", [1]],
                     ["repeat", [3, 1]], ["repeat", [3]], ["script", "down*9 wait 3 a"], ["script", "q"], ["fit", True],
                     ["x", 4], ["y", -1], ["cancel", False], ["cancel", 1], ["z", 1], ["fit", None]))
   return r.choice((
      ["add", r.choice(("NEW", "text_box:new", " ", "UI_LIST")), r.choice((None, "font:UI")),
       r.choice((None, KEYS[0], "x"))],
      ["remove", KEYS[4]], ["key", key, r.choice(("NEW", key, "", "text_box:UI LIST"))],
      ["font", key, r.choice(("font:DEEP", "font:UI", "font:NONE", None))],
      *[["value", key, setting.group, setting.name, value]] * 3, ["value", key, "window", "colour", 1],
      ["palette", key, colors], ["frame_palette", key, colors],
      ["frame_image", key, r.choice((None, "nine.png", ".//nine.png", "tall.png", "none.png", "/x.png", "C:\\x.png",
                                     "a\\b.png"))],
      ["arrow", key, arrow], ["arrow", key, arrow],
      ["control_font", key, r.choice((0, 12, 3, 254, 255)), r.choice((None, "font:UI", "font:NONE"))],
      ["colors", key, colors or []], ["entries", key, r.choice(([1, 2], [1], [0, 16], [15, 0]))], ["move_old"],
      ["menu", key, r.random() < 0.7], *[["menu_value", key, menu.name, menu_value]] * 2, ["menu_value", key, "colour",
                                                                                           1],
      ["menu_preview", key, *shown], ["look", key], ["look", key], ["look", key]))


def random_codes(both: parity.Both, length: int) -> list[int]:
   """!A random text with controls, waits and placeholders.
   @param both    both sides (its random numbers)
   @param length  its codes, about
   @return the codes
   """
   r = both.random
   codes: list[int] = []
   while len(codes) < length:
      codes += r.choice(([r.randint(0x41, 0x7A)], [r.randint(0x41, 0x7A)] * 3, [r.randint(0x20, 0x3F)], [0xFE], [0xFA],
                         [0xFB], [0xFD, r.choice((0x80, 0x81, 1))], [0xFC, r.randint(1, 0x1C), r.randint(0, 20)],
                         [0xFC, r.randint(0, 0x20), *(r.randint(0, 9) for _ in range(3))], [0xFC, 0x19],
                         [0xFC, 8, r.randint(0, 5)]))
   if r.random() < 0.1:
      codes += [0xFC, 4, 1]   # cut short by the end
   return codes + [0xFF]


def random_style(both: parity.Both, styles: list[Json]) -> Json:
   """!A style with some settings changed.
   @param both    both sides (its random numbers)
   @param styles  the styles to start from
   @return the style
   """
   r = both.random
   style = copy.deepcopy(r.choice(styles))
   style["font"] = r.choice(("font:MENU", "font:DEEP", "font:UI"))
   window = style["window"]
   window.update({"width": r.choice((4, 12, 20)), "height": r.choice((2, 4)), "lines": r.randint(1, 3),
                  "frames_per_char": r.choice((0, 1, 1, 2, 4)), "typing": r.choice(("interval", "counter")),
                  "char_delay": r.choice((0, 1, 3)), "speedup": r.choice(("rest", "per_frame", "none")),
                  "lead_frames": r.choice((0, 0, 3)), "scroll_speed": r.choice((0, 1, 3)), "left": r.choice((0, 2)),
                  "background": r.choice((0, 1, 4))})
   for name, value in (("arrow", r.choice((None, 0x3E, 0x41))),
                       ("arrow_image", r.choice((None, None, {"image": "tall.png", "height": 8, "steps": [0, 8, 16, 20],
                                                              "delay": 3})))):
      window.pop(name, None)
      if value is not None:
         window[name] = value
   style["fonts"] = {"0": "font:DEEP", "3": "font:UI"}
   return style


def compare_typing(both: parity.Both, folder: Path, styles: list[Json]) -> None:
   """!Types random texts.
   @param both    both sides
   @param folder  the made folder
   @param styles  its styles
   @return None
   """
   from capsule_studio.core import text_boxes, text_window
   placeholders = {0x80: [0x41, 0x42, 0x43], 0x81: random_codes(both, 4)}
   for _ in range(both.rounds * TYPED):
      style, codes = random_style(both, styles), random_codes(both, both.random.randint(1, 40))
      keys, sound = both.random.choice(text_window.KEY_POLICIES), both.random.choice((0, 7))

      def run() -> Json:
         font = font_of(folder, style["font"])
         fonts = {n: font_of(folder, k) for n, k in text_boxes.control_fonts(style).items()}
         made = text_window.run(text_boxes.settings(style, folder), font, codes, keys, fonts, placeholders, MOST_FRAMES,
                                sound)
         return {"size": made.size, "frames": hashes(made.frames), "waits": made.waits, "presses": made.presses,
                 "done": made.done, "drawn": made.typed, "sounds": made.sounds, "text": text_boxes.describe_run(made),
                 "width": text_window.line_width(font, codes),
                 "shown": [digest(text_boxes.preview(style, None, None, 0, folder, None, f, made))
                           for f in text_boxes.wait_frames(made)]}
      both.check("boxes.type", run, style=style, folder=str(folder), codes=codes, keys=keys, sound=sound,
                 most=MOST_FRAMES,
                 placeholders={str(k): v for k, v in placeholders.items()})


def compare_menus(both: parity.Both, folder: Path, styles: list[Json]) -> None:
   """!Runs random menus with random keys.
   @param both    both sides
   @param folder  the made folder
   @param styles  its styles
   @return None
   """
   from capsule_studio.core import menu_styles, text_boxes
   r = both.random
   for _ in range(both.rounds * MENUS):
      style = random_style(both, [s for s in styles if "menu" in s])
      style["window"]["frames_per_char"] = 0
      style["menu"].update({"wrap": r.choice(("never", "always", "above")), "wrap_above": 3, "top": r.randint(0, 3),
                            "order": r.choice(("one_action", "every_key")), "row_height": r.choice((4, 12)),
                            "move_keys": r.choice(("pressed", "repeated")), "input_delay": r.choice((0, 2)),
                            "move_sound": r.choice(("when_moved", "always")), "sound_open": r.choice((0, 7)),
                            "cancel_keys": r.choice((["B"], ["B", "START"], []))})
      if r.random() < 0.7:
         style["menu"].update({"arrow_sprite": "sprite:X", "arrow_amplitude": 5, "arrow_speed": r.choice((8, 33))})
      words = ("up", "down", "down", "left", "right", "a", "b", "start", "down*30", "up*12", "wait 3", "up+down",
               "select")
      preview = {"kind": r.choice(menu_styles.KINDS), "columns": r.randint(1, 4), "shown": r.randint(0, 6),
                 "cursor": r.choice((0, 0, 1, 9)), "cancel": r.random() < 0.6, "repeat": r.choice(([40, 5], [4, 2],
                                                                                                   [0, 0])),
                 "script": " ".join(r.choice(words[:-1]) for _ in range(r.randint(0, 14)))}
      for name, value in (("fit", r.choice((None, True, False))), ("x", r.choice((None, 3))),
                          ("option_width", r.choice((None, 24)))):
         if value is not None:
            preview[name] = value
      style["editor"] = {"menu_preview": preview}
      items = [random_codes(both, r.randint(1, 5)) if r.random() < 0.3 else [0x41 + n, 0x62, 0xFF]
               for n in range(r.randint(0, 9))]

      def run() -> Json:
         made = menu_styles.run(style, font_of(folder, style["font"]), items, base=folder)
         return {"size": made.size, "frames": hashes(made.frames), "cursors": made.cursors, "scrolls": made.scrolls,
                 "text": menu_styles.describe(made), "arrows": [[a.up, a.down, a.up_dy, a.down_dy]
                                                                for a in made.arrows],
                 "answer": made.answer, "style": made.style,
                 "shown": [digest(menu_styles.preview(made, f, folder))
                           for f in range(0, len(made.frames), DRAWN_FRAMES)]}
      both.check("boxes.menu", run, style=style, folder=str(folder), items=items)
   for script in ("", "a", "A,b", "down*3 wait 2", "wait", "wait x", "a*x", "a*", "a+b*2", "a+", "q", "*3", "wait 0"):
      both.check("boxes.keys", lambda: menu_styles.parse_script(script), script=script)


def compare(both: parity.Both) -> None:
   """!Runs every comparison.
   @param both  both sides
   @return None
   """
   from capsule_studio.core import menu_styles, text_boxes
   both.check("boxes.settings", lambda: [
      [[f.group, f.name, f.default, f.low, f.high, f.words, f.doc or None] for f in text_boxes.config_fields()],
      [[f.name, f.kind.capitalize(), f.low, f.high, f.words, f.default, f.doc or None]
       for f in menu_styles.menu_fields()]])
   with tempfile.TemporaryDirectory() as made:
      path = make_folder(both.engine, Path(made).resolve() / "game")
      from capsule_studio.core.document import Document
      styles = text_boxes.styles(Document.open(path, "capsule.assets/1"))
      ours: dict[str, Callable[..., Json]] = operations()
      for _ in range(both.rounds * 8):
         steps = [step(both) for _ in range(STEPS)] + [["look", k] for k in KEYS]
         edit_run.check(both, "boxes.edits", path.parent, path.name, "capsule.assets/1", steps, ours)
      compare_typing(both, path.parent, styles)
      compare_menus(both, path.parent, styles)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
