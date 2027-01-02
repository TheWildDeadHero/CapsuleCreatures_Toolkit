"""!The form of the Bench page: the Python page's own functions with controls that only hold their values, so no Qt is
needed.
"""
from __future__ import annotations

import copy
import random
import sys
import types
from functools import cache
from typing import Any

from . import damage, game
from .arguments import number
from .edit_table import Call

COLUMNS = {"parties": "PARTY_COLUMNS", "members": "MEMBER_COLUMNS", "pokes": "POKE_COLUMNS"}
U32_MAX = 0xFFFFFFFF
CELLS = ("", "-", "5", " 7 ", "x", "Strike, Fireball", "a,-, b", "attack +2, defence -1", "ep 5, uses 3/3/1", "ep 5/",
         "attack", "burn", "ai")
CHOICES = ("first\nrun", "first | move 2 @0", "jump", "", "\n")
ANSWERS = ("learn_move 0", "choice a", "", "choice 2\n\n")


# -- controls without Qt ----------------------------------------------------------------------------------------------

class Control:
   """!A control that holds a value: a text, a number, a check, a choice or a table's cells."""

   def __init__(self, low: int = 0, high: int = 0) -> None:
      """!Starts empty.
      @param low   the least number
      @param high  the largest number
      """
      self.value: Any = None
      self.low, self.high, self.on = low, high, True
      self.cells: list[list[str]] = []

   def __getattr__(self, name: str) -> Any:
      """!What only a window needs does nothing."""
      return lambda *_a, **_k: None


def _reads(control: Any) -> Any:
   """!Gives a page's controls the functions the page calls."""
   def item(r: int, c: int) -> Any:
      """!A cell."""
      return types.SimpleNamespace(text=lambda: control.cells[r][c])

   def rows(count: int) -> None:
      """!Empties a table."""
      control.cells = [[""] * 20 for _ in range(count)]

   def put(r: int, c: int, cell: Any) -> None:
      """!Fills a cell."""
      control.cells[r][c] = cell.given

   control.text = control.toPlainText = control.currentText = lambda: control.value or ""
   control.isChecked = lambda: bool(control.value)
   control.setText = control.setPlainText = lambda text: setattr(control, "value", text)
   control.item, control.rowCount, control.setRowCount = item, lambda: len(control.cells), rows
   control.setItem = put
   control.minimum = lambda: control.low
   return control


class _Any(type):
   """!A class that has every member, each a class like it."""

   def __getattr__(cls, name: str) -> Any:
      """!Any member."""
      if name.startswith("__"):
         raise AttributeError(name)
      return _Any(name, (_Made,), {})


class _Made:
   """!An object of such a class."""

   def __init__(self, *given: Any, **_named: Any) -> None:
      """!Keeps the first argument: a cell's text."""
      self.given = given[0] if given else None


class _Module(types.ModuleType):
   """!A module of such classes."""

   def __getattr__(self, name: str) -> Any:
      """!Any class."""
      if name.startswith("__"):
         raise AttributeError(name)
      return _Any(name, (_Made,), {})


@cache
def _page() -> Any:
   """!The Python page's module."""
   for name in ("PySide6", "PySide6.QtCore", "PySide6.QtGui", "PySide6.QtWidgets"):
      sys.modules.setdefault(name, _Module(name))
   from capsule_studio.ui.editors.logic import bench_panel
   bench_panel.set_enabled = lambda control, on: setattr(control, "on", on)
   bench_panel.is_enabled = lambda control: control.on
   bench_panel.set_combo = lambda c, _items, value: setattr(c, "value", None if value is None else str(value))
   bench_panel.set_spin = _set_spin
   bench_panel.set_check = lambda control, on: setattr(control, "value", bool(on))
   return bench_panel


def _set_spin(control: Any, value: Any) -> None:
   """!Sets a number as a spin box does: it stays inside its range."""
   is_number = isinstance(value, int) and not isinstance(value, bool)
   control.value = min(max(value if is_number else control.low, control.low), control.high)


