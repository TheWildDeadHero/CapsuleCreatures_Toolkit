#!/usr/bin/env python3
"""!Drives the Battle page's Test save panel and the previews of its Record panel in both editors with the same steps
on the same game and compares what they show and every saved file after each step.

   CAPSULE_ENGINE=ENGINE python3 drive_battle_saves.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import os
import sys
from pathlib import Path
from typing import Any, Callable

from panel_driver import battle_window
from panel_steps import Case, Steps, run_cases

## The most slots of a pocket that are filled.
FILLED = 3
## The engine's test data whose records have computed roles.
PREVIEWED = ("battle_progress", "combine", "growth")


def field_game(root: Path) -> Path:
   """!Makes the engine's sample game with its scripts.
   @param root  its folder
   @return its battle manifest
   """
   from sample_data import make_field_game
   return make_field_game(root)


def sample_game(name: str) -> Callable[[Path], Path]:
   """!Makes games out of the engine's test data.
   @param name  the folder of the data
   @return what makes one in a folder and gives its battle manifest
   """
   def make(root: Path) -> Path:
      """!Makes one.
      @param root  the game's folder
      @return its battle manifest
      """
      from sample_data import make_game
      return make_game(root, Path(os.environ["CAPSULE_ENGINE"]) / "tests" / "data" / name)
   return make


def inputs(s: Steps, box: str, mark: str, run: str) -> None:
   """!Fills in a record in several ways and runs the preview each time.
   @param s     the steps
   @param box   the Python box
   @param mark  what its native ids start with
   @param run   the text of the button that runs it
   @return None
   """
   widgets = s.pair.python.find(box)

   def ran(name: str) -> None:
      """!Runs it and compares what it finds.
      @param name  what was filled in
      @return None
      """
      s.press(f"{box}.run", f"{mark}.run")
      s.same_rows(f"{mark} {name}", f"{box}.results", f"{mark}.results")
      s.same_text(f"{mark} {name}", lambda w: w.find(f"{box}.message").text(), f"{mark}.message")
   s.same_rows(f"{mark} roles", f"{box}.inputs.table", f"{mark}.values")
   ran("as it is")
   for species in (1, 2, 0):
      s.do(f"species {species}", lambda w: w.find(f"{box}.inputs.species").setCurrentIndex(species),
           lambda n: n.use(f"{mark}.species", value=n.element(f"{mark}.species")["keys"][species]))
      ran(f"species {species}")
   s.do("species 1", lambda w: w.find(f"{box}.inputs.species").setCurrentIndex(1),
        lambda n: n.use(f"{mark}.species", value=n.element(f"{mark}.species")["keys"][1]))
   for row, role in enumerate(widgets.inputs.roles):
      for text in ("7", "0x1f"):
         s.cell(f"{box}.inputs.table", f"{mark}.values", row, 1, text)
      ran(f"{role} 0x1f")
      for text in ("99999999", "-3", "many", ""):
         s.cell(f"{box}.inputs.table", f"{mark}.values", row, 1, text)
         ran(f"{role} {text!r}")
   for more in ("seed=12345", "level=5 seed=0x10", "seed", "nothing=1", "level=x", ""):
      s.do(f"more {more}", lambda w: w.find(f"{box}.inputs.more").setText(more), {"on": f"{mark}.more", "value": more})
      ran(f"more {more}")


def previews(s: Steps) -> None:
   """!What a record reads as, and what a transfer makes of it.
   @param s  the steps
   @return None
   """
   s.show("record")
   inputs(s, "derived_box", "derived", "Run")
   inputs(s, "import_box", "import", "Import")
   own = s.pair.python.window.project.battle.path.name
   data = s.pair.python.window.project.battle.path.parent.relative_to(s.pair.roots["python"].resolve())
   for sender in (f"{data}/{own}", "missing.json"):
      first, second = (str(root.resolve() / sender) for root in s.pair.roots.values())
      s.do(f"sender {sender}", lambda w: w.find("import_box.sender").setText(first), {
         "on": "import.sender",
         "value": second
      })
      s.press("import_box.run", "import.run")
      s.same_rows("sender", "import_box.results", "import.results")
      s.same_text("sender", lambda w: w.find("import_box.message").text(), "import.message")


def test_save(s: Steps) -> None:
   """!Test saves: the bag, the boxes, the step counters, the nursery and the game's block.
   @param s  the steps
   @return None
   """
   s.show("test_save")
   s.press("New...", "new", ["first"], {"name": "first"})
   s.press("New...", "new", ["first"], {"name": "first"})
   s.press("New...", "new", [" a name "], {"name": " a name "})
   s.pick("saves", "saves", "first")

   def bag() -> None:
      """!Puts things into every pocket and takes some.
      @return None
      """
      panel = s.pair.python.panel
      for pocket in [panel.pockets.itemText(i) for i in range(panel.pockets.count())]:
         s.pick("pockets", "bag.pocket", pocket)
         items = [panel.item_choice.itemText(i) for i in range(min(panel.item_choice.count(), FILLED))]
         for item in items:
            s.do(f"item {item}", lambda w: w.panel.item_choice.setCurrentText(item), {"on": "bag.item", "value": item})
            s.number("count", "bag.count", 2)
            s.press("Put", "bag.put")
         s.number("count", "bag.count", panel.count.maximum())
         s.press("Put", "bag.put")
         s.same_rows(f"{pocket}", "table", "bag.slots")
         if items:
            s.row("table", "bag.slots", 0)
            s.number("count", "bag.count", 1)
            s.press("Take", "bag.take")
         s.same_text("the pocket", lambda w: w.panel.pocket_info.text(), "bag.info")
      s.same_text("the verdict", lambda w: w.panel.problems.text(), "problems")
   bag()

   def species(way: str, element: str, place: int) -> None:
      """!Chooses a species.
      @param way      the Python widget
      @param element  the native id
      @param place    its place
      @return None
      """
      name = s.pair.python.find(way).itemText(place)
      s.do(f"{element} {name}", lambda w: w.find(way).setCurrentText(name), {"on": element, "value": name})
   for place in range(3):
      species("species_choice", "box.species", place)
      s.number("level", "box.level", 5 + place)
      s.press("Box", "box.put")
   s.do("second box", lambda w: (w.panel.current.setCurrentIndex(1), w.panel.set_current_box(1)),
        {"on": "box.current", "value": "1"})
   s.press("Box", "box.put")
   s.same_rows("the boxes", "boxed", "box.creatures")
   s.row("boxed", "box.creatures", 1)
   s.number("box_hatch", "box.hatch", 12)
   s.press("Egg", "box.egg")
   s.row("boxed", "box.creatures", 1)
   s.press("Not egg", "box.not_egg")
   s.row("boxed", "box.creatures", 0)
   s.press("Unbox", "box.take")
   s.same_rows("the boxes", "boxed", "box.creatures")

   for row in range(s.pair.python.panel.steps.rowCount()):
      s.row("steps", "step.counters", row)
      s.number("step_count", "step.count", 3)
      s.press("Set", "step.set")
   s.same_rows("the counters", "steps", "step.counters")

   for slot in range(2):
      s.row("held", "nursery.held", slot)
      species("held_species", "nursery.species", slot)
      s.number("held_level", "nursery.level", 7)
      s.number("held_gained", "nursery.gained", 100 * slot)
      s.press("Leave", "nursery.leave")
   s.same_rows("the nursery", "held", "nursery.held")
   s.do("result", lambda w: w.choose(w.panel.result_species, w.panel.result_species.itemText(1)),
        lambda n: n.use("nursery.result", value=n.element("nursery.result")["keys"][1]))
   s.tick("result_egg", "nursery.is_egg", True)
   s.number("result_hatch", "nursery.hatch", 9)
   s.tick("result_egg", "nursery.is_egg", False)
   s.do("no result", lambda w: w.choose(w.panel.result_species, w.panel.result_species.itemText(0)),
        lambda n: n.use("nursery.result", value=n.element("nursery.result")["keys"][0]))
   s.row("held", "nursery.held", 0)
   s.press("Take back", "nursery.take")

   def block(version: int, size: int, digits: str) -> None:
      """!Writes the game's own data.
      @param version  its version
      @param size     its bytes
      @param digits   the bytes
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         window.panel.game_version.setValue(version)
         window.panel.game_size.setValue(size)
         window.panel.game_hex.setPlainText(digits)
         window.panel.set_game_from_form()

      def native(window: Any) -> None:
         """!The native editor's part.
         @param window  the window
         @return None
         """
         window.use("game.version", value=str(version))
         window.use("game.size", value=str(size))
         window.use("game.digits", value=digits)
         window.use("game.apply", press=True)
      s.do(f"block {version} {size} {digits}", python, native)
      s.same_text("the block", lambda w: w.panel.game_info.text(), "game.info")
   block(3, 8, "01 02 ff")
   block(3, 2, "01 02 ff")
   block(3, 4, "0102zz")
   block(1, 300, "")
   image = "exported.sav"
   s.press("Export...", "export", [str(s.pair.roots["python"] / image)], {"path": str(s.pair.roots["native"] / image)})
   s.do("no block", lambda w: w.press("Remove"), {"on": "game.remove", "press": True})
   s.press("From a save file...", "game.file", [str(s.pair.roots["python"] / image)],
           {"path": str(s.pair.roots["native"] / image)})
   s.press("From a save file...", "game.file", [str(s.pair.roots["python"] / "battle" / "battle.json")],
           {"path": str(s.pair.roots["native"] / "battle" / "battle.json")})
   s.same_text("the shapes", lambda w: w.panel.shapes.text(), "shapes.text")
   s.press("Record shapes", "shapes.record")
   s.same_text("the shapes", lambda w: w.panel.shapes.text(), "shapes.text")
   s.undoes = False


## The cases.
CASES: dict[str, Case] = {
   "previews": (field_game, "battle", battle_window, previews),
   **{f"previews_{name}": (sample_game(name), "battle", battle_window, previews) for name in PREVIEWED},
   "test_save": (field_game, "battle", battle_window, test_save),
}


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES))
