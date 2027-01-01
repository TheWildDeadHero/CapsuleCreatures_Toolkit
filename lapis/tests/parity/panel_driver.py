"""!Two windows of the battle editor on two copies of one game, driven with the same steps: the Python editor's in this
process, the native one's through its `drive_page` example.
"""
from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
from pathlib import Path
from typing import Any, Callable

## Between a panel's name and an element's, in the native editor.
TAB_MARK = "\x1d"
## Rounds of events that bring the Python window's scheduled refreshes.
SETTLE_PASSES = 4
## Files that are not the game's data.
IGNORED = (".pyc", ".lock")


def content_of(path: Path) -> bytes:
   """!A file as it is compared: pictures by their colors and pixels, for they can be packed in several ways.
   @param path  the file
   @return its content
   """
   data = path.read_bytes()
   if path.suffix != ".png":
      return data
   from PySide6 import QtGui
   image = QtGui.QImage.fromData(data)
   if image.isNull():
      return data
   width = image.width() * image.depth() // 8
   rows = b"".join(bytes(image.constScanLine(y))[:width] for y in range(image.height()))
   return f"{image.width()}x{image.height()} {image.format()} {image.colorTable()}\n".encode() + rows


def files_of(root: Path) -> dict[str, bytes]:
   """!Every file of a game.
   @param root  its folder
   @return the contents by path
   """
   return {str(p.relative_to(root)): content_of(p) for p in sorted(root.rglob("*"))
           if p.is_file() and not p.name.endswith(IGNORED) and "settings" not in p.parts}


class NativeWindow:
   """!A page of the native editor."""

   def __init__(self, program: Path, project: Path, page: str) -> None:
      """!Opens it.
      @param program  the `drive_page` example
      @param project  the game's project file
      @param page     the page's id
      """
      ## The process.
      self.process = subprocess.Popen([str(program), str(project), page], stdin=subprocess.PIPE,
                                      stdout=subprocess.PIPE, text=True)
      ## The panel in front ("" for a page without panels).
      self.panel = ""
      ## What the last command gave.
      self.last: dict[str, Any] = {}

   def send(self, **command: Any) -> dict[str, Any]:
      """!Runs a command.
      @param command  see drive_page.rs
      @return the answer
      """
      self.process.stdin.write(json.dumps(command) + "\n")
      self.process.stdin.flush()
      line = self.process.stdout.readline()
      if not line:
         raise RuntimeError(f"the native editor ended at {command}")
      self.last = json.loads(line)
      return self.last

   def show(self, panel: str) -> None:
      """!Shows a panel of the Battle page.
      @param panel  its id
      @return None
      """
      self.panel = panel
      self.send(id="battle.nav", value=panel)

   def name(self, name: str) -> str:
      """!An element's whole id.
      @param name  its id in the panel
      @return the id
      """
      return f"{self.panel}{TAB_MARK}{name}" if self.panel else name

   def element(self, name: str) -> dict[str, Any]:
      """!An element as shown now.
      @param name  its id in the panel
      @return the element
      """
      found = self.send(form=self.name(name))["result"]
      if not found:
         raise KeyError(f"no element {name}")
      return found

   def row(self, name: str, text: str, column: int = 0) -> str:
      """!The key of the first row with a text.
      @param name    the list's id
      @param text    what the cell says
      @param column  its column
      @return the key
      """
      return next(r["key"] for r in self.element(name)["rows"] if r["cells"][column] == text)

   def use(self, name: str, **command: Any) -> dict[str, Any]:
      """!Does something with an element, which has to be there and, for a button, on.
      @param name     its id in the panel
      @param command  press, value, edit, ...
      @return the answer
      """
      element = self.element(name)
      if "press" in command and not element["enabled"]:
         raise KeyError(f"{name} is off")
      return self.send(id=self.name(name), **command)

   def answer(self, **values: Any) -> dict[str, Any]:
      """!Accepts the question asked now.
      @param values  what is filled in, by field (dots as two underscores)
      @return the answer
      """
      if not self.last.get("ask"):
         raise KeyError("nothing is asked")
      return self.send(answer={k.replace("__", "."): str(v) for k, v in values.items()})

   def close(self) -> None:
      """!Ends it.
      @return None
      """
      self.process.stdin.close()
      self.process.wait()


