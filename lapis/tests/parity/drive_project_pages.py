#!/usr/bin/env python3
"""!Drives the Project page's tabs in both editors with the same steps on the same game and compares every saved file
after each step: build settings, the program's memory, what the build leaves out, and the field's frame.

   CAPSULE_ENGINE=ENGINE python3 drive_project_pages.py --toolkit TOOLKIT --driver DRIVE_PAGE [--work FOLDER] [CASE...]

Needs PySide6. DRIVE_PAGE: `cargo build -p studio-core --example drive_page`.
"""
from __future__ import annotations

import os
import shutil
import sys
from pathlib import Path
from typing import Any

from panel_steps import AnsweredWindow, Case, Steps, run_cases

## The game the build settings are of: one that gives some.
SETTINGS_GAME = "apps/test_vram"
## Codes in a row of the code page's grid, and the native grid's measures, pixels.
GRID_SIDE = 16
GRID_LEFT = GRID_TOP = 24
GRID_CELL = (40, 24)
## The pages of the Field frame tab.
FRAME_PAGE, FADE_PAGE, WARP_PAGE, STEPS_PAGE = range(4)
## A build folder's cache.
CACHE = """CMAKE_BUILD_TYPE:STRING=Release
CMAKE_TOOLCHAIN_FILE:FILEPATH=/opt/engine/cmake/toolchains/gba-devkitarm.cmake
CAPSULE_GBA_MEMORY_CHECKS:BOOL=ON
CAPSULE_GBA_STACK_RESERVE:STRING=4096
CAPSULE_SCREEN_ARENA_BYTES:STRING=
"""


class ProjectHands(AnsweredWindow):
   """!The Python editor's project window."""

   def save(self) -> None:
      """!Saves the project and the tabs' own files.
      @return None
      """
      self.window.save()

   def undo(self) -> None:
      """!Takes the last step back.
      @return None
      """
      self.window.undo_action.trigger()


def project_window(path: Path) -> Any:
   """!The Python editor's Project page.
   @param path  the project's file
   @return the window
   """
   from capsule_studio.ui.project_shell import ProjectWindow
   return ProjectWindow(str(path))


def settings_game(root: Path) -> Path:
   """!Makes a game with build settings.
   @param root  its folder
   @return its project file
   """
   project = root / "reference" / "project.json"
   project.parent.mkdir()
   shutil.copy(Path(os.environ["CAPSULE_ENGINE"]) / SETTINGS_GAME / "reference" / "project.json", project)
   return project


def built_game(root: Path) -> Path:
   """!Makes a game with a build folder in it that tells what the game uses.
   @param root  its folder
   @return its project file
   """
   import test_exclusion
   sample = test_exclusion.ExclusionTests()
   sample.setUp()
   shutil.copytree(sample.project_file.parent, root / "reference")
   shutil.copytree(sample.build, root / sample.build.name)
   (root / sample.build.name / "CMakeCache.txt").write_text(CACHE, encoding="utf-8")
   sample.tearDown()
   return root / "reference" / "project.json"


def build_settings(s: Steps) -> None:
   """!The settings of the build.
   @param s  the steps
   @return None
   """
   s.show("build")
   rows = s.pair.python.panel.rows
   for key, (use, value) in rows.items():
      s.tick(f"rows.{key}.0", f"use:{key}", not use.isChecked())
      s.tick(f"rows.{key}.0", f"use:{key}", not use.isChecked())
      if not use.isChecked():
         s.tick(f"rows.{key}.0", f"use:{key}", True)
      if hasattr(value, "setValue"):
         for number in (value.minimum(), value.maximum(), value.minimum() + 3):
            s.number(f"rows.{key}.1", f"value:{key}", number)
      else:
         for text in ("0x4317", "17175", "0x1ffff", "much"):
            s.write(f"rows.{key}.1", f"value:{key}", text)
         s.write(f"rows.{key}.1", f"value:{key}", "0x4000")
   for name, combo in s.pair.python.panel.fields.items():
      for entry in range(combo.count()):
         s.pick(f"fields.{name}", f"field:{name}", combo.itemText(entry))


