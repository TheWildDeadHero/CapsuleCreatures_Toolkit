"""!The Bestiary panel's Research tab: the bestiary's research function (core.bestiary, D-52). Each task names an
event the engine counts (a recruit, a foe defeated, a transformation or form change, a move used, a foe seen), the
save counter of the entry it raises, the steps that give points and, optionally, the move it counts and the entries
it is one of; the levels are the points each research level needs (a reveal rule may ask for one:
research_level>=N). A preview shows an entry's tasks, points and level at some counter values, as the engine counts
them. Every action is a `capsule-studio bestiary PROJECT research ...` command too.
"""
from __future__ import annotations

from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from PySide6 import QtCore, QtWidgets

from capsule_studio.core import bestiary as bs
from capsule_studio.core.document import DocumentError
from capsule_studio.ui.panes import split_box
from capsule_studio.ui.widgets import button

if TYPE_CHECKING:
   from .panel import BestiaryPanel

## The tasks table's columns.
TASK_COLUMNS = ["#", "Task", "Event", "Counter", "Steps", "Points", "Move", "Entries"]
## Its column of the name.
TASK_NAME_COLUMN = TASK_COLUMNS.index("Task")
## Its column of the event.
TASK_EVENT_COLUMN = TASK_COLUMNS.index("Event")
## Its column of the counter.
TASK_COUNTER_COLUMN = TASK_COLUMNS.index("Counter")
## Its column of the steps.
TASK_STEPS_COLUMN = TASK_COLUMNS.index("Steps")
## Its column of the points.
TASK_POINTS_COLUMN = TASK_COLUMNS.index("Points")
## Its column of the move.
TASK_MOVE_COLUMN = TASK_COLUMNS.index("Move")
## Its column of the entries.
TASK_ENTRIES_COLUMN = TASK_COLUMNS.index("Entries")
## The move field's word for every move.
ANY_MOVE_TEXT = "(any move)"
## The entries field's hint for every entry.
EVERY_ENTRY_HINT = "every entry (or a, b)"
## A new task's steps.
NEW_TASK_STEPS = [1]
## A new task's points per step.
NEW_TASK_POINTS = 10
## Name of a new task (a number follows when it is taken).
NEW_TASK_NAME = "task"
## The first number a new task's name takes after NEW_TASK_NAME.
FIRST_TASK_SUFFIX = 2
## Stretch of the task list column.
LIST_STRETCH = 1
## Stretch of the detail column.
DETAIL_STRETCH = 1


def _cell(text: str) -> QtWidgets.QTableWidgetItem:
   """!A read-only table cell.
   @param text  its text
   @return QTableWidgetItem
   """
   it = QtWidgets.QTableWidgetItem(text)
   it.setFlags(it.flags() & ~QtCore.Qt.ItemFlag.ItemIsEditable)
   return it


def _row(specs: list[tuple[str, Callable[[], object], str]]) -> QtWidgets.QHBoxLayout:
   """!A row of buttons.
   @param specs  (text, slot, tooltip) per button
   @return QHBoxLayout
   """
   row = QtWidgets.QHBoxLayout()
   for text, fn, tip in specs:
      row.addWidget(button(text, fn, tip or None))
   row.addStretch(1)
   return row


