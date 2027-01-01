#!/usr/bin/env python3
"""!Drives the World page's Map, Tilesets, Events and Objects tabs in both editors with the same steps on the same
game and compares every saved file after each step: painting, groups, pictures, pages of objects.

   CAPSULE_ENGINE=ENGINE python3 drive_world_maps.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import json
import sys
from pathlib import Path
from typing import Any, Callable, Iterable

from drawn_pictures import write_bmp, write_png, write_ppm
from panel_steps import Case, Steps, run_cases
from world_games import SANDBOX, TEST_MAPS, world_window

## Between the names of a native row's key.
PATH_MARK = "\x1f"
## Cells of a chunk, each way.
CHUNK = 8
## Cells shown around the native map's chunks.
MARGIN = 4
## Pixels of a cell: on the native map and border, on its sheet of tiles, in its metatile, among its palettes.
CELL, SHEET_TILE, MAKER_TILE, BANK_COLOR = 32, 24, 65, 18
## Pixels left of the native palettes.
BANK_MARGIN = 24
Cells = list[tuple[int, int]]


# -- pointers ---------------------------------------------------------------------------------------------------------


def drag(window: Any, canvas: Any, points: Iterable[Any], is_right: bool) -> None:
   """!Presses a button on a Python canvas, drags it and lets it go.
   @param window    the Python window
   @param canvas    the widget
   @param points    places, QPoint
   @param is_right  the right button
   @return None
   """
   from PySide6 import QtCore, QtGui
   kinds, buttons = QtCore.QEvent.Type, QtCore.Qt.MouseButton
   button = buttons.RightButton if is_right else buttons.LeftButton
   places = list(points)

   def event(kind: Any, place: Any, pressed: Any, held: Any) -> Any:
      """!A mouse event.
      @param kind     its type
      @param place    where
      @param pressed  the button it is about
      @param held     the buttons down
      @return QMouseEvent
      """
      return QtGui.QMouseEvent(kind, QtCore.QPointF(place), QtCore.QPointF(canvas.mapToGlobal(place)), pressed, held,
                               QtCore.Qt.KeyboardModifier.NoModifier)
   canvas.mousePressEvent(event(kinds.MouseButtonPress, places[0], button, button))
   for place in places[1:]:
      canvas.mouseMoveEvent(event(kinds.MouseMove, place, buttons.NoButton, button))
   canvas.mouseReleaseEvent(event(kinds.MouseButtonRelease, places[-1], button, buttons.NoButton))
   window.settle()


def native_points(cells: Cells, size: int, left: int = 0, top: int = 0, margin: int = 0) -> list[list[int]]:
   """!The middles of cells on a native canvas.
   @param cells   the cells
   @param size    pixels of one
   @param left    the cell at the left edge
   @param top     the cell at the top
   @param margin  pixels left of the first cell
   @return places
   """
   return [[(x - left) * size + size // 2 + margin, (y - top) * size + size // 2] for x, y in cells]


class MapHands:
   """!What is done on the Map tab's canvases."""

   def __init__(self, s: Steps, maps: Path) -> None:
      """!Takes the steps.
      @param s     the steps
      @param maps  the folder with the map files of the native game
      """
      self.s, self.maps = s, maps
      ## The map shown.
      self.shown = ""

   def choose(self, name: str) -> None:
      """!Shows a map.
      @param name  its name
      @return None
      """
      self.shown = name
      self.s.do(f"map {name}", lambda w: w.panel.select_map(name), {"on": "maps", "value": f"map{PATH_MARK}{name}"})

   def tool(self, name: str) -> None:
      """!Takes a tool.
      @param name  its name
      @return None
      """
      self.s.do(name, lambda w: next(b for b in w.panel.tool_group.buttons() if b.text() == name).click(),
                {"on": f"tool:{name.lower()}", "value": "true"})

   def layer(self, python: int, native: str) -> None:
      """!Takes a layer.
      @param python  its row in the Python list, from the end when negative
      @param native  its native key
      @return None
      """
      self.s.do(f"layer {native}", lambda w: w.panel.layer_list.setCurrentRow(python % w.panel.layer_list.count()),
                {"on": "layers", "value": native})

   def stroke(self, cells: Cells, is_right: bool = False) -> None:
      """!Draws on the map.
      @param cells     the cells the pointer goes over
      @param is_right  with the right button
      @return None
      """
      chunks = json.loads((self.maps / f"{self.shown}.json").read_text(encoding="utf-8"))["chunks"]
      left, top = (min(chunk["at"][axis] for chunk in chunks) * CHUNK - MARGIN for axis in (0, 1))
      button = {"button": "right"} if is_right else {}
      self.s.do(
         f"stroke {cells} {'right' if is_right else ''}",
         lambda w: drag(w, w.panel.canvas, [w.panel.canvas.cell_rect(cell).center() for cell in cells], is_right),
         lambda n: n.send(pointer=n.name("map"), at=native_points(cells, CELL, left, top), **button))

   def border(self, cells: Cells, is_right: bool = False) -> None:
      """!Draws on the border.
      @param cells     the cells the pointer goes over
      @param is_right  with the right button
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         from PySide6 import QtCore
         size = window.panel.border_canvas.cell_size()
         drag(window, window.panel.border_canvas, [QtCore.QPoint(*place) for place in native_points(cells, size)],
              is_right)
      button = {"button": "right"} if is_right else {}
      self.s.do(f"border {cells}", python,
                lambda n: n.send(pointer=n.name("border"), at=native_points(cells, CELL), **button))


class Groups:
   """!What is done in the list of maps. A row is named by its path: ("map", NAME) or ("group", (NAME, ...))."""

   def __init__(self, s: Steps) -> None:
      """!Takes the steps.
      @param s  the steps
      """
      self.s = s

   @staticmethod
   def key(row: tuple[str, Any]) -> str:
      """!The native key of a row.
      @param row  the row
      @return the key
      """
      return PATH_MARK.join((row[0], *(row[1] if row[0] == "group" else (row[1],))))

   def choose(self, action: str, group: tuple[str, ...], python: Callable[[Any], Any], name: str | None = None,
              **fields: Any) -> None:
      """!Runs an entry of a group's menu.
      @param action  the entry
      @param group   the group; () for the list itself
      @param python  what it is in the Python editor
      @param name    the name that is asked for
      @param fields  more answers in the native editor
      @return None
      """
      row = {"row": self.key(("group", group))} if group else {}
      self.s.do(f"{action} {group} {name or ''}", python, lambda n: n.send(menu=n.name("maps"), choose=action, **row),
                ((), None) if name is None else ([name], {"name": name, **fields}))

   def add(self, name: str, group: tuple[str, ...] = ()) -> None:
      """!Makes a group.
      @param name   its name
      @param group  the group it goes into
      @return None
      """
      self.choose("new_group", group, lambda w: w.panel.new_group(group), name)

   def rename(self, group: tuple[str, ...], name: str) -> None:
      """!Names a group anew.
      @param group  the group
      @param name   the new name
      @return None
      """
      self.choose("rename_group", group, lambda w: w.panel.rename_group(group), name)

   def remove(self, group: tuple[str, ...]) -> None:
      """!Takes a group away.
      @param group  the group
      @return None
      """
      self.choose("remove_group", group, lambda w: w.panel.remove_group(group))

   def new_map(self, name: str, group: tuple[str, ...], tilesets: list[str], others: Iterable[str]) -> None:
      """!Makes a map.
      @param name      its name
      @param group     the group it goes into
      @param tilesets  its tilesets
      @param others    tilesets that are ticked when it is asked and should not be
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         type(window.panel)._pick_tilesets = lambda *_a, **_k: tilesets
         window.panel.new_map(group)
      ticks = {**{f"tileset:{other}": "false" for other in others}, **{f"tileset:{own}": "true" for own in tilesets}}
      self.choose("new_map", group, python, name, **ticks)

   def move(self, row: tuple[str, Any], group: tuple[str, ...], place: int | None = None, beside: Any = None,
            side: str = "above") -> None:
      """!Drags a row.
      @param row     the row
      @param group   the group it goes into
      @param place   its place there, or None for the end
      @param beside  the native row it is dropped at, for a place
      @param side    above or below that row
      @return None
      """
      where = ({"drop": [self.key(row), self.key(("group", group))]} if beside is None else
               {"beside": [self.key(row), self.key(beside), side]})
      self.s.do(f"move {row} to {group} {place}", lambda w: w.panel.move_node(row, group, place), {
         "on": "maps",
         **where
      })


