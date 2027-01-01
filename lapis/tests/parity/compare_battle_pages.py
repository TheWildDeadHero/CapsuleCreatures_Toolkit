#!/usr/bin/env python3
"""Drives the Battle page's panels of both studios with the same inputs on copies of the engine's Starter game, and
compares what each step leaves: every file of the game's data, the label of Undo, and the reason of a refusal.

The scenarios are in battle_page_steps.py: pairs of what is done to the Python editor's widgets and the inputs of
`studio-native developer drive`. Run with a Python that has PySide6.
"""
from __future__ import annotations

import argparse
import contextlib
import difflib
import faulthandler
import importlib.util
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any
from unittest import mock

import battle_page_steps

## The folder of a game whose files are compared.
DATA = "data"

## Seconds after which a step of the Python editor waits for an answer nobody gives.
LONGEST_STEP = 60

## How the lines of a difference start that are not different themselves.
CONTEXT_MARKS = ("---", "+++", "@@", " ")

## The most lines of a difference shown for a file.
SHOWN_LINES = 30


def files_of(folder: Path) -> dict[str, str]:
   """The text files below a folder by their path in it."""
   out = {}

   for path in sorted(folder.rglob("*")):
      if path.is_file():
         try:
            out[path.relative_to(folder).as_posix()] = path.read_text(encoding="utf-8")
         except UnicodeDecodeError:   # a picture or a sound
            continue

   return out


class Hands:
   """What a user does with the widgets of the Python editor."""

   def __init__(self, app: Any, window: Any) -> None:
      self.app, self.window = app, window

   def settle(self) -> None:
      for _ in range(3):
         self.app.processEvents()

   @staticmethod
   def pick(box: Any, text: str) -> None:
      """Chooses an entry of a drop-down list."""
      at = box.findText(text)

      if at < 0:
         raise LookupError(f"no entry {text!r} in {[box.itemText(i) for i in range(box.count())]}")

      box.setCurrentIndex(at)
      box.activated.emit(at)

   @staticmethod
   def write(line: Any, text: str) -> None:
      """Types a text and leaves the field."""
      line.setFocus()
      line.setText(text)
      line.setModified(True)
      line.textEdited.emit(text)
      line.editingFinished.emit()

   @staticmethod
   def count(box: Any, number: int) -> None:
      """Types a number and leaves the field."""
      box.setValue(number)
      box.editingFinished.emit()

   @staticmethod
   def cell(table: Any, row: int, column: int, text: str) -> None:
      """Types in a cell of a table."""
      table.item(row, column).setText(text)

   @staticmethod
   def tick(names: Any, at: int, on: bool) -> None:
      """Ticks or clears an entry of a list of check boxes."""
      from PySide6 import QtCore
      names.item(at).setCheckState(QtCore.Qt.CheckState.Checked if on else QtCore.Qt.CheckState.Unchecked)

   def press(self, widget: Any, label: str, which: int | None = None) -> None:
      """Presses the button with a label inside a widget; `which` of them when several boxes have one."""
      from PySide6 import QtWidgets
      found = [b for b in widget.findChildren(QtWidgets.QPushButton) if b.text() == label]

      if which is None and len(found) != 1:
         raise LookupError(f"{len(found)} buttons {label!r}")

      found[which or 0].click()

   def answering(self, *answers: str) -> Any:
      """Answers the questions of a dialog while something runs."""
      from PySide6 import QtWidgets
      left = list(answers)

      def answer(*_args: object, **_kwargs: object) -> tuple[str, bool]:
         return left.pop(0), True

      return mock.patch.multiple(QtWidgets.QInputDialog, getText=answer, getItem=answer)


   @staticmethod
   @contextlib.contextmanager
   def agreeing() -> Any:
      """Says yes to the questions asked while something runs."""
      from PySide6 import QtWidgets
      from capsule_studio.ui.editors import battle_common
      from capsule_studio.ui.editors.content import species_growth
      yes = mock.Mock(return_value=QtWidgets.QMessageBox.StandardButton.Yes)

      with mock.patch.object(battle_common, "ask", yes), mock.patch.object(species_growth, "ask", yes):
         yield

      if not yes.called:
         raise LookupError("nothing was asked")


def unanswered(*args: object, **_kwargs: object) -> None:
   """A question no step answers."""
   raise LookupError(f"a question is asked: {args[1:3]}")