class ResearchTab(QtWidgets.QWidget):
   """!The research tasks and levels, with a preview of an entry's points and level."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## True while the widgets are filled.
      self._filling = False
      ## The task to choose at the next refresh (one just added, renamed or moved), or None.
      self._want = None
      ## One row per task.
      self.tasks = QtWidgets.QTableWidget(0, len(TASK_COLUMNS))
      self.tasks.setHorizontalHeaderLabels(TASK_COLUMNS)
      self.tasks.verticalHeader().setVisible(False)
      self.tasks.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.NoEditTriggers)
      self.tasks.setSelectionBehavior(QtWidgets.QAbstractItemView.SelectionBehavior.SelectRows)
      self.tasks.setSelectionMode(QtWidgets.QAbstractItemView.SelectionMode.SingleSelection)
      self.tasks.horizontalHeader().setStretchLastSection(True)
      self.tasks.currentCellChanged.connect(lambda *_a: self._task_chosen())
      ## Declares the research function when the bestiary has none.
      self.add_fn_button = button("Add research function", lambda: self.add_research(),
                                  "Tasks whose counters the engine raises on events, and research levels")
      ## The points each level needs ("10, 30, 60").
      self.levels = QtWidgets.QLineEdit()
      self.levels.setPlaceholderText("points of level 1, 2, ... rising (a, b, c)")
      left = QtWidgets.QVBoxLayout()
      left.addWidget(QtWidgets.QLabel("Tasks (an event raises the entry's counter; each step reached gives its "
                                      "points)"))
      left.addWidget(self.tasks, 1)
      left.addLayout(_row([("Add task", lambda: self.add_task(), "A task counting foes seen, on the first counter"),
                           ("Remove", lambda: self.remove_task(), "Its counter stays"),
                           ("Up", lambda: self.move_task(-1), ""), ("Down", lambda: self.move_task(1), "")]))
      levels = QtWidgets.QFormLayout()
      levels.addRow("Levels", self.levels)
      left.addLayout(levels)
      left.addLayout(_row([("Apply levels", lambda: self.set_levels(), "Store the points each level needs")]))
      left.addWidget(self.add_fn_button)
      ## The chosen task's name.
      self.name_box = QtWidgets.QLineEdit()
      ## What raises it.
      self.event_box = QtWidgets.QComboBox()
      ## Its counter (a save number parameter).
      self.counter = QtWidgets.QComboBox()
      ## Its steps ("1, 2, 5").
      self.steps = QtWidgets.QLineEdit()
      self.steps.setPlaceholderText("the counter's values, rising (a, b)")
      ## Its points ("10" or "10, 20").
      self.points = QtWidgets.QLineEdit()
      self.points.setPlaceholderText("a number for every step, or one per step")
      ## The move a move_used task counts.
      self.move_box = QtWidgets.QComboBox()
      self.move_box.setEditable(True)
      ## The entries it is one of ("a, b"; empty: every entry).
      self.entries = QtWidgets.QLineEdit()
      self.entries.setPlaceholderText(EVERY_ENTRY_HINT)
      form = QtWidgets.QFormLayout()
      for label, w in (("Name", self.name_box), ("Event", self.event_box), ("Counter", self.counter),
                       ("Steps", self.steps), ("Points", self.points), ("Move", self.move_box),
                       ("Entries", self.entries)):
         form.addRow(label, w)
      ## The preview's entry.
      self.preview_entry = QtWidgets.QComboBox()
      self.preview_entry.currentIndexChanged.connect(lambda _i: self._fill_preview())
      ## The preview's counter values ("met=2, defeated=3").
      self.counter_values = QtWidgets.QLineEdit()
      self.counter_values.setPlaceholderText("COUNTER=N, ...")
      self.counter_values.editingFinished.connect(lambda: self._fill_preview())
      ## The entry's tasks, points and level at those values.
      self.preview = QtWidgets.QLabel()
      self.preview.setWordWrap(True)
      ## Why there is nothing to edit.
      self.note = QtWidgets.QLabel()
      self.note.setWordWrap(True)
      right = QtWidgets.QVBoxLayout()
      right.addWidget(QtWidgets.QLabel("The chosen task"))
      right.addLayout(form)
      right.addLayout(_row([("Apply", lambda: self.apply(), "Store the task's settings")]))
      preview = QtWidgets.QFormLayout()
      preview.addRow("Preview: entry", self.preview_entry)
      preview.addRow("Counters", self.counter_values)
      right.addLayout(preview)
      right.addWidget(self.preview)
      right.addStretch(1)
      right.addWidget(self.note)
      layout = QtWidgets.QHBoxLayout(self)
      for part, stretch in ((left, LIST_STRETCH), (right, DETAIL_STRETCH)):
         box = QtWidgets.QWidget()
         box.setLayout(part)
         layout.addWidget(box, stretch)
      split_box(layout)   # tasks and levels | the chosen task and the preview

   def chosen(self) -> str | None:
      """!The chosen task.
      @return its name, or None
      """
      row = self.tasks.currentRow()
      it = self.tasks.item(row, TASK_NAME_COLUMN) if 0 <= row < self.tasks.rowCount() else None
      return it.text() if it is not None else None

   def move_names(self) -> list[str]:
      """!The battle manifest's moves (a move_used task's choices).
      @return names ([] without a battle manifest, or when it cannot be read)
      """
      b = self.page.bestiary()
      if b is None or b.battle_path() is None:
         return []
      try:
         return bs.compiler().battle_move_names(b.battle_path(), None, b._sources()) or []
      except bs.compiler().ManifestError:
         return []

   def refresh(self) -> None:
      """!Fills the tasks, the levels, the chosen task and the preview.
      @return None
      """
      b = self.page.bestiary()
      keep = self._want if self._want is not None else self.chosen()
      self._want = None
      self._filling = True
      has = b is not None and b.research_function() is not None
      tasks = b.research_tasks() if b is not None else []
      self.add_fn_button.setVisible(b is not None and not has)
      self.tasks.setRowCount(len(tasks))
      for row, x in enumerate(tasks):
         self.tasks.setItem(row, 0, _cell(str(row + 1)))
         for col, text in ((TASK_NAME_COLUMN, x.get("name")), (TASK_EVENT_COLUMN, x.get(bs.TASK_EVENT)),
                           (TASK_COUNTER_COLUMN, x.get(bs.TASK_COUNTER)),
                           (TASK_STEPS_COLUMN, bs.format_numbers(x.get(bs.TASK_STEPS))),
                           (TASK_POINTS_COLUMN, bs.format_numbers(x.get(bs.TASK_POINTS))),
                           (TASK_MOVE_COLUMN, x.get(bs.TASK_MOVE) or ""),
                           (TASK_ENTRIES_COLUMN, ", ".join(map(str, x.get(bs.TASK_ENTRIES) or [])))):
            self.tasks.setItem(row, col, _cell(str(text) if text is not None else ""))
      names = [x.get("name") for x in tasks]
      if names:
         self.tasks.setCurrentCell(names.index(keep) if keep in names else 0, 0)
      self.levels.setText(bs.format_numbers(b.research_levels()) if b is not None else "")
      self.event_box.clear()
      self.event_box.addItems(bs.task_events() if b is not None else [])
      self.counter.clear()
      self.counter.addItems([str(n) for n in b.counters()] if b is not None else [])
      self.move_box.clear()
      self.move_box.addItems([ANY_MOVE_TEXT] + self.move_names())
      before = self.preview_entry.currentText()
      self.preview_entry.clear()
      self.preview_entry.addItems(b.entry_keys() if b is not None else [])
      if before in (b.entry_keys() if b is not None else []):
         self.preview_entry.setCurrentText(before)
      self._filling = False
      self.note.setText("" if has or b is None else
                        "The bestiary declares no research function (Add research function).")
      self._fill_task()
      self._fill_preview()

   def _task_chosen(self) -> None:
      """!Another task was chosen: its form, and no task waits to be chosen at the next refresh.
      @return None
      """
      if not self._filling:
         self._want = None
      self._fill_task()

   def _fill_task(self) -> None:
      """!Shows the chosen task's settings.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      name = self.chosen()
      x: dict[str, Any] = {}
      if b is not None and name is not None:
         try:
            x = b.task(name)
         except DocumentError:
            x = {}
      self.name_box.setText(str(x.get("name", "")))
      self.event_box.setCurrentText(str(x.get(bs.TASK_EVENT, "")))
      self.counter.setCurrentText(str(x.get(bs.TASK_COUNTER, "")))
      self.steps.setText(bs.format_numbers(x.get(bs.TASK_STEPS)))
      self.points.setText(bs.format_numbers(x.get(bs.TASK_POINTS)))
      self.move_box.setCurrentText(str(x.get(bs.TASK_MOVE) or ANY_MOVE_TEXT))
      self.entries.setText(", ".join(map(str, x.get(bs.TASK_ENTRIES) or [])))

   def counter_values_now(self) -> dict[str, int]:
      """!The preview's counter values.
      @return {counter: value}
      """
      out: dict[str, int] = {}
      for part in bs.split_names(self.counter_values.text()):
         name, _, n = part.partition("=")
         try:
            out[name.strip()] = int(n.strip(), 0)
         except ValueError:
            raise DocumentError(f"{part!r}: COUNTER=N with a whole number") from None
      return out

   def _fill_preview(self) -> None:
      """!Shows the preview entry's tasks, points and level at the preview's counter values.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      key = self.preview_entry.currentText()
      if b is None or not key:
         self.preview.setText("")
         return
      try:
         view = b.research_preview(key, self.counter_values_now())
      except DocumentError as e:
         self.preview.setText(str(e))
         return
      if view is None:
         self.preview.setText(f"Not computed: {b.error() or 'no research function'}")
         return
      lines = [f"{x.task}: {x.counter} {x.value}, steps {x.reached} of {x.steps}, {x.points} points"
               for x in view.tasks] or ["No task is the entry's."]
      lines.append(f"{view.points} points: level {view.level} of {len(view.levels)}")
      self.preview.setText("\n".join(lines))

   def _form(self) -> dict[str, Any]:
      """!The form's task settings.
      @return {"name", "event", "counter", "steps", "points", "move" ("": any), "entries" ([]: every entry)}
      @throws DocumentError when a number field does not read
      """
      move = self.move_box.currentText().strip()
      return {"name": self.name_box.text().strip(), "event": self.event_box.currentText(),
              "counter": self.counter.currentText(), "steps": bs.parse_numbers(self.steps.text(), "steps"),
              "points": bs.parse_points(self.points.text()), "move": "" if move in ("", ANY_MOVE_TEXT) else move,
              "entries": bs.split_names(self.entries.text())}

   def apply(self) -> bool:
      """!Stores the chosen task's settings.
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Research task", "task")
      try:
         f = self._form()
      except DocumentError as e:
         self.page.host.show_status(f"Research task: {e}")
         return False
      ok = self.page.run_change("Research task", lambda b: bs.set_task(
         b, name, f["name"] or None, f["event"] or None, f["counter"] or None, f["steps"], f["points"], f["move"],
         f["entries"]))
      if ok:
         self._want = f["name"] or name
      return ok

   def add_task(self, name: str | None = None, event: str | None = None, counter: str | None = None) -> bool:
      """!Adds a task after the last (seen on the first counter no task uses, a step at 1 giving 10 points, unless
      given).
      @param name     its name, or None: a free one
      @param event    what raises it, or None: seen
      @param counter  its counter, or None: the first save number parameter no task counts
      @return True when it went through
      """
      b = self.page.bestiary()
      if b is None or b.research_function() is None:
         return self.page.why("Add task")
      used = {x.get(bs.TASK_COUNTER) for x in b.research_tasks()}
      counters = [c for c in b.counters() if c not in used]   # a counter of its own (no task of an entry shares one)
      if counter is None and not counters:
         self.page.host.show_status("Add task: every counter has a task (declare a save number parameter for it: "
                                    "Parameters tab)")
         return False
      taken = b.task_names()
      if name is None:
         name, k = NEW_TASK_NAME, FIRST_TASK_SUFFIX
         while name in taken:
            name, k = f"{NEW_TASK_NAME}{k}", k + 1
      task, raised_by, counted = name, event or bs.task_events()[-1], counter or counters[0]
      ok = self.page.run_change("Add research task", lambda b: bs.add_task(b, task, raised_by, counted,
                                                                           NEW_TASK_STEPS, NEW_TASK_POINTS))
      if ok:
         self._want = name
      return ok

   def remove_task(self) -> bool:
      """!Removes the chosen task.
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Remove task", "task")
      return self.page.run_change("Remove research task", lambda b: bs.remove_task(b, name))

   def move_task(self, delta: int) -> bool:
      """!Moves the chosen task.
      @param delta  -1 up, 1 down
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Move task", "task")
      ok = self.page.run_change("Move research task", lambda b: bs.move_task(b, name, delta))
      if ok:
         self._want = name
      return ok

   def set_levels(self, text: str | None = None) -> bool:
      """!Stores the points each level needs.
      @param text  "10, 30, 60", or None: the levels field's
      @return True when it went through
      """
      try:
         levels = bs.parse_numbers(self.levels.text() if text is None else text, "levels")
      except DocumentError as e:
         self.page.host.show_status(f"Research levels: {e}")
         return False
      return self.page.run_change("Research levels", lambda b: bs.set_levels(b, levels))

   def add_research(self) -> bool:
      """!Declares the research function (no task, no level).
      @return True when it went through
      """
      return self.page.run_change("Add research function",
                                  lambda b: bs.add_function(b, bs.DEFAULT_RESEARCH_NAME, bs.RESEARCH_KIND))
