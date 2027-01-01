"""!Steps done once in both editors, for the pages whose widgets have plain counterparts in the native one.

A widget is named twice: in the Python editor by the way from its panel ("rows.vram_budget.0", "fields.sram"; a part
is an attribute, a key or a place), in the native one by the element's id. """
from __future__ import annotations

import argparse
import os
import sys
import tempfile
from pathlib import Path
from typing import Any, Callable, Iterable

from panel_driver import TAB_MARK, Pair, PythonWindow

## More undo steps than any case makes.
UNDO_STEPS = 120
## What a step answers when the Python editor asks: (the texts in the order asked, the native question's fields).
## The native fields are a list where one question follows another.
Answer = tuple[Iterable[Any], "dict[str, Any] | list[dict[str, Any]] | None"]
## What a step answers when neither asks.
NOTHING: Answer = ((), None)


class AnsweredWindow(PythonWindow):
   """!A window whose questions are answered by the step that brings them."""

   def __init__(self, path: Path, opened: Callable[[Path], Any]) -> None:
      """!Opens it and takes the place of Qt's questions.
      @param path    the file the window edits
      @param opened  opens the window with it
      """
      from PySide6 import QtWidgets
      ## The answers left.
      self.answers: list[Any] = []
      ## What the window said since the step started.
      self.told: list[str] = []
      yes = QtWidgets.QMessageBox.StandardButton.Yes
      for box, names in ((QtWidgets.QInputDialog, ("getText", "getInt", "getItem", "getMultiLineText")),
                         (QtWidgets.QFileDialog, ("getOpenFileName", "getSaveFileName", "getOpenFileNames"))):
         for name in names:
            setattr(box, name, staticmethod(lambda *_a, **_k: (self.next_answer(), True)))
      QtWidgets.QFileDialog.getExistingDirectory = staticmethod(lambda *_a, **_k: str(self.next_answer()))
      QtWidgets.QColorDialog.getColor = staticmethod(lambda *_a, **_k: self.next_color())
      QtWidgets.QMessageBox.question = staticmethod(lambda *_a, **_k: yes)
      for name in ("warning", "information", "critical"):
         setattr(QtWidgets.QMessageBox, name, staticmethod(lambda _w, _title, text, *_a, **_k: self.told.append(text)))
      super().__init__(path, opened)

   def next_answer(self) -> Any:
      """!The next answer.
      @return the answer
      @throws KeyError when the step gave no more
      """
      if not self.answers:
         raise KeyError("a question without an answer")
      return self.answers.pop(0)

   def next_color(self) -> Any:
      """!The next answer as a color.
      @return QColor
      """
      from PySide6 import QtGui
      return QtGui.QColor(self.next_answer())

   def show(self, panel: str) -> None:
      """!Shows a tab.
      @param panel  the id of its panel
      @return None
      """
      if hasattr(self.window, "tabs"):
         self.panel = next(p for p in self.window.panels if p.panel_id == panel)
         self.window.tabs.setCurrentWidget(self.panel)
      else:
         self.panel = self.window.show_panel(panel)
      self.agree(True)
      self.settle()

   def find(self, way: str) -> Any:
      """!What a way from the panel leads to.
      @param way  attributes, keys and places with dots between
      @return the widget
      """
      at = self.panel
      for part in way.split(".") if way else ():
         if isinstance(at, dict):
            at = at[part if part in at else int(part)]
         elif part.isdigit():
            at = at[int(part)]
         else:
            at = getattr(at, part)
      return at

   def press(self, way: str) -> None:
      """!Presses a button.
      @param way  the way to it, or its text (with "#1" the second with that text)
      @return None
      """
      try:
         button = self.find(way)
      except (AttributeError, KeyError, IndexError, ValueError):
         text, _, which = way.partition("#")
         found = [b for b in self.panel.findChildren(self.widgets.QAbstractButton) if b.text() == text]
         button = found[int(which or 0)]
      if callable(button):
         button()
         return
      if not button.isEnabled():
         raise KeyError(f"{way} is off")
      button.click()

   def write(self, widget: Any, text: str) -> None:
      """!Types into a field, or into a box of several lines, and leaves it.
      @param widget  the field
      @param text    the text
      @return None
      """
      if hasattr(widget, "setPlainText"):
         widget.setPlainText(text)
      else:
         self.type(widget, text)

   def choose(self, combo: Any, text: str) -> None:
      """!Chooses an entry, or types one where that is possible.
      @param combo  the combo
      @param text   the entry
      @return None
      """
      if combo.findText(text) < 0 and combo.isEditable():
         combo.setCurrentText(text)
         combo.activated.emit(combo.currentIndex())
      else:
         self.pick(combo, text)

   def select(self, rows: Any, which: int | str) -> None:
      """!Selects a row.
      @param rows   a list, a table or a tree
      @param which  its place, or a text in it
      @return None
      """
      if hasattr(rows, "topLevelItemCount"):
         items = [rows.topLevelItem(i) for i in range(rows.topLevelItemCount())]
         while isinstance(which, str) and items:
            item = items.pop(0)
            if which in (item.text(c) for c in range(rows.columnCount())):
               rows.setCurrentItem(item)
               return
            items += [item.child(i) for i in range(item.childCount())]
         if isinstance(which, str):
            raise KeyError(f"no row {which}")
         rows.setCurrentItem(items[which])
         return
      if isinstance(which, str):
         is_table = hasattr(rows, "rowCount")
         texts = ([[rows.item(r, c).text() if rows.item(r, c) else "" for c in range(rows.columnCount())]
                   for r in range(rows.rowCount())] if is_table else
                  [[rows.item(r).text()] for r in range(rows.count())])
         which = next(i for i, row in enumerate(texts) if which in row)
      if hasattr(rows, "selectRow"):
         rows.selectRow(which)
         if rows.currentRow() != which:
            rows.setCurrentCell(which, 0)
      else:
         rows.setCurrentRow(which)