# -- cases ------------------------------------------------------------------------------------------------------------


def maps(s: Steps) -> None:
   """!The map: groups, every tool, attributes, the border, layers and tilesets.
   @param s  the steps
   @return None
   """
   s.show("map")
   hands = MapHands(s, s.pair.roots["native"] / "apps/sandbox_map/data/maps")
   groups = Groups(s)
   hands.choose("meadow")
   # The world has regions: maps go into them, whatever groups there are.
   groups.add("ring")
   groups.add("inner", ("ring",))
   groups.rename(("ring",), "loop")
   s.do("hut into the park", lambda w: w.panel.move_to_subregion("hut", "park"),
        {"on": "maps", "drop": [f"map{PATH_MARK}hut", f"subregion{PATH_MARK}park"]})
   s.press("trim", "trim")
   hands.layer(-1, "0")
   hands.tool("Pick")
   hands.stroke([(3, 3)])
   hands.tool("Paint")
   hands.stroke([(1, 1), (2, 1), (5, 1)])
   hands.stroke([(20, 4), (21, 6)], True)
   hands.stroke([(9, 9), (10, 9), (11, 9)])
   hands.tool("Rectangle")
   hands.stroke([(6, 12), (2, 10)])
   hands.tool("Fill")
   hands.stroke([(0, 0)])
   hands.tool("Clear")
   hands.stroke([(4, 4), (4, 5)])
   hands.tool("Erase")
   hands.stroke([(12, 3), (13, 3)])
   hands.stroke([(-3, 2)])
   hands.layer(1, "1")
   hands.stroke([(7, 7), (7, 8)], True)
   hands.tool("Paint")
   hands.stroke([(-2, -2)])
   hands.stroke([(40, 7), (41, 8)])
   hands.layer(0, "attributes")

   def attribute(place: int, name: str) -> None:
      """!Takes an attribute of the cells.
      @param place  its place in the Python list
      @param name   the native key
      @return None
      """
      s.do(f"attribute {name}", lambda w: w.choose(w.panel.attr_field, w.panel.attr_field.itemText(place)),
           {"on": "field", "value": name})
   attribute(1, "elevation")
   s.number("attr_value", "field_value", 5)
   hands.tool("Rectangle")
   hands.stroke([(1, 1), (3, 3)])
   attribute(2, "behavior")
   s.pick("attr_behavior", "field_behavior", "water")
   hands.tool("Paint")
   hands.stroke([(8, 8), (9, 8)])
   attribute(3, "encounter")
   s.do("encounter", lambda w: w.choose(w.panel.attr_encounter, w.panel.attr_encounter.itemText(0)),
        {"on": "field_encounter", "value": "1"})
   hands.tool("Fill")
   hands.stroke([(8, 8)])
   hands.tool("Clear")
   hands.stroke([(8, 8)])
   hands.tool("Paint")
   hands.stroke([(-40, -40)])
   attribute(5, "env")
   s.number("attr_value", "field_value", 1)
   hands.stroke([(2, 2)])
   hands.layer(-1, "0")
   s.number("border_w", "border_w", 3)
   s.number("border_h", "border_h", 2)
   hands.tool("Paint")
   hands.stroke([(20, 4), (21, 4)], True)
   hands.border([(0, 0), (1, 0), (2, 1)])
   hands.tool("Clear")
   hands.border([(1, 0)])
   hands.border([(0, 1)], True)
   s.press("add_layer", "add_layer", ["BG0 (shared with text windows)"], {"bg": "0"})
   s.number("layer_priority", "layer_priority", 3)
   s.pick("layer_purpose", "layer_purpose", "backdrop")
   s.do("layer's BG", lambda w: w.choose(w.panel.layer_bg, w.panel.layer_bg.itemText(3)), {
      "on": "layer_bg",
      "value": "3"
   })
   hands.layer(1, "1")
   s.press("remove_layer", "remove_layer", (), {})
   s.do("backdrop", lambda w: w.panel.pick_backdrop(), {"on": "backdrop", "value": "#123456"}, (["#123456"], None))
   hands.choose("showcase")
   s.tick("all_metatiles", "uses_all", True)
   groups.new_map(" dale ", ("loop",), ["outdoor", "cave"], ["showcase"])

   def tilesets(window: Any) -> None:
      """!The tilesets of the map in the Python editor.
      @param window  the window
      @return None
      """
      type(window.panel)._pick_tilesets = lambda *_a, **_k: ["cave", "showcase"]
      window.panel.choose_tilesets()
   s.do("tilesets", tilesets, {"on": "tilesets", "press": True},
        ((), {"tileset:outdoor": "false", "tileset:cave": "true", "tileset:showcase": "true"}))
   groups.new_map(" dale ", (), ["cave", "showcase"], [])
   groups.remove(("loop", "inner"))