def form(project: Any, scenario: Any, party: int) -> Any:
   """!The page with a scenario in its form."""
   page = _page()

   class Form:
      """!What the page's functions need of it."""

      _names, _fill_table, _fill_members = (page.BenchPanel._names, page.BenchPanel._fill_table,
                                            page.BenchPanel._fill_members)
      _table_rows, _data_members = page.BenchPanel._table_rows, page.BenchPanel._data_members
      fill_form, read_form = page.BenchPanel.fill_form, page.BenchPanel.read_form
      add_row, remove_row = page.BenchPanel.add_row, page.BenchPanel.remove_row

      def __init__(self) -> None:
         """!Makes the controls."""
         for name in ("name_edit", "description_edit", "format_combo", "no_escape", "owner_texts", "weather_combo",
                      "party_table", "member_table", "member_label", "poke_table", "choices_edit", "answers_edit",
                      "stop_combo", "form_area", "form_error"):
            setattr(self, name, _reads(Control()))
         # The page's own limit of a seed is less than the bench's.
         self.seed_spin = _reads(Control(0, U32_MAX))
         self.weather_turns = _reads(Control(0, page.TURNS_MAX))
         self.stop_count = _reads(Control(1, page.COUNT_MAX))
         for spin in (self.seed_spin, self.weather_turns, self.stop_count):
            spin.__dict__["read"] = None
         self.trace_checks = {t: _reads(Control()) for t in page.bench.traces()}
         self.text_timer = types.SimpleNamespace(isActive=lambda: False)
         self.document = types.SimpleNamespace(data=scenario)
         self._party_row = party
         self.made = None
         self.host = types.SimpleNamespace(run_edit=lambda _label, _change, _doc: True, show_status=lambda _text: None)

      def project(self) -> Any:
         """!The battle data."""
         return project

      def scenario_doc(self) -> Any:
         """!The scenario."""
         return self.document

      def _show_problems(self, _data: Any) -> None:
         """!The problems are compared on their own."""

   made = Form()
   for spin in (made.seed_spin, made.weather_turns, made.stop_count):
      # A spin box has its value as a function.
      made.__dict__.update({name: _Number(c) for name, c in made.__dict__.items() if c is spin})
   made.fill_form()
   return made


class _Number:
   """!A number field: `value` is a function of it."""

   def __init__(self, control: Any) -> None:
      """!Wraps a control."""
      self.__dict__["control"] = control

   def value(self) -> int:
      """!Its number."""
      return self.control.value

   def __getattr__(self, name: str) -> Any:
      """!The rest is the control's."""
      return getattr(self.__dict__["control"], name)

   def __setattr__(self, name: str, value: Any) -> None:
      """!The rest is the control's."""
      setattr(self.__dict__["control"], name, value)


# -- what is compared -------------------------------------------------------------------------------------------------

TEXTS = {"name": "name_edit", "description": "description_edit", "format": "format_combo", "weather": "weather_combo",
         "choices": "choices_edit", "answers": "answers_edit", "stop_kind": "stop_combo"}
NUMBERS = {"seed": "seed_spin", "weather_turns": "weather_turns", "stop_count": "stop_count"}
CHECKS = {"no_escape": "no_escape", "owner_texts": "owner_texts"}
TABLES = {"parties": "party_table", "members": "member_table", "pokes": "poke_table"}