def memory(s: Steps) -> None:
   """!The settings of a build folder's links.
   @param s  the steps
   @return None
   """
   s.show("gba_memory")
   s.tick("checks", "checks", False)
   s.number("reserve", "reserve", 8192)
   s.tick("arena_override", "override", True)
   s.number("arena", "arena", s.pair.python.panel.arena.minimum() + 1024)
   s.tick("arena_override", "override", False)
   s.tick("checks", "checks", True)


def usage(s: Steps) -> None:
   """!What the build can leave out.
   @param s  the steps
   @return None
   """
   s.show("build_usage")

   def tick(table: str, name: str, column: int, on: bool) -> None:
      """!Ticks or clears the last column of a row.
      @param table   the table
      @param name    the row's first cell
      @param column  the column
      @param on      ticked
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         rows = window.find(table)
         window.tick(next(rows.item(r, column) for r in range(rows.rowCount()) if rows.item(r, 0).text() == name), on)
      s.do(f"{table} {name} {on}", python, lambda n: n.use(
         table, edit=[s.key_of(n, table, name), column, "true" if on else "false"]))
   s.press("save", "save")
   s.press("take_suggestion", "suggested")
   s.press("save", "save")
   tick("modules", "seq", 4, False)
   s.press("save", "save")
   tick("ops", "Shop", 2, False)
   tick("effects", "TransformsWith", 4, False)
   s.press("save", "save")
   s.do("find", lambda w: w.panel.effect_find.setText("recruit"), {"on": "effect_find", "value": "recruit"})
   s.pick("effect_kind", "effect_kind", "hook")
   s.press("take_suggestion", "suggested")
   s.press("save", "save")
   s.same_text("how many are shown", lambda w: w.panel.effect_count.text(), "effect_count")
   s.press("clear_choices", "clear")
   s.press("save", "save")


def own_frame(s: Steps, page: int, name: str) -> None:
   """!Gives the game its own frame and shows a page of it.
   @param s     the steps
   @param page  the page's place in the Python tabs
   @param name  the native page
   @return None
   """
   s.show("field_frame")
   s.press("create", "own")
   s.do(name, lambda w: w.panel.pages.setCurrentIndex(page), lambda n: n.use("pages", value=n.name(f"page.{name}")))


def frame(s: Steps) -> None:
   """!The stages of a frame, choices and parts.
   @param s  the steps
   @return None
   """
   own_frame(s, FRAME_PAGE, "frame")

   def select(*path: int) -> None:
      """!Selects an item.
      @param path  the places on the way to it
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         from PySide6 import QtCore, QtWidgets
         item = QtWidgets.QTreeWidgetItemIterator(window.panel.tree)
         while item.value() is not None:
            if tuple(item.value().data(0, QtCore.Qt.ItemDataRole.UserRole)) == path:
               window.panel.tree.setCurrentItem(item.value())
               return
            item += 1
         raise KeyError(f"no item at {path}")
      s.do(f"select {path}", python, {"on": "tree", "value": ".".join(map(str, path))})

   def typed(way: str, element: str, text: str) -> None:
      """!Types into a field that waits for a button.
      @param way      the Python widget
      @param element  the native id
      @param text     the text
      @return None
      """
      s.do(f"{element} {text}", lambda w: getattr(w.find(way), "setEditText", getattr(w.find(way), "setText", None))
           (text), {
              "on": element,
              "value": text
           })
   select(1)
   typed("hook_name", "hook", "music")
   s.press("Add hook", "add_hook")
   s.do("stage", lambda w: w.panel.stage_choice.setCurrentText("banner"), {"on": "stage", "value": "banner"})
   s.press("Add stage", "add_stage")
   s.press("Add end", "add_end")
   s.do("up", lambda w: w.panel.move(-1), {"on": "up", "press": True})
   s.do("down", lambda w: w.panel.move(1), {"on": "down", "press": True})
   s.do("remove", lambda w: w.panel.remove(), {"on": "remove", "press": True})
   typed("condition", "condition", "hook_if:raining")
   s.press("Add choice", "add_choice")
   typed("condition", "condition", "nonsense")
   s.press("Set condition", "set_condition")
   s.press("Add branch", "add_branch")
   typed("condition", "condition", "!hook_if:raining")
   s.press("Add branch", "add_branch")
   s.press("Add else", "add_else")
   s.press("Add else", "add_else")
   s.press("Add stage", "add_stage")
   s.do("remove", lambda w: w.panel.remove(), {"on": "remove", "press": True})
   typed("part_name", "new_part", "walk")
   s.press("New part", "add_part")
   s.press("Add stage", "add_stage")
   typed("hook_name", "hook", "tick")
   s.press("Add hook", "add_hook")
   s.do("up", lambda w: w.panel.move(-1), {"on": "up", "press": True})
   typed("part_name", "new_part", "walk")
   s.press("New part", "add_part")
   s.do("edit the frame", lambda w: w.panel.list_choice.setCurrentIndex(0), {"on": "list", "value": ""})
   s.do("part to run", lambda w: w.panel.part_choice.setCurrentText("walk"), {"on": "run", "value": "walk"})
   s.press("Run part", "run_part")
   s.do("edit the part", lambda w: w.panel.list_choice.setCurrentIndex(w.panel.list_choice.findData("walk")),
        {"on": "list", "value": "walk"})
   s.press("Remove part", "remove_part")
   s.write("intent_line", "intent", "read_keys")
   s.write("intent_line", "intent", "no name")
   s.write("intent_line", "intent", "")