def map_groups(s: Steps) -> None:
   """!Groups in groups.
   @param s  the steps
   @return None
   """
   s.show("map")
   groups = Groups(s)
   groups.add("ring")
   groups.add("inner", ("ring",))
   groups.add("towns")
   groups.add("caves")
   groups.move(("map", "small"), ("ring", "inner"))
   groups.move(("map", "stack"), ("ring",))
   groups.move(("map", "town"), ("ring",), 0, ("map", "stack"))
   groups.move(("map", "plaza"), ("ring",), 1, ("map", "town"), "below")
   groups.move(("group", ("caves",)), (), 0, ("group", ("ring",)))
   groups.move(("group", ("towns",)), ("caves",))
   groups.move(("group", ("caves",)), ("caves", "towns"))
   groups.rename(("ring",), "halls")
   groups.rename(("halls",), "caves")
   groups.add("ring")
   groups.remove(("halls", "inner"))
   groups.new_map(" new ", ("caves", "towns"), ["test"], ["fixed"])


def tileset(s: Steps) -> None:
   """!Metatiles, sheets of every format, palettes and animations.
   @param s  the steps
   @return None
   """
   s.show("tileset")
   pictures = s.pair.roots["native"].parent.parent / "pictures"
   pictures.mkdir(exist_ok=True)
   write_png(pictures / "checks.png", (0, 255, 0))
   write_bmp(pictures / "violet.bmp")
   write_ppm(pictures / "sky.ppm")
   (pictures / "broken.png").write_bytes(b"no picture")

   def point(name: str, python: Callable[[Any], Any], canvas: str, cells: Cells, size: int, margin: int = 0,
             button: str | None = None, answer: Any = ((), None)) -> None:
      """!Points at a canvas; the Python editor's part is what the click runs.
      @param name    what it is
      @param python  the Python editor's part
      @param canvas  the native canvas
      @param cells   the cells
      @param size    pixels of one
      @param margin  pixels before the first
      @param button  another button than the left one ("": only moves there)
      @param answer  what is answered
      @return None
      """
      extra = {} if button is None else {"button": button}
      s.do(name, python,
           lambda n: n.send(pointer=n.name(canvas), at=native_points(cells, size, margin=margin), **extra), answer)

   def key(name: str, python: Callable[[Any], Any], letter: str, cell: tuple[int, int]) -> None:
      """!Presses a key over a tile of the metatile.
      @param name    what it is
      @param python  the Python editor's part
      @param letter  the key
      @param cell    the tile
      @return None
      """
      s.pair.native.send(pointer=s.pair.native.name("maker"), at=native_points([cell], MAKER_TILE), button="")
      s.do(name, python, lambda n: n.send(pointer=n.name("maker"), key=letter))

   def sheet(name: str) -> None:
      """!Chooses a sheet of tiles.
      @param name  its name
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         rows = window.panel.sheet_list
         window.panel._sheet_chosen([rows.item(i).text() for i in range(rows.count())].index(name))
      s.do(f"sheet {name}", python, {"on": "sheets", "value": name})

   s.press("new_metatile", "new_metatile")
   s.press("rename_metatile", "rename_metatile", [" plank "], {"name": " plank "})
   point("two tiles", lambda w: w.panel._tile_picked(1, 2, 1), "sheet", [(1, 0), (2, 0)], SHEET_TILE)
   point("into slot 0", lambda w: w.panel.assign(0), "maker", [(0, 0)], MAKER_TILE)
   s.tick("hflip", "flip_h", True)
   point("into slot 2", lambda w: w.panel.assign(2), "maker", [(0, 1)], MAKER_TILE)
   point("clear slot 1", lambda w: w.panel.clear_slot(1), "maker", [(1, 0)], MAKER_TILE, button="right")
   key("flip slot 3", lambda w: w.panel.flip_slot(3, "v"), "V", (1, 1))
   for name in ("checks.png", "violet.bmp", "sky.ppm", "broken.png"):
      s.press("import_sheet", "import_sheet", [str(pictures / name)], {"path": str(pictures / name)})
   sheet("violet")
   s.do("clear color", lambda w: w.panel.set_transparent("#ff00ff"), {"on": "key_choose", "press": True},
        ((), {"color": "#ff00ff"}))
   s.press("from_blocks", "from_blocks")
   s.press("new_metatile", "new_metatile")
   s.press("delete_metatile", "delete_metatile")
   sheet("checks")
   s.do("clear color", lambda w: w.panel.set_transparent("#00ff00"), {"on": "key_choose", "press": True},
        ((), {"color": "#00ff00"}))
   s.do("no clear color", lambda w: w.panel.set_transparent(None), {"on": "key_clear", "press": True})
   s.press("anim_box._add", "add_animation")
   s.write("anim_box.name", "animation:name", "glow")
   s.write("anim_box.first", "animation:first", "t:3")
   s.number("anim_box.count", "animation:count", 1)
   s.pick("anim_box.frames", "animation:frames", "frames")
   s.number("anim_box.period", "animation:period", 20)
   s.number("anim_box.phase", "animation:phase", 2)
   s.pick("anim_box.on_shift", "animation:on_shift", "restart")
   s.tick("anim_box.from_sheet", "animation:from_sheet", True)
   s.write("anim_box.first", "animation:first", "t:zz")
   s.write("anim_box.first", "animation:first", "t:6")
   targets = "anim_box.targets" if hasattr(s.pair.python.panel.anim_box, "targets") else "anim_box.target_box"
   s.tick(f"{targets}.use", "use_targets", True)
   s.press(f"{targets}.add_target", "add_target")
   s.cell(f"{targets}.table", "targets", 1, 0, "5")
   s.cell(f"{targets}.table", "targets", 1, 0, "t:5")
   s.cell(f"{targets}.table", "targets", 1, 1, "1")
   s.cell(f"{targets}.table", "targets", 1, 2, "3")
   s.cell(f"{targets}.table", "targets", 1, 2, "auto")
   s.press(f"{targets}.add_target", "add_target")
   s.do("first target", lambda w: w.find(f"{targets}.table").setCurrentCell(0, 0), {"on": "targets", "value": "0"})
   s.press(f"{targets}.remove_target", "remove_target")
   s.press("anim_box._add", "add_animation")
   s.press("anim_box._remove", "remove_animation")


def fixed_tileset(s: Steps) -> None:
   """!A tileset with palettes of its own.
   @param s  the steps
   @return None
   """
   s.show("tileset")
   s.row("ts_list", "tilesets", "fixed", "fixed")
   bank = native_points([(2, 1)], BANK_COLOR, margin=BANK_MARGIN)
   s.do("a palette's color", lambda w: w.panel.fixed_box.set_color(1, 2, "#abcdef"),
        lambda n: n.send(pointer=n.name("banks"), at=bank), ((), {"color": "#abcdef"}))
   s.do("first metatile", lambda w: w.panel._metatile_chosen(
      w.window.project.tileset("fixed").data["metatiles"][0]["name"]), lambda n: None)
   s.do("entry's tile", lambda w: w.step(w.panel.fixed_box._entry_widgets[0][0], 5), {
      "on": "entries",
      "edit": ["0", 1, "5"]
   })
   s.do("entry's flip", lambda w: w.panel.fixed_box._entry_widgets[0][1].click(), {
      "on": "entries",
      "edit": ["0", 2, "true"]
   })
   s.do("entry's palette", lambda w: w.step(w.panel.fixed_box._entry_widgets[0][3], 1), {
      "on": "entries",
      "edit": ["0", 4, "1"]
   })
   s.press("new_metatile", "new_metatile")
   s.do("sheet", lambda w: w.panel._sheet_chosen(0), {"on": "sheets", "value": "tiles"})
   s.do("tile", lambda w: w.panel._tile_picked(2, 1, 1),
        lambda n: n.send(pointer=n.name("sheet"), at=native_points([(2, 0)], SHEET_TILE)))
   s.do("into slot 3", lambda w: w.panel.assign(3),
        lambda n: n.send(pointer=n.name("maker"), at=native_points([(1, 1)], MAKER_TILE)))
   s.do("flip slot 3", lambda w: w.panel.flip_slot(3, "h"), lambda n: n.send(pointer=n.name("maker"), key="H"))
   s.number("fixed_box.tiles", "place:tiles", 12)
   s.number("fixed_box.palettes", "place:palettes", 1)
   s.press("fixed_box._remove_bank", "remove_bank")
   s.press("from_blocks", "from_blocks")
   s.row("anim_box.list", "animations", 0)
   s.number("anim_box.phase", "animation:phase", 1)
   s.pick("anim_box.on_shift", "animation:on_shift", "reload")
   s.press("new_tileset", "new_tileset", ["fresh"], {"name": "fresh"})
   s.press("new_tileset", "new_tileset", ["fixed"], {"name": "fixed"})
   s.row("ts_list", "tilesets", "fresh", "fresh")
   picture = s.pair.roots["native"].parent / "colors.png"
   write_png(picture, (1, 2, 3))
   s.press("import_indexed_sheet", "import_indexed", [str(picture)], {"path": str(picture)})
   tiles = "tests/data/maps/tilesets/fixed_tiles.png"
   s.press("import_indexed_sheet", "import_indexed", [str(s.pair.roots["python"] / tiles)],
           {"path": str(s.pair.roots["native"] / tiles)})
   s.press("fixed_box._make_fixed", "make_fixed")


def events(s: Steps) -> None:
   """!Warps, triggers, signs and the hooks of an area.
   @param s  the steps
   @return None
   """
   s.show("events")
   names = s.pair.python.panel.names
   s.pick("map_box", "map", "crowd")
   s.row("tree", "events", "warp 1", "warp 1")
   s.pick("trigger", "event:trigger", "door")
   s.pick("direction", "event:direction", "left")
   s.pick("transition", "event:transition", "white")
   s.pick("door", "event:door", " door:X ")
   s.number("warp", "event:warp", 0)
   s.number("elevation", "event:elevation", 3)
   s.tick("unpainted", "unpainted", True)
   s.press("Add trigger", "add:trigger")
   s.number("x", "event:x", 4)
   s.number("y", "event:y", 5)
   s.pick("script", "event:script", names["scripts"][0])
   s.pick("var", "event:var", list(names["vars"])[0])
   s.number("value", "event:value", 3)
   s.pick("run_box", "event:run", "immediate")
   s.press("Add sign", "add:sign")
   s.pick("facing", "event:facing", "up")
   s.pick("flag", "event:flag", names["flags"][0])
   s.pick("script", "event:script", " other ")
   s.row("tree", "events", "warp 0", "warp 0")
   s.press("remove", "remove")
   s.pick("area", "area", "field")
   s.press("add_hook", "add_hook", ["steps8", 8], {"name": "steps8", "period": 8})
   s.press("add_hook", "add_hook", ["bad", 3], {"name": "bad", "period": 3})
   s.row("hooks", "hooks", 0)
   s.press("remove_hook", "remove_hook")


def objects(s: Steps) -> None:
   """!Objects with their movement, routes and pages.
   @param s  the steps
   @return None
   """
   s.show("objects")
   names = s.pair.python.panel.names
   s.pick("map_box", "map", "crowd")
   s.row("tree", "objects", "turner", "1")
   s.pick("movement_args.delays", "args:delays", "medium")
   s.pick("movement_args.count", "args:count", "4")
   s.pick("movement_args.table.2", "args:table:2", "up")
   s.number("view.0", "view:left", 3)
   s.tick("stacked", "stacked", not s.pair.python.panel.stacked.isChecked())
   s.press("Add object", "add")
   s.write("name", "object:name", "guard")
   s.number("x", "object:x", 20)
   s.number("elevation", "object:elevation", 2)
   s.pick("sprite", "object:sprite", "sprite:GUARD")
   s.pick("facing", "object:facing", "left")
   s.pick("movement", "object:movement", "wander")
   s.number("range_x", "object:range_x", 3)
   s.number("range_y", "object:range_y", 0)
   s.number("speed", "object:speed", 2)
   s.number("frequency", "object:frequency", 5)
   s.tick("options.through", "option:through", True)
   s.tick("options.walk_anim", "option:walk_anim", False)
   s.pick("script", "object:script", names["scripts"][0])
   s.pick("trigger", "object:trigger", "player_touch")
   s.pick("kind", "object:kind", "boulder")
   s.pick("flag", "object:flag", names["flags"][0])
   s.tick("self_switches", "object:self_switches", True)
   s.number("sight", "object:sight", 4)
   s.pick("until", "object:until", names["flags"][0])
   s.pick("movement", "object:movement", "custom")
   s.write("route.text", "route:steps", "left 2\n\nwait 30\nright 2")
   s.do("skip", lambda w: w.panel.route.skip.setChecked(True), {"on": "route:skip", "value": "true"})
   s.press("route.apply", "route:apply")
   s.write("route.text", "route:steps", "fly")
   s.press("route.apply", "route:apply")
   s.press("add_page", "page_add")
   s.pick("pg_var", "when:var", list(names["vars"])[0])
   s.number("pg_value", "when:value", 7)
   s.tick("pg_equal", "when:equal", True)
   s.tick("pg_self.B", "self:B", True)
   s.pick("pg_sprite", "page:sprite", "sprite:OTHER")
   s.pick("pg_movement", "page:movement", "static")
   s.tick("pg_has_range", "page:has_range", True)
   s.number("pg_range_x", "page:range_x", 4)
   s.number("pg_speed", "page:speed", 3)
   s.tick("pg_has_options", "page:has_options", True)
   s.tick("pg_options.on_top", "page_option:on_top", True)
   s.tick("pg_has_route", "page:has_route", True)
   s.pick("pg_facing", "page:facing", "up")
   s.pick("pg_script", "page:script", "(the object's)")
   s.pick("pg_trigger", "page:trigger", "autorun")
   s.press("add_page", "page_add")
   s.tick("pg_hidden", "page:hidden", True)
   s.press("Up", "page_up")
   s.press("add_page", "page_add")
   s.press("remove_page", "page_remove")
   s.pick("movement", "object:movement", "circuit")
   s.row("tree", "objects", "roamer", "2")
   s.press("remove", "remove")
   s.tick("view_on", "view", False)


## The cases.
CASES: dict[str, Case] = {
   "maps": (SANDBOX, "world", world_window, maps), "map_groups": (TEST_MAPS, "world", world_window, map_groups),
   "tileset": (TEST_MAPS, "world", world_window, tileset),
   "fixed_tileset": (TEST_MAPS, "world", world_window, fixed_tileset),
   "events": (TEST_MAPS, "world", world_window, events), "objects": (TEST_MAPS, "world", world_window, objects),
}


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES))