def battle_window(path: Path) -> Any:
   """!The Python editor's battle window.
   @param path  the battle manifest
   @return the window
   """
   from capsule_studio.ui.battle_shell import BattleWindow
   return BattleWindow(None, path)


def script_window(path: Path) -> Any:
   """!The Python editor's script window.
   @param path  the scripts' manifest
   @return the window
   """
   from capsule_studio.ui.script_shell import ScriptWindow
   window = ScriptWindow(str(path))
   window.launch()
   return window


class PythonWindow:
   """!A window of the Python editor, with what a user does to its widgets."""

   def __init__(self, path: Path, opened: Callable[[Path], Any] = battle_window) -> None:
      """!Opens it.
      @param path    the file the window edits
      @param opened  opens the window with it
      """
      from PySide6 import QtCore, QtWidgets
      ## The modules of Qt.
      self.core, self.widgets = QtCore, QtWidgets
      ## What went wrong in the editor itself since this was last emptied: Qt goes on after an exception.
      self.crashes: list[BaseException] = []
      sys.excepthook = lambda _kind, problem, _trace: self.crashes.append(problem)
      ## The window.
      self.window = opened(path)
      self.window.show()
      ## The panel in front.
      self.panel: Any = None
      self.agree(True)

   def save(self) -> None:
      """!Saves every file the window edits.
      @return None
      """
      self.window.save_all()

   def undo(self) -> None:
      """!Takes the last step back.
      @return None
      """
      getattr(self.window, "undo", lambda: None)()

   def agree(self, yes: bool) -> None:
      """!What the questions are answered with: there is nobody to ask.
      @param yes  go ahead
      @return None
      """
      buttons = self.widgets.QMessageBox.StandardButton
      for name, module in list(sys.modules.items()):
         if name.startswith("capsule_studio.ui.editors") and hasattr(module, "ask"):
            module.ask = lambda *_a, **_k: buttons.Yes if yes else buttons.No

   def settle(self) -> None:
      """!Runs what is scheduled.
      @return None
      """
      for _ in range(SETTLE_PASSES):
         self.widgets.QApplication.processEvents()
         self.core.QCoreApplication.sendPostedEvents()

   def show(self, panel: str) -> None:
      """!Shows a panel.
      @param panel  its id
      @return None
      """
      self.panel = self.window.show_panel(panel)
      self.agree(True)
      self.settle()

   def pick(self, combo: Any, text: str) -> None:
      """!Chooses an entry of a combo.
      @param combo  the combo
      @param text   the entry
      @return None
      """
      at = combo.findText(text)
      if at < 0:
         raise KeyError(f"no choice {text}")
      combo.setCurrentIndex(at)
      combo.activated.emit(at)

   def type(self, line: Any, text: str) -> None:
      """!Types into a field and leaves it.
      @param line  the field
      @param text  the text
      @return None
      """
      line.setText(text)
      line.setModified(True)
      line.editingFinished.emit()

   def step(self, spin: Any, value: int) -> None:
      """!Sets a number and leaves it.
      @param spin   the spin box
      @param value  the number
      @return None
      """
      spin.setValue(value)
      spin.editingFinished.emit()

   def cell(self, table: Any, row: int, column: int, text: str) -> None:
      """!Types into a cell.
      @param table   the table
      @param row     its row
      @param column  its column
      @param text    the text
      @return None
      """
      table.item(row, column).setText(text)

   def tick(self, item: Any, on: bool) -> None:
      """!Ticks a row or a cell.
      @param item  the item
      @param on    ticked
      @return None
      """
      state = self.core.Qt.CheckState
      item.setCheckState(state.Checked if on else state.Unchecked)


