#!/usr/bin/env python3
"""!Drives the Assets page's Animation, Credits and Manifest tabs in both editors with the same steps on the same game
and compares every saved file after each step: sprites from pictures, the credits' pages, includes and text tables.

   CAPSULE_ENGINE=ENGINE python3 drive_asset_pages.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import json
import os
import shutil
import sys
from pathlib import Path
from typing import Any, Callable, Iterable

from drawn_pictures import write_bmp, write_png, write_ppm
from panel_steps import AnsweredWindow, Case, Steps, run_cases

## Between the paths of a native answer, and between the rows of a selection.
KEY_MARK = "\x1e"
## Display frames a new sprite's picture is shown for.
DURATION = 7


class AssetHands(AnsweredWindow):
   """!The Python editor's asset window."""

   def __init__(self, path: Path, opened: Callable[[Path], Any]) -> None:
      """!Opens it; the import's dialog takes its values from the answers too.
      @param path    the manifest
      @param opened  opens the window with it
      """
      from capsule_studio.core import imaging
      from capsule_studio.ui.editors.import_dialog import ImportDialog

      def fill(dialog: Any) -> bool:
         """!Fills the dialog in.
         @param dialog  the dialog
         @return True: it is accepted
         """
         given = self.next_answer()
         if "key" in given:
            dialog.key.setText(given["key"])
         if "size" in given:
            dialog.size_box.setCurrentText(given["size"])
         dialog.fit.setCurrentIndex(imaging.FIT_MODES.index(given["fit"]))
         dialog.transparency.setCurrentIndex(imaging.TRANSPARENCY_MODES.index(given["transparency"]))
         if "color" in given:
            dialog.color = tuple(bytes.fromhex(given["color"][1:]))
         dialog.duration.setValue(given["duration"])
         return True
      ImportDialog.exec = fill
      super().__init__(path, opened)

   def save(self) -> None:
      """!Saves the manifest and the tables.
      @return None
      """
      self.window.save_file()


def asset_window(path: Path) -> Any:
   """!The Python editor's Assets page.
   @param path  the asset manifest
   @return the window
   """
   from capsule_studio.ui.shell import EditorWindow
   return EditorWindow(None, str(path))


def game_of(folder: str) -> Callable[[Path], Path]:
   """!Makes games out of a folder of the engine's with an asset manifest.
   @param folder  the folder, from the engine's root
   @return what makes one and gives its asset manifest
   """
   def make(root: Path) -> Path:
      """!Copies the folder and adds a project.
      @param root  the game's folder
      @return its asset manifest
      """
      shutil.copytree(Path(os.environ["CAPSULE_ENGINE"]) / folder, root / "data")
      manifest = next(path for name in ("assets.json", "test_assets.json") if (path := root / "data" / name).exists())
      project = root / "reference" / "project.json"
      project.parent.mkdir()
      project.write_text(json.dumps({
         "schema": "capsule.project/1",
         "name": "Drive",
         "assets": f"data/{manifest.name}"
      }),
                         encoding="utf-8")
      return manifest
   return make