def fade(s: Steps) -> None:
   """!The fade.
   @param s  the steps
   @return None
   """
   own_frame(s, FADE_PAGE, "fade")

   def style(name: str) -> None:
      """!Chooses the style.
      @param name  its name, or "" for the engine's own
      @return None
      """
      s.do(f"style {name}", lambda w: w.choose(w.panel.fade_style, name or w.panel.fade_style.itemText(0)),
           {"on": "fade.style", "value": name})
   style("linear")
   s.number("fade_frames", "fade.value:frames", 20)
   s.number("fade_frames", "fade.value:frames", 0)
   style("stepped")
   s.number("fade_delta", "fade.value:delta", 4)
   s.number("fade_hold", "fade.value:hold", 3)
   for flag in list(s.pair.python.panel.fade_flags):
      s.tick(f"fade_flags.{flag}", f"fade.value:{flag}", True)
   s.tick(f"fade_flags.{flag}", f"fade.value:{flag}", False)
   style("linear")
   style("")


def warp(s: Steps) -> None:
   """!What a warp does.
   @param s  the steps
   @return None
   """
   own_frame(s, WARP_PAGE, "warp")
   panel = s.pair.python.panel
   for key, box in panel.warp_choices.items():
      for entry in (1, 0, 1):
         value = box.itemData(entry)
         s.do(f"{key} {value}", lambda w, k=key, text=box.itemText(entry): w.pick(w.panel.warp_choices[k], text),
              {"on": f"warp.choice:{key}", "value": value})
   for key in list(panel.warp_lists):
      s.write(f"warp_lists.{key}", f"warp.list:{key}", "stop_music, save_position")
      s.write(f"warp_lists.{key}", f"warp.list:{key}", "one,, two words")
   s.number("load_frames", "warp.load_frames", 2)
   s.do("frame 2's hook", lambda w: w.cell(w.panel.frame_hooks, 1, 0, "load_music"),
        {"on": "warp.frame_hooks", "edit": ["2", 1, "load_music"]})
   s.number("load_frames", "warp.load_frames", 1)
   s.do("no hook", lambda w: w.cell(w.panel.frame_hooks, 1, 0, ""), {"on": "warp.frame_hooks", "edit": ["2", 1, ""]})
   s.number("load_frames", "warp.load_frames", 0)
   for key in list(panel.warp_hooks):
      s.write(f"warp_hooks.{key}", f"warp.hook:{key}", "load_destination")
      s.write(f"warp_hooks.{key}", f"warp.hook:{key}", "9 lives")
   s.write("fade_in_when", "warp.fade_when", "in_weather")
   s.number("fade_in_step", "warp.fade_step", 3)
   s.write("fade_in_when", "warp.fade_when", "")
   s.tick("field_runs", "warp.field_runs", True)
   s.tick("field_runs", "warp.field_runs", False)
   s.write("warp_starting", "warp.hook:starting", "told")


