#!/usr/bin/env python3
"""!Drives the World page's tabs about rules, regions, encounters and places in both editors with the same steps on the
same game and compares every saved file after each step.

   CAPSULE_ENGINE=ENGINE python3 drive_world_rules.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import sys
from typing import Any

from panel_steps import Case, Steps, run_cases
from world_games import INTERACTIONS, SANDBOX, TEST_MAPS, world_window

## The lists of names on the Map fields tab, in their order.
OBJECT_KINDS, MAP_TAGS, MAP_KINDS = range(3)


def levels(s: Steps) -> None:
   """!Map levels.
   @param s  the steps
   @return None
   """
   s.show("levels")
   s.cell("table", "levels", 15, 1, "overpass")
   s.cell("table", "levels", 3, 2, "overpass, 4")
   s.cell("table", "levels", 1, 1, "overpass")
   s.cell("table", "levels", 2, 4, "keep")
   s.cell("table", "levels", 4, 5, "0")


def modes(s: Steps) -> None:
   """!Movement modes.
   @param s  the steps
   @return None
   """
   s.show("movement_modes")
   s.press("Add...", "add", ["bike"], {"name": "bike"})
   s.pick("speed.walk", "walk", "2")
   s.pick("speed.run", "run", "4")
   s.number("turn_frames", "turn_frames", 4)
   s.tick("bumps", "bumps", True)
   s.tick("keeps_moving", "keeps_moving", True)
   s.tick("dismount", "dismount", True)
   s.tick("can_run", "can_run", False)
   s.tick("every", "every", False)
   s.check_row("passable", "passable", 1, True)
   s.press("Up", "up")
   s.press("Rename...", "rename", [" cycle "], {"name": " cycle "})
   s.number("first_animation", "first_animation", 1)
   s.number("turn_frames", "turn_frames", 0)
   s.row("modes", "modes", 2)
   s.press("Remove", "remove")


def behaviors(s: Steps) -> None:
   """!Behaviors.
   @param s  the steps
   @return None
   """
   s.show("behaviors")
   s.row("list", "behaviors", 5)
   s.tick("walls.down", "wall:down", True)
   s.row("list", "behaviors", 1)
   s.tick("every", "every", True)
   s.tick("every", "every", False)
   s.row("list", "behaviors", 2)
   s.pick("kind", "kind", "push")
   s.pick("direction", "direction", "left")
   s.press("Add...", "add", [" mud "], {"name": " mud "})
   s.tick("solid", "solid", True)
   s.tick("every", "every", False)
   s.check_row("passable", "passable", 0, True)
   s.pick("kind", "kind", "ledge")


def field(s: Steps) -> None:
   """!Map fields: darkness, names, fades and flights.
   @param s  the steps
   @return None
   """
   s.show("map_field")
   names = list(s.pair.python.panel.name_lists)

   def name(which: int, what: str, kind: str, text: str, row: int | None = None) -> None:
      """!Adds, renames or removes a name.
      @param which  the list
      @param what   add_name, rename_name or remove_name
      @param kind   what the Python editor calls such a name
      @param text   the new name
      @param row    the row it is done to
      @return None
      """
      if row is not None:
         s.row(f"name_lists.{names[which]}", f"names:{which}", row)
      arguments = (names[which],) if what == "remove_name" else (names[which], None, kind)
      answer = ((), None) if what == "remove_name" else ([text], {"name": text})
      s.do(f"{what} {text}", lambda w: getattr(w.panel, what)(*arguments), {
         "on": f"{what}:{which}",
         "press": True
      }, answer)

   s.pick("map_choice", "map", "cave")
   s.press("Add level", "add_level")
   s.cell("levels", "levels", 4, 2, "12")
   s.cell("levels", "levels", 0, 1, "70")
   s.cell("levels", "levels", 0, 1, "x")
   s.number("darkness", "darkness", 5)
   s.press("Remove darkest", "remove_level")
   s.number("darkness", "darkness", 1)
   s.press("Remove darkest", "remove_level")
   s.tick("escape", "escape", True)
   s.check_row("tags", "tags", 0, False)
   name(OBJECT_KINDS, "add_name", "object kind", "boulder")
   name(OBJECT_KINDS, "rename_name", "object kind", "shrub", 0)
   name(OBJECT_KINDS, "remove_name", "object kind", "", 0)
   name(OBJECT_KINDS, "remove_name", "object kind", "", 1)
   name(MAP_TAGS, "add_name", "map tag", "wet")
   s.check_row("tags", "tags", 1, True)
   name(MAP_KINDS, "add_name", "map kind", "town")
   name(MAP_KINDS, "add_name", "map kind", "cavern")
   s.pick("map_kind", "map_kind", "cavern")
   s.press("add_rule", "add_rule")
   s.press("add_rule", "add_rule")
   s.cell("rules", "rules", 1, 0, "cavern")
   s.cell("rules", "rules", 1, 3, "black")
   s.cell("rules", "rules", 0, 1, "town")
   s.row("rules", "rules", 1)
   s.press("Up", "rule_up")
   name(MAP_KINDS, "rename_name", "map kind", "grotto", 1)
   s.row("rules", "rules", 0)
   s.press("Down", "rule_down")
   s.press("add_rule", "add_rule")
   s.row("rules", "rules", 2)   # the Python editor says that it selects it, and does not
   s.press("remove_rule", "remove_rule")
   s.press("add_flight", "new_flight", [" pond "], {"name": " pond "})
   s.row("flights", "flights", 3)
   s.write("flight_label", "flight:label", "Pond")
   s.number("flight_x", "flight:x", 2)
   s.number("flight_y", "flight:y", 3)
   s.pick("flight_map", "flight:map", "meadow")
   s.pick("flight_facing", "flight:facing", "left")
   s.row("flights", "flights", 0)
   s.press("remove_flight", "remove_flight")


def doors(s: Steps) -> None:
   """!Doors and the order of drawing.
   @param s  the steps
   @return None
   """
   s.show("doors_draw_order")
   s.pick("tileset", "tileset", "outdoor")
   s.pick("metatile", "metatile", "flowers")
   s.pick("door", "door", "door:HUT")
   s.press("Add", "add")
   s.pick("metatile", "metatile", "grass")
   s.press("Apply", "apply")
   s.pick("tileset", "tileset", "*")
   s.press("Add", "add")
   s.row("bindings", "bindings", 0)
   s.press("Remove", "remove")
   s.number("fields.bias", "field:bias", 4)
   s.number("fields.rows", "field:rows", 12)
   s.pick("fields.row_pixels", "field:row_pixels", "8")
   s.pick("fields.wrap", "field:wrap", "128")
   s.number("bases.3", "base:3", 100)
   s.number("fields.add", "field:add", 2)
   s.same_text("verdict", lambda w: w.panel.verdict.text(), "verdict")


def interactions(s: Steps) -> None:
   """!What cells do when they are used.
   @param s  the steps
   @return None
   """
   s.show("interactions")
   s.row("table", "rules", 1)
   s.pick("behavior", "behavior", "shelf")
   s.pick("script", "script", "read")
   s.pick("facing", "facing", "left")
   s.do("same level", lambda w: w.panel.same_level.setChecked(True), {"on": "same_level", "value": "true"})
   s.press("Add", "add")
   s.press("Up", "up")
   s.pick("facing", "facing", "(any)")
   s.pick("vehicle", "vehicle", "swim")
   s.pick("flag", "flag", "climb")
   s.press("Apply", "apply")
   s.pick("script", "script", "no_such")
   s.press("Apply", "apply")
   s.do("undo", lambda w: w.undo(), lambda n: n.send(undo=1))
   s.row("table", "rules", 5)
   s.press("Down", "down")
   s.press("Remove", "remove")
   s.pick("script", "script", "")
   s.press("Add", "add")


def regions(s: Steps) -> None:
   """!Worlds, regions and their rules.
   @param s  the steps
   @return None
   """
   s.show("regions")

   def choose(kind: str, name: str) -> None:
      """!Selects something in the tree.
      @param kind  map, subregion, ...
      @param name  its name
      @return None
      """
      s.do(f"choose {kind} {name}", lambda w: w.panel.choose(kind, name), lambda n: n.use(
         "tree", value=next(r["key"] for r in n.element("tree")["rows"]
                            if r["key"].startswith(kind) and r["key"].endswith(f"\x1f{name}"))))

   def rule(key: str, text: str | None) -> None:
      """!Sets or clears a rule.
      @param key   the rule
      @param text  its value, or None
      @return None
      """
      keys = [s.pair.python.panel.table.item(r, 1).text() for r in range(s.pair.python.panel.table.rowCount())]
      s.row("table", "rules", keys.index(key), key)
      if text is None:
         s.press("clear_rule", "clear_rule")
         return
      s.do(f"value {text}", lambda w: w.panel.value.setText(text), {"on": "value", "value": text})
      s.press("set_rule", "set_rule")

   def label(text: str) -> None:
      """!Names the node.
      @param text  the name
      @return None
      """
      s.do(f"label {text}", lambda w: w.panel.label_field.setText(text), {"on": "label", "value": text})
      s.press("Set name", "set_label")

   s.press("Add world", "add_world", ["far"], {"name": "far"})
   s.press("Add region", "add_region", ["coast"], {"name": "coast"})
   s.press("Add subregion", "add_subregion", ["beach"], {"name": "beach"})
   choose("map", "hut")
   s.pick("target", "target", "beach")
   s.press("Move", "move")
   choose("subregion", "beach")
   rule("darkness", "2")
   rule("tags", '["dark"]')
   rule("can_run", "false")
   rule("kind", "cave")
   rule("kind", None)
   rule("can_run", None)
   label("Showy")
   choose("region", "coast")
   label("Coast")
   s.press("Rename...", "rename", ["shore"], {"name": "shore"})
   s.press("Remove", "remove")
   s.tick("duplicates", "duplicates", True)
   choose("map", "cave")
   for key, text in (("transition", "white"), ("flight_menu", '"region"')):
      s.row("map_table", "map_rules", key, key)
      s.do(f"map value {text}", lambda w: w.panel.map_value.setText(text), {"on": "map_value", "value": text})
      s.press("set_map_rule", "set_map_rule")
   s.undoes = False


def encounters(s: Steps) -> None:
   """!Tables of encounters, shared ones, methods and conditions.
   @param s  the steps
   @return None
   """
   s.show("encounters")

   def file(start: str, key: str) -> None:
      """!Chooses a file.
      @param start  what its row starts with
      @param key    the native row
      @return None
      """
      rows = s.pair.python.panel.files
      s.row("files", "files", next(i for i in range(rows.count()) if rows.item(i).text().startswith(start)), key)

   def name(what: str, kind: str, row: int | None, text: str = "", arguments: tuple[Any, ...] = ()) -> None:
      """!Changes the methods or the conditions.
      @param what       add, rename or remove
      @param kind       method or condition
      @param row        the row it is done to
      @param text       the new name
      @param arguments  more answers in the Python editor
      @return None
      """
      if row is not None:
         s.row(f"{kind}_list", f"{kind}s", row)

      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         panel = window.panel
         if what == "add":
            getattr(panel, f"add_{kind}")()
         else:
            getattr(panel, what)(kind, getattr(panel, f"{kind}_list"))
      fields = {"name": text, **({"trigger": "script"} if arguments else {})}
      s.do(f"{what} {kind} {text}", python, {"on": f"{what}_{kind}", "press": True},
           ([text, *arguments], fields) if text else ((), None))

   file("cave", "cave")
   s.press("Add table", "add_table")
   s.pick("method", "method", "swim")
   s.write("label_edit", "label", "Deep")
   s.write("rate", "rate", "1/8")
   s.number("slot", "slot", 3)
   s.press("Add entry", "add_entry")
   s.press("Add entry", "add_entry")
   for row, column, text in ((0, 1, "7-9"), (0, 2, "30"), (0, 3, "night"), (1, 5, "night x2"), (1, 1, "a")):
      s.cell("entry_list", "entries", row, column, text)
   s.cell("entry_list", "entries", 1, 0, s.pair.python.panel.entry_list.cellWidget(1, 0).itemText(3))
   s.row("entry_list", "entries", 1)
   s.press("Up", "entry_up")
   s.press("Add table", "add_table")
   s.press("Use shared...", "link_shared", ["meadow_grass"], {"name": "meadow_grass"})
   s.press("Copy shared here", "unlink_shared")
   s.write("rate", "rate", "")
   file("Shared", "\x00shared")
   s.press("Add shared table", "add_shared", ["deep"], {"name": "deep"})
   s.row("table_list", "tables", s.pair.python.panel.table_list.rowCount() - 1)   # only the native editor selects it
   s.write("rate", "rate", "25%")
   s.press("Add entry", "add_entry")
   s.press("rename_shared", "rename_shared", ["deeper"], {"name": "deeper"})
   s.row("table_list", "tables", 0)
   s.press("remove_shared", "remove_shared")
   file("cave", "cave")
   s.row("table_list", "tables", 0)
   s.press("Use shared...", "link_shared", ["deeper"], [{"name": "deeper"}, {}])
   s.row("table_list", "tables", 1)
   s.press("remove_table", "remove_table")
   name("add", "method", None, " lure ", ("script (game code: a lure, a search, ...)",))
   name("add", "condition", None, "rain")
   name("rename", "condition", 0, "dusk")
   name("rename", "method", 1, "dive")
   name("remove", "method", 2)
   name("remove", "method", 0)


def locations(s: Steps) -> None:
   """!Banners, places and their previews.
   @param s  the steps
   @return None
   """
   s.show("locations")
   s.pick("transition", "transition", "white")
   s.press("add_style", "add_style", [" wood "], {"name": " wood "})
   s.write("style_colors.ink", "style:ink", "#102030")
   s.write("style_colors.fill", "style:fill", "red")
   s.number("style_frames", "style:frames", 60)
   s.number("style_slide", "style:slide", 2)
   s.write("style_frame", "style:frame", "x.png")
   s.write("style_name", "style:name", "plank")
   s.press("add_style", "add_style", ["temp"], {"name": "temp"})
   s.press("remove_style", "remove_style")
   s.row("style_list", "styles", 0)
   s.press("remove_style", "remove_style")
   s.pick("map_box", "map", "field")
   s.press("add_location", "add_location", ["shore ", " The Shore"], {"key": "shore ", "name": " The Shore"})
   s.write("loc_name", "location:name", "The Long Shore")
   s.pick("loc_banner", "location:banner", "plank")
   s.pick("loc_preview", "location:preview", "always")
   preview = "tests/data/maps/sequences/preview.json"
   s.press("Add...", "add_sequence", [str(s.pair.roots["python"] / preview)],
           {"path": str(s.pair.roots["native"] / preview)})
   s.row("seq_list", "sequences", 0)
   s.write("seq_when", "location:when", "night, rain")
   s.pick("map_location", "map_location", "shore")
   s.write("loc_key", "location:key", "coast")
   s.pick("loc_preview", "location:preview", "first")
   s.row("loc_list", "locations", 0)
   s.pick("loc_banner", "location:banner", "")
   s.row("loc_list", "locations", 1)
   s.row("seq_list", "sequences", 0)
   s.press("remove_sequence", "remove_sequence")
   s.press("remove_location", "remove_location")


def overrides(s: Steps) -> None:
   """!Cells painted over others.
   @param s  the steps
   @return None
   """
   s.show("overrides")
   s.pick("map_box", "map", "showcase")
   s.number("layer", "layer", 1)
   s.pick("metatile", "metatile", "outdoor/flowers_d")
   s.row("cells", "cells", 0)
   s.press("Repaint", "repaint")
   s.row("cells", "cells", 1)
   s.press("Take out", "take_out")
   s.press("Add...", "add_set", [" pond "], {"name": " pond "})
   s.pick("metatile", "metatile", "(nothing)")
   s.row("cells", "cells", 0)
   s.press("Repaint", "repaint")
   s.press("Rename...", "rename_set", ["lake"], {"name": "lake"})
   s.row("list", "sets", 0)
   s.press("Remove", "remove")
   s.press("Rename...", "rename_set", ["meadow_set"], {"name": "meadow_set"})
   s.pick("persist", "lasts", "until the map is left")
   s.press("Add...", "add_set", ["gone"], {"name": "gone"})
   s.press("Remove", "remove")


## The cases.
CASES: dict[str, Case] = {
   "levels": (TEST_MAPS, "world", world_window, levels),
   "modes": (TEST_MAPS, "world", world_window, modes),
   "behaviors": (TEST_MAPS, "world", world_window, behaviors),
   "field": (SANDBOX, "world", world_window, field),
   "doors": (SANDBOX, "world", world_window, doors),
   "interactions": (INTERACTIONS, "world", world_window, interactions),
   "regions": (SANDBOX, "world", world_window, regions),
   "encounters": (SANDBOX, "world", world_window, encounters),
   "locations": (TEST_MAPS, "world", world_window, locations),
   "overrides": (SANDBOX, "world", world_window, overrides),
}


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES))