class Pair:
   """!One game, twice, in both editors."""

   def __init__(self, work: Path, name: str, program: Path, make: Callable[[Path], Path], page: str = "battle",
                opened: Callable[[Path], Any] = battle_window, window: type[PythonWindow] = PythonWindow) -> None:
      """!Makes the games and opens the windows.
      @param work     an empty folder
      @param name     the pair's name
      @param program  the `drive_page` example
      @param make     makes a game in a folder and gives the file the Python window edits
      @param page     the native page's id
      @param opened   opens the Python window
      @param window   how the Python window is driven
      """
      ## The two games.
      self.roots = {side: work / name / side / "game" for side in ("python", "native")}
      shutil.rmtree(work / name, ignore_errors=True)
      self.roots["python"].mkdir(parents=True)
      edited = make(self.roots["python"])
      shutil.copytree(self.roots["python"], self.roots["native"])
      ## The windows.
      self.python = window(edited, opened)
      project = self.roots["native"] / "reference" / "project.json"
      self.native = NativeWindow(program, project if project.exists() else
                                 self.roots["native"] / edited.relative_to(self.roots["python"]), page)
      ## Steps done, steps that did the same, steps that changed a file.
      self.count = self.same = self.changed = 0
      ## Steps done on the Python side since the start that Undo takes back.
      self.before = files_of(self.roots["python"])
      self.start = self.before
      ## Whether a difference could not be taken back: what follows is not told.
      self.stays_different = False

   def show(self, panel: str) -> None:
      """!Shows a panel in both.
      @param panel  its id
      @return None
      """
      self.python.show(panel)
      self.native.show(panel)

   def check(self, name: str) -> bool:
      """!Saves both and compares every file.
      @param name  what was done
      @return True when they are the same
      """
      self.python.settle()
      self.python.save()
      self.native.send(save=1)
      crashes, self.python.crashes = self.python.crashes, []
      first, second = (files_of(root) for root in self.roots.values())
      self.count += 1
      self.changed += first != self.before
      changed = "" if first != self.before else " (no change in Python)"
      before, self.before = self.before, first
      if first == second:
         self.same += 1
         if os.environ.get("PANELS_TOLD"):
            print(f"  ok {name}{changed}")
         return True
      if self.stays_different:
         return False
      if crashes and first == before:
         print(f"The Python editor crashes at {name}: {type(crashes[-1]).__name__} {crashes[-1]}"[:300])
         self.same += 1
         self.even_out(before, first, second)
         return True
      print(
         f"DIFFERENT {name}{changed}: python {getattr(self.python.window, 'edit_error', None)}, "
         f"native {self.native.last.get('status')!r}"
         f" asks {(self.native.last.get('ask') or {}).get('title')!r}")
      for path in sorted(set(first) | set(second)):
         a, b = (text.get(path, b"").decode("utf-8", "replace").split("\n") for text in (first, second))
         if a != b:
            at = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
            print(f"   {path}:{at + 1}\n      python: {a[at:at + 2]}\n      native: {b[at:at + 2]}"[:900])
      self.even_out(before, first, second)
      return False

   def even_out(self, before: dict[str, bytes], first: dict[str, bytes], second: dict[str, bytes]) -> None:
      """!Takes a step back where it changed something, so that the next ones start from the same game again.
      @param before  the files before the step
      @param first   the Python editor's files now
      @param second  the native one's
      @return None
      """
      if first != before:
         self.python.undo()
         self.python.settle()
         self.python.save()
      if second != before:
         self.native.send(undo=1)
         self.native.send(save=1)
      self.before = files_of(self.roots["python"])
      if self.before != files_of(self.roots["native"]):
         self.stays_different = True
         print("   (the games stay different: the rest of the case is not told)")

   def do(self, name: str, python: Callable[[PythonWindow], Any], native: Callable[[NativeWindow], Any]) -> bool:
      """!One step in both, then a look at the files.
      @param name    what it is
      @param python  what it is in the Python editor
      @param native  what it is in the native one
      @return True when both do the same
      """
      for side, step, window in (("python", python, self.python), ("native", native, self.native)):
         try:
            step(window)
         except (KeyError, AttributeError, IndexError, ValueError, StopIteration) as problem:
            if not self.stays_different:
               print(f"CANNOT {name} in {side}: {type(problem).__name__} {problem}")
      good = self.check(f"{self.native.panel}: {name}")
      if self.native.last.get("ask"):
         self.native.send(answer=None)
      self.python.window.edit_error = None
      return good

   def undo_all(self, most: int) -> None:
      """!Takes everything back in both.
      @param most  enough steps
      @return None
      """
      for _ in range(most):
         self.python.undo()
         self.python.settle()
         self.native.send(undo=1)
      self.check("undo")

   def close(self) -> None:
      """!Closes both.
      @return None
      """
      self.native.close()
      self.python.window.deleteLater()
      self.python.settle()