def steps(s: Steps) -> None:
   """!What is checked after a step.
   @param s  the steps
   @return None
   """
   own_frame(s, STEPS_PAGE, "steps")

   def add(item: str, hook: str = "") -> None:
      """!Adds a check at the end.
      @param item  the check
      @param hook  its function
      @return None
      """
      s.do(f"item {item}", lambda w: w.panel.step_choice.setCurrentIndex(w.panel.step_choice.findData(item)),
           {"on": "steps.added", "value": item})
      s.do(f"hook {hook}", lambda w: w.panel.step_hook.setText(hook), {"on": "steps.added_hook", "value": hook})
      s.press("add_step", "steps.add")
   add("on_step", "took_step")
   add("event", "request")
   add("spotter")
   add("spotter")
   add("check")
   s.do("up", lambda w: w.panel.move_step(-1), {"on": "steps.up", "press": True})
   s.row("step_list", "steps.order", 0)
   s.press("remove_step", "steps.remove")
   s.do("down", lambda w: w.panel.move_step(1), {"on": "steps.down", "press": True})
   s.row("step_list", "steps.order", 2)
   s.press("remove_step", "steps.remove")
   for kind in list(s.pair.python.panel.no_step_boxes):
      s.tick(f"no_step_boxes.{kind}", f"steps.kind:{kind}", not s.pair.python.panel.no_step_boxes[kind].isChecked())
   for key in list(s.pair.python.panel.script_hooks):
      s.write(f"script_hooks.{key}", f"steps.script:{key}", f"script_{key}")
   s.write("script_hooks.stop", "steps.script:stop", "not a name")
   for key in list(s.pair.python.panel.cell_hooks):
      s.write(f"cell_hooks.{key}", f"steps.cell:{key}", f"cell_{key}")
   s.tick("spotters_stop", "steps.spotters_stop", True)
   s.tick("spotters_stop", "steps.spotters_stop", False)


def code_page(s: Steps) -> None:
   """!The characters of the texts' codes.
   @param s  the steps
   @return None
   """
   s.show("codepage")
   s.press("own_page", "own")

   def code(number: int) -> None:
      """!Chooses a code in the grid.
      @param number  the code
      @return None
      """
      row, column = divmod(number, GRID_SIDE)
      place = [GRID_LEFT + GRID_CELL[0] * column + GRID_CELL[0] // 2, GRID_TOP + GRID_CELL[1] * row + GRID_CELL[1] // 2]
      s.do(f"code {number:02x}", lambda w: w.panel.grid.setCurrentCell(row, column),
           lambda n: n.send(pointer=n.name("grid"), at=[place]))

   def character(text: str) -> None:
      """!Gives the chosen code a character.
      @param text  the character
      @return None
      """
      def python(window: Any) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         window.panel.char_edit.setText(text)
         window.panel.set_char()
      s.do(f"character {text!r}", python, {"on": "character", "value": text})
   code(0x81)
   for text in ("é", "e\u0301", "ab", "A", "é", ""):
      character(text)
   character("ß")
   s.press("unset_char", "unset")
   code(0xFA)
   code(0x41)
   s.press("unset_char", "unset")
   for text, target in (("“", '"'), ("…", "..."), ("x", "no é"), ("“", "'")):
      s.press("add_alias", "add_alias", [text, target], {"text": text, "target": target})
   s.row("aliases", "aliases", "…", "…")
   s.press("remove_alias", "remove_alias")


## The cases.
CASES: dict[str, Case] = {
   "build_settings": (settings_game, "project", project_window, build_settings),
   "memory": (built_game, "project", project_window, memory), "usage": (built_game, "project", project_window, usage),
   "frame": (settings_game, "project", project_window, frame), "fade": (settings_game, "project", project_window, fade),
   "warp": (settings_game, "project", project_window, warp), "steps": (settings_game, "project", project_window, steps),
   "code_page": (settings_game, "project", project_window, code_page),
}


if __name__ == "__main__":
   sys.exit(run_cases(__doc__, CASES, ProjectHands))