def pictures(s: Steps) -> None:
   """!Sprites out of pictures, and what is done with their steps.
   @param s  the steps
   @return None
   """
   s.show("animation")
   folder = s.pair.roots["native"].parent.parent / "pictures"
   folder.mkdir(exist_ok=True)
   write_png(folder / "red_man1.png", (255, 0, 0))
   write_png(folder / "red_man2.png", (0, 255, 0))
   write_png(folder / "red_man10.png", (255, 0, 255))
   write_bmp(folder / "violet.bmp")
   write_ppm(folder / "sky.ppm")
   (folder / "broken.png").write_bytes(b"no picture")

   def images(way: str, element: str, files: Iterable[str], **options: Any) -> None:
      """!Imports pictures.
      @param way      the Python button's text
      @param element  the native button
      @param files    the pictures
      @param options  what the dialog is filled in with; {} when it does not come
      @return None
      """
      paths = [str(folder / name) for name in files]
      # The native dialog starts with the values of the Python one.
      s.press(way, element, [paths, options] if options else [paths],
              [{"path": KEY_MARK.join(paths)}, options] if options else {"path": KEY_MARK.join(paths)})

   def select(*rows: int) -> None:
      """!Selects steps.
      @param rows  their places
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         table, flags = window.panel.table, window.core.QItemSelectionModel.SelectionFlag
         table.clearSelection()
         for row in rows:
            table.selectionModel().select(table.model().index(row, 0), flags.Select | flags.Rows)
      s.do(f"steps {rows}", python, {"on": "steps", "value": KEY_MARK.join(map(str, rows))})

   images("From images...", "from_images", ["red_man10.png", "red_man2.png", "red_man1.png"], key="sprite:RED MAN",
          size="16 x 16", fit="center", transparency="alpha", duration=DURATION)
   images("From images...", "from_images", ["violet.bmp"], key="sprite:VIOLET", size="32 x 32", fit="nearest",
          transparency="color", color="#ff00ff", duration=DURATION)
   images("From images...", "from_images", ["sky.ppm"], key="sprite:SKY", size="8 x 8", fit="smooth",
          transparency="corner", duration=1)
   images("From images...", "from_images", ["sky.ppm"], key="sprite:SKY", size="8 x 8", fit="center",
          transparency="corner", duration=1)
   images("From images...", "from_images", ["broken.png"])
   s.row("sprite_list", "sprites", "sprite:RED MAN", "sprite:RED MAN")
   select(0)
   images("Import images...",
          "import_images", ["sky.ppm", "violet.bmp"],
          fit="nearest",
          transparency="corner",
          duration=3)
   select(1)
   images("Replace image...", "replace_image", ["violet.bmp"], fit="smooth", transparency="color", color="#123456",
          duration=3)
   select(0, 2)
   s.press("Duplicate", "duplicate")
   select(1, 2)
   s.do("up", lambda w: w.panel.move_steps(-1), {"on": "up", "press": True})
   s.do("down", lambda w: w.panel.move_steps(1), {"on": "down", "press": True})
   s.do("duration", lambda w: w.panel.duration.setValue(12), {"on": "duration", "value": "12"})
   s.press("Apply", "apply_duration")
   s.cell("table", "steps", 0, 1, "9")
   s.cell("table", "steps", 0, 1, "0")
   s.cell("table", "steps", 1, 3, "both")
   select(3)
   s.press("remove", "remove")
   s.tick("stream", "stream", True)
   s.tick("has_steps", "has_steps", True)
   s.number("step_table.1", "step.1", 2)
   s.press("+", "add_animation")
   s.tick("loop", "loop", False)
   s.press("-", "remove_animation")
   s.pick("size_box", "size", "32 x 32")
   s.press("New...", "new", ["sprite:EMPTY", "16 x 32"], {"key": "sprite:EMPTY", "size": "16 x 32"})
   s.press("Rename...", "rename", ["sprite:NOBODY"], {"key": "sprite:NOBODY"})
   s.press("Delete", "delete")
   indexed = str(s.pair.roots["native"] / "data" / "images" / "flip_0.png")
   s.row("sprite_list", "sprites", "sprite:SKY", "sprite:SKY")
   s.press("Indexed sheet...", "sheet", [indexed], {"path": indexed})


def credits_pages(s: Steps) -> None:
   """!The credits.
   @param s  the steps
   @return None
   """
   s.show("credits")
   folder = s.pair.roots["native"].parent.parent / "texts"
   folder.mkdir(exist_ok=True)
   (folder / "credits.txt").write_text("DESIGN\nAda\nGrace\n\n\nART\nFrida Kahlo\n\nALONE\n", encoding="utf-8")
   (folder / "latin.txt").write_bytes("CAFÉ\n".encode("latin-1"))

   def typed(way: str, element: str, text: str) -> None:
      """!Types into a field that is taken over a moment later.
      @param way      the Python widget
      @param element  the native id
      @param text     the text
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         line = window.find(way)
         if hasattr(line, "setPlainText"):
            line.setPlainText(text)
         else:
            line.setText(text)
            line.textEdited.emit(text)
         window.panel.commit()
      s.do(f"{element} {text!r}", python, {"on": element, "value": text})
   s.press("Add page", "add")
   typed("heading", "heading", "STAFF")
   typed("names", "names", "Ada\nGrace\n\nLinus")
   s.press("Add page", "add")
   typed("names", "names", "")
   typed("heading", "heading", "A heading that is a good deal wider than the screen of the device")
   s.press("Up", "up")
   s.press("Up", "up")
   s.press("Down", "down")
   s.press("Import .txt...", "import", [str(folder / "credits.txt")], {"path": str(folder / "credits.txt")})
   s.press("Import .txt...", "import", [str(folder / "latin.txt")], {"path": str(folder / "latin.txt")})
   s.row("list", "pages", 1)
   s.press("Remove", "remove")
   s.press("Export .txt...", "export", [str(s.pair.roots["python"] / "out.txt")],
           {"path": str(s.pair.roots["native"] / "out.txt")})
   s.write("prefix", "prefix", "text:THANKS")
   s.press("Add page", "add")
   s.press("Remove", "remove")
   s.press("Remove", "remove")