class Steps:
   """!Steps of one page in both editors. Each compares every saved file."""

   def __init__(self, pair: Pair) -> None:
      """!Takes the windows.
      @param pair  the two windows; the Python one an AnsweredWindow
      """
      ## The windows.
      self.pair = pair
      ## Whether both take back the same at the end: not where the native editor follows the file changed last.
      self.undoes = True
      ## Whether the page is the Battle page, which has a tree of panels instead of tabs.
      self.is_battle = type(pair.python.window).__name__ == "BattleWindow"

   def show(self, panel: str) -> None:
      """!Shows a tab in both.
      @param panel  the id of its panel
      @return None
      """
      self.pair.python.show(panel)
      if self.is_battle:
         self.pair.native.show(panel)
         return
      self.pair.native.panel = ""
      self.pair.native.send(id="tabs", value=f"tab{TAB_MARK}{panel}")
      self.pair.native.panel = panel

   def do(self, name: str, python: Callable[[Any], Any], native: dict[str, Any] | Callable[[Any], Any],
          answer: Answer = NOTHING) -> bool:
      """!One step.
      @param name    what it is
      @param python  what it is in the Python window
      @param native  the native element's id ("on") and what is done with it, or a callable with the native window
      @param answer  what the questions are answered with
      @return True when both did the same
      """
      def first(window: AnsweredWindow) -> None:
         """!The Python editor's part.
         @param window  the window
         @return None
         """
         window.answers, window.told = list(answer[0]), []
         python(window)
         window.settle()

      def second(window: Any) -> None:
         """!The native editor's part.
         @param window  the window
         @return None
         """
         if callable(native):
            native(window)
         else:
            window.use(native["on"], **{key: value for key, value in native.items() if key != "on"})
         fields = answer[1]
         for values in fields if isinstance(fields, list) else [] if fields is None else [fields]:
            window.answer(**values)
      good = self.pair.do(name, first, second)
      if os.environ.get("PANELS_TOLD") and self.pair.python.told:
         print(f"      python: {self.pair.python.told}\n      native: {self.pair.native.last.get('status')}")
      return good

   @staticmethod
   def key_of(window: Any, element: str, which: int | str) -> str:
      """!The key of a native row.
      @param window   the native window
      @param element  the list's id
      @param which    its place, its key or a text in it
      @return the key
      """
      rows = window.element(element)["rows"]
      if isinstance(which, int):
         return rows[which]["key"]
      keys = [row["key"] for row in rows]
      return which if which in keys else next(row["key"] for row in rows if which in row["cells"])

   @staticmethod
   def choice_of(window: Any, element: str, text: str) -> str:
      """!The key of a native choice.
      @param window   the native window
      @param element  the choice's id
      @param text     what the entry says
      @return its key, or the text where no entry says it
      """
      shown = window.element(element)
      return dict(zip(reversed(shown["choices"]), reversed(shown["keys"]))).get(text, text)

   def pick(self, way: str, element: str, text: str) -> bool:
      """!Chooses an entry of a list that drops down.
      @param way      the Python widget
      @param element  the native id
      @param text     the entry
      @return True when both did the same
      """
      return self.do(f"{element} {text!r}", lambda w: w.choose(w.find(way), text),
                     lambda n: n.use(element, value=self.choice_of(n, element, text)))

   def number(self, way: str, element: str, value: int) -> bool:
      """!Sets a number.
      @param way      the Python widget
      @param element  the native id
      @param value    the number
      @return True when both did the same
      """
      return self.do(f"{element} {value}", lambda w: w.step(w.find(way), value), {"on": element, "value": str(value)})

   def write(self, way: str, element: str, text: str) -> bool:
      """!Types into a field and leaves it.
      @param way      the Python widget
      @param element  the native id
      @param text     the text
      @return True when both did the same
      """
      return self.do(f"{element} {text!r}", lambda w: w.write(w.find(way), text), {"on": element, "value": text})

   def tick(self, way: str, element: str, on: bool) -> bool:
      """!Ticks a box that is not ticked, or clears it.
      @param way      the Python widget
      @param element  the native id
      @param on       ticked
      @return True when both did the same
      """
      def click(window: AnsweredWindow) -> None:
         """!Clicks the box.
         @param window  the window
         @return None
         """
         box = window.find(way)
         if not box.isEnabled() or box.isChecked() == on:
            raise KeyError(f"{way} is off, or already so")
         box.click()
      return self.do(f"{element} {on}", click, {"on": element, "value": "true" if on else "false"})

   def press(self,
             way: str,
             element: str,
             texts: Iterable[Any] = (),
             fields: dict[str, Any] | list[dict[str, Any]] | None = None) -> bool:
      """!Presses a button and answers what it asks.
      @param way      the Python button, or its text
      @param element  the native id
      @param texts    the answers in the Python editor
      @param fields   the answers in the native one, by field
      @return True when both did the same
      """
      return self.do(f"{element} {list(texts) or ''}", lambda w: w.press(way), {
         "on": element,
         "press": True
      }, (texts, fields))

   def row(self, way: str, element: str, which: int | str, native: int | str | None = None) -> bool:
      """!Selects a row.
      @param way      the Python widget
      @param element  the native id
      @param which    its place or a text in it
      @param native   the same in the native list, where it is another
      @return True when both did the same
      """
      there = which if native is None else native
      return self.do(f"{element} row {which}", lambda w: w.select(w.find(way), which),
                     lambda n: n.use(element, value=self.key_of(n, element, there)))

   def cell(self, way: str, element: str, row: int, column: int, text: str, native: int | None = None) -> bool:
      """!Types into a cell, or chooses in it where it holds a widget.
      @param way      the Python table
      @param element  the native id
      @param row      the row's place
      @param column   the column's place
      @param text     the text
      @param native   the native column, where it is another
      @return True when both did the same
      """
      def write(window: AnsweredWindow) -> None:
         """!Writes it.
         @param window  the window
         @return None
         """
         table = window.find(way)
         held = table.cellWidget(row, column) if hasattr(table, "cellWidget") else None
         if held is None:
            table.item(row, column).setText(text)
         elif hasattr(held, "setValue"):
            window.step(held, int(text))
         elif hasattr(held, "findText"):
            window.choose(held, text)
         else:
            window.type(held, text)
      return self.do(f"{element} cell {row},{column} {text!r}", write, lambda n: n.use(
         element, edit=[self.key_of(n, element, row), column if native is None else native, text]))

   def check_row(self, way: str, element: str, row: int, on: bool) -> bool:
      """!Ticks a row of a list.
      @param way      the Python list
      @param element  the native id
      @param row      the row's place
      @param on       ticked
      @return True when both did the same
      """
      return self.do(f"{element} tick {row} {on}", lambda w: w.tick(w.find(way).item(row), on),
                     lambda n: n.use(element, tick=[self.key_of(n, element, row), on]))

   def same_text(self, name: str, python: Callable[[Any], str], element: str) -> bool:
      """!Compares what both show.
      @param name     what it is
      @param python   the text in the Python window
      @param element  the native text's id
      @return True when they say the same
      """
      first, second = python(self.pair.python), self.pair.native.element(element)["label"]
      first, second = (text.replace(str(root), "GAME")
                       for text, root in zip((first, second), self.pair.roots.values()))
      self.pair.count += 1
      self.pair.same += first == second
      if first != second:
         print(f"DIFFERENT text {name}:\n      python: {first}\n      native: {second}")
      return first == second

   def same_rows(self, name: str, way: str, element: str) -> bool:
      """!Compares the cells of a table.
      @param name     what it is
      @param way      the Python table
      @param element  the native one's id
      @return True when they show the same
      """
      table = self.pair.python.find(way)
      first = [[table.item(r, c).text() if table.item(r, c) else "" for c in range(table.columnCount())]
               for r in range(table.rowCount())]
      second = [row["cells"] for row in self.pair.native.element(element)["rows"]]
      self.pair.count += 1
      self.pair.same += first == second
      if first != second:
         at = next((i for i, (a, b) in enumerate(zip(first, second)) if a != b), min(len(first), len(second)))
         print(f"DIFFERENT rows of {name} ({len(first)}, {len(second)}), from {at}:\n      python: {first[at:at + 2]}\n"
               f"      native: {second[at:at + 2]}")
      return first == second