def python_side(scenarios: dict[str, list[Any]], folder: Path) -> dict[str, list[dict[str, Any]]]:
   """Runs the scenarios on the Python editor."""
   from PySide6 import QtCore, QtWidgets
   app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])
   from sample_data import make_game
   from capsule_studio.ui.battle_shell import BattleWindow
   QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                            str(folder / "settings"))
   QtWidgets.QInputDialog.getText = QtWidgets.QInputDialog.getItem = unanswered
   out = {}

   for name, steps in scenarios.items():
      root = folder / "python" / name
      window = BattleWindow(None, make_game(root))
      hands = Hands(app, window)
      names: dict[str, Any] = {"w": window, "QtCore": QtCore, "hands": hands, "pick": hands.pick, "write": hands.write,
                               "count": hands.count, "cell": hands.cell, "tick": hands.tick, "press": hands.press,
                               "answering": hands.answering, "agreeing": hands.agreeing, "settle": hands.settle}
      left = []

      for code, _inputs in steps:
         window.edit_error = None
         faulthandler.dump_traceback_later(LONGEST_STEP, exit=True)   # a dialog nobody answers

         try:
            exec(code, names)   # the scenarios are this repository's own
         except Exception as e:
            print(f"{name}: the Python editor can not do: {code}: {type(e).__name__}: {e}")

         hands.settle()
         error = window.edit_error
         undo = window.undo_action.text().removeprefix("Undo").strip() if window.undo_action.isEnabled() else None
         window.save_all()
         left.append({"told": error[1] if error is not None else None, "undo": undo,
                      "files": files_of(root / DATA)})

      faulthandler.cancel_dump_traceback_later()
      window._confirm_discard = lambda: True
      window.close()
      window.deleteLater()
      QtCore.QCoreApplication.sendPostedEvents(None, QtCore.QEvent.Type.DeferredDelete)
      out[name] = left

   return out


def native_side(native: str, scenarios: dict[str, list[Any]], folder: Path) -> dict[str, list[dict[str, Any]]]:
   """Runs the scenarios on this program."""
   from sample_data import make_game
   out = {}

   for name, steps in scenarios.items():
      root = folder / "native" / name
      make_game(root)
      file = folder / f"{name}.json"
      file.write_text(json.dumps([inputs for _code, inputs in steps]), encoding="utf-8")
      done = subprocess.run([native, "developer", "drive", str(root / "reference" / "project.json"), "battle",
                             str(file)], capture_output=True, text=True, check=False)
      left = [json.loads(line) for line in done.stdout.splitlines()]

      if done.returncode != 0:
         at = len(left)
         print(f"{name}: step {at} {steps[at][1] if at < len(steps) else ''}: {done.stderr.strip()}")

      out[name] = left

   return out


def differences(wanted: dict[str, Any], found: dict[str, Any]) -> list[str]:
   """What a step left differently."""
   out = []
   told, other = wanted["told"], found["told"]

   if (told is None) != (other is None) or (told is not None and not other.endswith(told)):
      out.append(f"told {told!r}, here {other!r} (status {found['status']!r})")

   if (wanted["undo"] or None) != (found["undo"] or None):
      out.append(f"undo {wanted['undo']!r}, here {found['undo']!r}")

   for name in sorted(set(wanted["files"]) | set(found["files"])):
      a, b = wanted["files"].get(name), found["files"].get(name)

      if a != b:
         lines = difflib.unified_diff((a or "").splitlines(), (b or "").splitlines(), f"python {name}",
                                      f"here {name}", lineterm="", n=1)
         out.extend(list(lines)[:SHOWN_LINES])

   return out


def main() -> int:
   """Runs the comparison."""
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", required=True)
   parser.add_argument("--toolkit", required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("names", nargs="*", help="scenarios (default: all)")
   args = parser.parse_args()

   if importlib.util.find_spec("PySide6") is None:
      print("nothing compared: this Python has no PySide6")
      return 0

   os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
   os.environ["CAPSULE_ENGINE"] = args.engine
   editor = Path(args.toolkit) / "editor"
   sys.path[:0] = [str(editor), str(editor / "tests")]
   scenarios = {name: steps for name, steps in battle_page_steps.SCENARIOS.items()
                if not args.names or name in args.names}

   with tempfile.TemporaryDirectory(prefix="battle_pages_") as folder:
      wanted = python_side(scenarios, Path(folder))
      found = native_side(args.native, scenarios, Path(folder))

   steps = wrong = 0

   for name, left in wanted.items():
      before: list[str] = []

      for at, own in enumerate(left):
         steps += 1
         other = found[name][at] if at < len(found[name]) else None
         lines = ["it did not come this far"] if other is None else differences(own, other)

         if scenarios[name][at][0] in battle_page_steps.OTHER_UNDO:
            lines = [line for line in lines if not line.startswith("undo ")]

         news = [line for line in lines if line not in before]

         if lines:
            wrong += 1

         if any(not line.startswith(CONTEXT_MARKS) for line in news):   # what stays different is shown once
            print(f"{name}, step {at}: {scenarios[name][at][0]}")
            print("\n".join(f"   {line}" for line in news))

         before = lines

   print(f"{len(wanted)} scenarios, {steps} steps, {wrong} different")
   return 1 if wrong else 0


if __name__ == "__main__":
   sys.exit(main())