def change(rng: random.Random, project: Any) -> dict[str, Any]:
   """!Something a user does in the form."""
   what = rng.choice(["cell"] * 8 + list(TEXTS) + list(NUMBERS) + list(CHECKS) + ["trace"])
   if what == "cell":
      names = [n for key in ("parties", "species", "items", "statuses", "traits")
               for n in (e.get("name") for e in project.data_of(key).get(key, []) if isinstance(e, dict))
               if isinstance(n, str)]
      return {"what": what, "table": rng.choice(list(TABLES)), "row": rng.randint(0, 2), "column": rng.randint(0, 10),
              "text": rng.choice(names) if names and rng.random() < 0.5 else rng.choice(CELLS)}
   if what in NUMBERS:
      return {"what": what, "number": rng.choice((1, 3, 200))}
   if what in CHECKS:
      return {"what": what, "on": rng.random() < 0.5}
   if what == "trace":
      return {"what": what, "text": rng.choice(("rng", "vm", "events")), "on": rng.random() < 0.5}
   texts = {"choices": CHOICES, "answers": ANSWERS, "stop_kind": ("end", "turns", "steps"),
            "format": ("(default)", "Single", "x"), "weather": ("(none)", "rain", "x")}
   return {"what": what, "text": rng.choice(texts.get(what, ("", " a b ", "duel")))}


def _apply(page: Any, given: dict[str, Any]) -> None:
   """!Makes a change in the page's controls."""
   what = given["what"]
   if what == "cell":
      table = getattr(page, TABLES[given["table"]])
      # A locked table takes nothing.
      columns = len(getattr(_page().bench, COLUMNS[given["table"]]))
      if given["row"] < len(table.cells) and given["column"] < columns and table.on:
         table.cells[given["row"]][given["column"]] = given["text"]
   elif what in NUMBERS:
      _set_spin(getattr(page, NUMBERS[what]).control, given["number"])
   elif what in CHECKS:
      getattr(page, CHECKS[what]).value = given["on"]
   elif what == "trace":
      page.trace_checks[given["text"]].value = given["on"]
   else:
      getattr(page, TEXTS[what]).value = given["text"]


def read(project: Any, given: dict[str, Any]) -> Any:
   """!The scenario the form stands for after some changes."""
   page = form(project, copy.deepcopy(given["scenario"]), given["party"])
   for one in given["changes"]:
      _apply(page, one)
   return page.read_form()


def rows(project: Any, given: dict[str, Any]) -> Any:
   """!The scenario with a row more or less in a table; nothing when that can't be."""
   bench = _page().bench
   page = form(project, copy.deepcopy(given["scenario"]), given["party"])
   page.__dict__["host"].run_edit = lambda _label, edit, _doc: bool(edit()) or True
   table = getattr(page, TABLES[given["table"]])
   table.currentRow = lambda: given["row"]
   kept = bench.set_scenario
   made = []
   bench.set_scenario = lambda _doc, data: made.append(data)
   try:
      if given["adds"]:
         page.add_row(given["table"])
      else:
         page.remove_row(given["table"])
   finally:
      bench.set_scenario = kept
   return made[0] if made else None


def whole(rng: random.Random, project: Any) -> Any:
   """!A test battle."""
   made = game.scenario(rng, {**project.battle.data, **project.structure.data}, [], [])
   if rng.random() < 0.3:
      made["pokes"] = [{"party": 0, "member": 0, "counters": {"confusion": 2}, "odd": 1}]
   return made


def odd(rng: random.Random, project: Any) -> Any:
   """!A test battle, now and then damaged."""
   made = whole(rng, project)
   if rng.random() < 0.3:
      damage.damage(rng, made)
      # A text there is taken for a list of its letters by the Python page; the port shows none.
      for key in ("choices", "answers"):
         if not isinstance(made.get(key, []), list):
            made.pop(key)
   return made


CALLS = [
   Call("bench.form", {"scenario": odd, "party": number(0, 2),
                       "changes": lambda r, p: [change(r, p) for _ in range(r.randint(0, 4))]}, runs=read, weight=8),
   Call("bench.form_rows", {"scenario": whole, "party": number(0, 2), "row": number(0, 2),
                            "table": lambda r, _p: r.choice(list(TABLES)), "adds": lambda r, _p: r.random() < 0.5},
        runs=rows, weight=3)]