## A case: (what makes the game, the native page, what opens the Python window, the steps).
Case = tuple[Callable[[Path], Path], str, Callable[[Path], Any], Callable[[Steps], None]]


def started(said: str | None) -> tuple[argparse.Namespace, Any]:
   """!Reads the arguments every drive takes and starts Qt without a screen.
   @param said  what the program does
   @return (the arguments, the application, which has to be kept)
   """
   parser = argparse.ArgumentParser(description=said)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--driver", type=Path, required=True)
   parser.add_argument("--work", type=Path)
   parser.add_argument("cases", nargs="*")
   args = parser.parse_args()
   args.work = args.work or Path(tempfile.mkdtemp(prefix="capsule_drive_"))
   os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
   sys.path[:0] = [str(args.toolkit / "editor"), str(args.toolkit / "editor" / "tests")]
   from PySide6 import QtCore, QtWidgets
   QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                            str(args.work / "settings"))
   return args, QtWidgets.QApplication([])


def run_cases(said: str | None, cases: dict[str, Case], window: type[AnsweredWindow] = AnsweredWindow) -> int:
   """!Runs the cases the arguments name, or all.
   @param said    what the program does
   @param cases   the cases by name
   @param window  how the Python window is driven
   @return 1 when something differs
   """
   args, app = started(said)
   count = same = changed = 0
   for name in args.cases or cases:
      make, page, opened, steps = cases[name]
      pair = Pair(args.work, name, args.driver, make, page, opened, window)
      driven = Steps(pair)
      steps(driven)
      if driven.undoes:
         pair.undo_all(UNDO_STEPS)
      pair.close()
      print(f"{name}: {pair.same} of {pair.count} steps do the same ({pair.changed} changed a file)")
      count, same, changed = count + pair.count, same + pair.same, changed + pair.changed
   print(f"{same} of {count} steps do the same ({changed} changed a file)")
   del app
   return int(same != count)