def table_game(root: Path) -> Path:
   """!Makes a game with text tables and files to add.
   @param root  its folder
   @return its asset manifest
   """
   manifest = game_of("tests/data/field_options")(root)
   table = json.loads((manifest.parent / "text" / "fr.json").read_text(encoding="utf-8"))
   (manifest.parent / "text" / "de.json").write_text(json.dumps({
      **table, "language": "de"
   }, indent=2),
                                                     encoding="utf-8")
   (manifest.parent / "other.json").write_text(json.dumps({"schema": "capsule.assets/1", "id": "other", "assets": []}),
                                               encoding="utf-8")
   return manifest


def manifest_lists(s: Steps) -> None:
   """!Includes, text tables and languages.
   @param s  the steps
   @return None
   """
   s.show("manifest")

   def add(key: str, name: str) -> None:
      """!Adds a file.
      @param key   the list
      @param name  the file, from the manifest's folder
      @return None
      """
      s.do(f"add {name} to {key}", lambda w: w.panel.add_entry(key), {"on": f"{key}.add", "press": True},
           ([str(s.pair.roots["python"] / "data" / name)], {"path": str(s.pair.roots["native"] / "data" / name)}))

   def change(key: str, what: str, python: Callable[[Any], Any]) -> None:
      """!Changes the chosen entry.
      @param key     the list
      @param what    the native button
      @param python  the Python editor's part
      @return None
      """
      s.do(f"{key} {what}", python, {"on": f"{key}.{what}", "press": True})
   add("includes", "other.json")
   add("includes", "other.json")
   add("includes", "missing.json")
   add("includes", "assets.json")
   add("text_tables", "text/de.json")
   add("text_tables", "other.json")
   s.row("lists.text_tables", "text_tables.list", "text/de.json", "text/de.json")
   change("text_tables", "up", lambda w: w.panel.move_entry("text_tables", -1))
   change("text_tables", "up", lambda w: w.panel.move_entry("text_tables", -1))
   change("text_tables", "up", lambda w: w.panel.move_entry("text_tables", -1))
   change("text_tables", "down", lambda w: w.panel.move_entry("text_tables", 1))
   for language in ("fr", "de", "(not set)"):
      s.pick("language_boxes.language", "language", language)
   for language in ("en", "fr", "(not set)"):
      s.pick("language_boxes.fallback_language", "fallback_language", language)
   s.same_text("the languages", lambda w: w.panel.language_verdict.text(), "language_state")
   s.same_text("the tables", lambda w: w.panel.reached.text(), "reached")
   s.press("Check", "check")
   s.same_text("the check", lambda w: w.panel.result.text(), "result")
   change("text_tables", "remove", lambda w: w.panel.remove_entry("text_tables"))
   s.row("lists.includes", "includes.list", "other.json", "other.json")
   change("includes", "remove", lambda w: w.panel.remove_entry("includes"))


## The cases.
CASES: dict[str, Case] = {
   "pictures": (game_of("tests/data/assets"), "assets", asset_window, pictures),
   "credits": (game_of("tests/data/assets"), "assets", asset_window, credits_pages),
   "manifest": (table_game, "assets", asset_window, manifest_lists),
}


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES, AssetHands))
