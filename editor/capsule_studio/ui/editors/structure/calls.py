"""!The Contacts page: the structure manifest's "calls", the contact lists and the call methods.

The Contact lists box adds, removes, orders and renames the lists and edits the one it shows: its label, how many
contacts it holds and what may join it. The Events box names the scripts that start when a call rings and when a
contact arrives or is lost. The Call methods box does the same for the methods: the list one reaches, whether a script
places the call or a contact calls (then the step effect of its checks), its condition, odds, fee and rest, whether an
answered contact sets out and arrives, and the changes a call writes into the contact's record. The line under it
shows a call to one species at a level, before anything is drawn. Every choice is the engine's or the structure's
(core.structure.calls); renames of what the section names follow into it on their own pages, and removals are refused
while it names them. The compile result shows at the bottom.
"""
from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore, QtWidgets

from ....core import battle
from ....core.structure import calls
from ...widgets import button, set_enabled
from ..battle_common import NONE_TEXT, STRUCTURE, BattlePanel, set_check, set_combo, set_spin

if TYPE_CHECKING:
   from ...panel import PanelHost

## What the page says above the boxes.
NOTE = ("A contact list keeps creatures outside the party and the boxes; a call method is a rule for reaching one of "
        "them. What they are (a phone, letters, a whistle) is the game's: scripts use them with `contact`. Values are "
        "numbers or expressions over the contact (callee), the first party member (caller), the call, the context "
        "values, flags and variables.")
## The labels of a method's values.
METHOD_LABELS = {calls.LABEL_KEY: "Label", calls.LIST_KEY: "Contact list", calls.DIRECTION_KEY: "Direction",
                 calls.CHECK_KEY: "Check (step effect)", calls.REQUIRES_KEY: "Condition", "odds": "Odds",
                 "out_of": "Odds out of", "fee": "Fee", "after": "Arrives after (steps)",
                 "arrive_odds": "Arrival odds", "arrive_out_of": "Arrival odds out of",
                 calls.REST_KEY: "Rest (steps)"}
## What an empty expression means, with an example.
METHOD_HINTS = {calls.REQUIRES_KEY: "(always) or e.g. callee.level >= 10", "odds": "(always) or e.g. 50 + calls",
                "fee": "(free) or e.g. callee.level * 10", "after": "(at once) or e.g. 200",
                "arrive_odds": "(always) or e.g. 90", calls.REST_KEY: "(none) or e.g. 100"}
## The same for what may join a list.
ACCEPTS_HINT = "(every creature) or e.g. alike < 2"
## The labels of the events.
EVENT_LABELS = {"ring": "A call rings", "arrive": "A contact arrived", "lose": "A contact was lost"}
## Columns of the changes' table.
CHANGE_COLUMNS = ["When", "Role", "New value"]
## The column that is edited in place.
VALUE_COLUMN = 2
## The table's height in pixels: a few changes, and the preview stays in sight.
TABLE_HEIGHT = 110
## Largest "out of" the spins offer (the engine's u16).
MAX_OUT_OF = 0xFFFF
## Largest level the preview offers (a record's byte).
MAX_LEVEL = 0xFF


class EntryBox(QtWidgets.QGroupBox):
   """!The top of a box that shows one entry of a kind: which one, its name, and add, remove, up and down.

   @var kind
   calls.LISTS_KEY or calls.METHODS_KEY.
   @var form
   The box's form (the panel adds the entry's values).
   """

   def __init__(self, panel: CallsPanel, kind: str, title: str) -> None:
      """!Builds the first rows.
      @param panel  the page
      @param kind   the entries' kind
      @param title  the box's title
      """
      super().__init__(title)
      self.kind = kind
      word = calls.KIND_WORDS[kind]
      ## The entry shown.
      self.which = QtWidgets.QComboBox()
      self.which.activated.connect(lambda _i: panel.refresh())
      ## Its name.
      self.name = QtWidgets.QLineEdit()
      self.name.editingFinished.connect(lambda: panel.name_edited(kind))
      ## Adds an entry.
      self.add_button = button("Add", lambda: panel.add(kind), f"Add a {word} after the others")
      ## Removes the one shown.
      self.remove_button = button("Remove", lambda: panel.remove(kind), f"Remove this {word}")
      ## Moves it up.
      self.up_button = button("Up", lambda: panel.move_entry(kind, -1), f"Move this {word} up")
      ## Moves it down.
      self.down_button = button("Down", lambda: panel.move_entry(kind, 1), f"Move this {word} down")
      row = QtWidgets.QHBoxLayout()
      for b in (self.add_button, self.remove_button, self.up_button, self.down_button):
         row.addWidget(b)
      self.form = QtWidgets.QFormLayout(self)
      self.form.addRow(word.capitalize(), self.which)
      self.form.addRow(row)
      self.form.addRow("Name", self.name)

   def shown(self) -> str | None:
      """!The entry shown.
      @return its name, or None without one
      """
      return self.which.currentText() or None

   def fill(self, names: list[str], ready: bool) -> str | None:
      """!Shows the entries' names.
      @param names  them, in order
      @param ready  whether one can be added
      @return the entry shown, or None without one
      """
      current = self.shown() if self.shown() in names else next(iter(names), None)
      set_combo(self.which, names, current)
      on = current is not None
      for w in (self.which, self.name, self.remove_button):
         w.setEnabled(on)
      self.add_button.setEnabled(ready and len(names) < calls.max_entries(self.kind))
      self.up_button.setEnabled(on and current != names[0])
      self.down_button.setEnabled(on and current != names[-1])
      self.name.setText(current or "")
      return current


class CallsPanel(BattlePanel):
   """!Contact lists and call methods.

   @var errors
   Compile result line.
   @var _filling
   True while the panel fills its own widgets.
   """

   ## The file the page edits: the structure manifest.
   manifest = STRUCTURE
   ## See EditorPanel.panel_id.
   panel_id = "calls"
   ## See EditorPanel.title.
   title = "Contacts"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the three boxes.
      @param host    PanelHost with a BattleProject
      @param parent  parent widget
      """
      super().__init__(host, parent)
      note = QtWidgets.QLabel(NOTE)
      note.setWordWrap(True)
      left = QtWidgets.QVBoxLayout()
      left.addWidget(self._build_lists())
      left.addWidget(self._build_events())
      left.addStretch(1)
      body = QtWidgets.QHBoxLayout()
      body.addLayout(left, 1)
      body.addWidget(self._build_methods(), 1)
      lay = QtWidgets.QVBoxLayout(self)
      lay.addWidget(note)
      lay.addLayout(body, 1)
      lay.addWidget(self.errors)

   # -- building ------------------------------------------------------------------------------------------------------

   def _field(self, slot: object, hint: str = "") -> QtWidgets.QLineEdit:
      """!A line that writes when it is left.
      @param slot  callable(text)
      @param hint  what it shows while it is empty
      @return the line edit
      """
      e = QtWidgets.QLineEdit()
      e.setPlaceholderText(hint)
      e.editingFinished.connect(lambda: None if self._filling or not e.isModified() else slot(e.text()))
      if hint:
         words = [f"{word}.ROLE" for word in calls.record_words()]
         e.setToolTip(", ".join([*words, *calls.call_words(), "flag.NAME", "var.NAME"]))
      return e

   def _build_lists(self) -> QtWidgets.QWidget:
      """!The contact lists.
      @return the box
      """
      ## The contact lists' box.
      self.lists = EntryBox(self, calls.LISTS_KEY, "Contact lists")
      ## The list's label.
      self.label = self._field(lambda text: self.set_list(calls.LABEL_KEY, text))
      self.label.setMaxLength(calls.max_label())
      ## The contacts it holds.
      self.capacity = QtWidgets.QSpinBox()
      self.capacity.setRange(1, calls.max_capacity())
      self.capacity.editingFinished.connect(
         lambda: None if self._filling else self.set_list(calls.CAPACITY_KEY, self.capacity.value()))
      ## What may join it.
      self.accepts = self._field(lambda text: self.set_list(calls.ACCEPTS_KEY, text), ACCEPTS_HINT)
      self.lists.form.addRow("Label", self.label)
      self.lists.form.addRow("Holds", self.capacity)
      self.lists.form.addRow("Accepts", self.accepts)
      return self.lists

   def _build_events(self) -> QtWidgets.QWidget:
      """!The events' scripts.
      @return the box
      """
      box = QtWidgets.QGroupBox("Events (scripts)")
      form = QtWidgets.QFormLayout(box)
      ## The events' script combos by event.
      self.scripts: dict[str, QtWidgets.QComboBox] = {}
      for event in calls.events():
         combo = QtWidgets.QComboBox()
         combo.activated.connect(lambda _i, e=event: self.set_script(e, self.scripts[e].currentText()))
         self.scripts[event] = combo
         form.addRow(EVENT_LABELS.get(event, event), combo)
      return box

   def _build_methods(self) -> QtWidgets.QWidget:
      """!The call methods: their values, their changes and the preview.
      @return the box
      """
      ## The call methods' box.
      self.methods = EntryBox(self, calls.METHODS_KEY, "Call methods")
      form = self.methods.form
      ## The widgets of a method's values by key.
      self.values: dict[str, QtWidgets.QWidget] = {}
      for key in calls.METHOD_ROWS:
         if key == calls.ARRIVES_KEY:
            w = QtWidgets.QCheckBox("An answered contact sets out and arrives")
            w.clicked.connect(lambda on, k=key: self.set_method(k, bool(on)))
            form.addRow(w)
         else:
            w = self._value_widget(key)
            form.addRow(METHOD_LABELS[key], w)
         self.values[key] = w
      ## The changes.
      self.changes = QtWidgets.QTableWidget(0, len(CHANGE_COLUMNS))
      self.changes.setHorizontalHeaderLabels(CHANGE_COLUMNS)
      self.changes.horizontalHeader().setStretchLastSection(True)
      self.changes.verticalHeader().setVisible(False)
      self.changes.setMaximumHeight(TABLE_HEIGHT)
      self.changes.setSelectionBehavior(QtWidgets.QAbstractItemView.SelectionBehavior.SelectRows)
      self.changes.itemChanged.connect(lambda item: self._change_edited(item))
      ## A new change's moment.
      self.moment = QtWidgets.QComboBox()
      ## Its role.
      self.role = QtWidgets.QComboBox()
      ## Its value.
      self.new_value = QtWidgets.QLineEdit()
      self.new_value.setPlaceholderText("e.g. callee.ROLE + 1")
      ## Adds it.
      self.add_change_button = button("Add", lambda: self.add_change(), "Add this change")
      ## Removes the selected one.
      self.remove_change_button = button("Remove", lambda: self.remove_change(), "Remove the selected change")
      row = QtWidgets.QHBoxLayout()
      for w in (self.moment, self.role):
         row.addWidget(w)
      row.addWidget(self.new_value, 1)
      buttons = QtWidgets.QHBoxLayout()
      for b in (self.add_change_button, self.remove_change_button):
         buttons.addWidget(b)
      buttons.addStretch(1)
      form.addRow(QtWidgets.QLabel("What a call writes into the contact's record"))
      form.addRow(self.changes)
      form.addRow(row)
      form.addRow(buttons)
      ## The species the preview calls.
      self.species = QtWidgets.QComboBox()
      self.species.activated.connect(lambda _i: self._show_preview())
      ## Its level.
      self.level = QtWidgets.QSpinBox()
      self.level.setRange(1, MAX_LEVEL)
      self.level.setValue(calls.PREVIEW_LEVEL)
      self.level.valueChanged.connect(lambda _v: None if self._filling else self._show_preview())
      ## The preview.
      self.preview = QtWidgets.QLabel()
      self.preview.setWordWrap(True)
      self.preview.setTextInteractionFlags(QtCore.Qt.TextInteractionFlag.TextSelectableByMouse)
      row = QtWidgets.QHBoxLayout()
      row.addWidget(self.species, 1)
      row.addWidget(QtWidgets.QLabel("level"))
      row.addWidget(self.level)
      form.addRow("A call to", row)
      form.addRow(self.preview)
      return self.methods

   def _value_widget(self, key: str) -> QtWidgets.QWidget:
      """!The widget of one of a method's values.
      @param key  one of calls.METHOD_ROWS
      @return a combo for a name, a spin for a number, else a line
      """
      if key in (calls.LIST_KEY, calls.DIRECTION_KEY, calls.CHECK_KEY):
         combo = QtWidgets.QComboBox()
         combo.activated.connect(lambda _i: self.set_method(key, combo.currentText()))
         return combo
      if key in calls.OUT_OF_ROWS:
         spin = QtWidgets.QSpinBox()
         spin.setRange(1, MAX_OUT_OF)
         spin.editingFinished.connect(lambda: None if self._filling else self.set_method(key, spin.value()))
         return spin
      e = self._field(lambda text: self.set_method(key, text), METHOD_HINTS.get(key, ""))
      if key == calls.LABEL_KEY:
         e.setMaxLength(calls.max_label())
      return e

   # -- reading -------------------------------------------------------------------------------------------------------

   def refresh(self) -> None:
      """!Re-reads the section.
      @return None
      """
      doc = self.battle_doc()
      self._filling = True
      try:
         self._fill_lists(doc)
         self._fill_methods(doc)
         species = [str(e.get("name")) for e in battle.entries(doc, "species")] if doc is not None else []
         set_combo(self.species, species, self.species.currentText() or next(iter(species), None))
      finally:
         self._filling = False
      set_enabled(self, doc is not None)
      self._show_preview()
      self.show_errors()

   def _fill_lists(self, doc: object) -> None:
      """!Shows the lists, the one selected and the events' scripts.
      @param doc  the battle Document, or None
      @return None
      """
      name = self.lists.fill(calls.names(doc, calls.LISTS_KEY), doc is not None)
      row = calls.list_row(doc, name) if name is not None else None
      for w in (self.label, self.capacity, self.accepts):
         w.setEnabled(row is not None)
      self.label.setText(row[calls.LABEL_KEY] if row else "")
      set_spin(self.capacity, row[calls.CAPACITY_KEY] if row else 1)
      self.accepts.setText(row[calls.ACCEPTS_KEY] if row else "")
      choices = [NONE_TEXT] + (calls.script_choices(doc) if doc is not None else [])
      for event, combo in self.scripts.items():
         set_combo(combo, choices, calls.script_of(doc, event) or NONE_TEXT)
         combo.setEnabled(row is not None)

   def _fill_methods(self, doc: object) -> None:
      """!Shows the methods, the one selected and its changes.
      @param doc  the battle Document, or None
      @return None
      """
      name = self.methods.fill(calls.names(doc, calls.METHODS_KEY), bool(calls.names(doc, calls.LISTS_KEY)))
      row = calls.method_row(doc, name) if name is not None else None
      arrives = row is not None and row[calls.ARRIVES_KEY]
      incoming = row is not None and row[calls.DIRECTION_KEY] == calls.incoming()
      # what the method as it is has no use for
      off = {**{k: arrives for k in calls.ARRIVAL_ROWS}, calls.CHECK_KEY: incoming, "fee": not incoming}
      for key, odds in calls.OUT_OF_ROWS.items():
         off[key] = off.get(key, True) and row is not None and row[odds] != ""
      choices = {calls.LIST_KEY: calls.names(doc, calls.LISTS_KEY), calls.DIRECTION_KEY: calls.directions(),
                 calls.CHECK_KEY: calls.step_choices(doc) if doc is not None else []}
      for key, w in self.values.items():
         w.setEnabled(row is not None and off.get(key, True))
         if isinstance(w, QtWidgets.QComboBox):
            set_combo(w, choices[key], (row[key] or None) if row else None)
         elif isinstance(w, QtWidgets.QSpinBox):
            set_spin(w, row[key] if row else calls.default_out_of())
         elif isinstance(w, QtWidgets.QCheckBox):
            set_check(w, arrives)
         elif isinstance(w, QtWidgets.QLineEdit):
            w.setText(row[key] if row else "")
      self._fill_changes(calls.changes(doc, name) if name is not None else [])
      moments = [m for m in calls.moments() if arrives or m not in calls.ARRIVAL_MOMENTS]
      roles = calls.role_choices(doc) if doc is not None else []
      for combo, names in ((self.moment, moments), (self.role, roles)):
         set_combo(combo, names, combo.currentText() if combo.currentText() in names else next(iter(names), None))
      # the table stays enabled: a disabled one does not scroll
      for w in (self.moment, self.role, self.new_value, self.add_change_button, self.remove_change_button):
         w.setEnabled(row is not None and bool(roles))

   def _fill_changes(self, rows: list[tuple[str, str, str]]) -> None:
      """!Shows the changes.
      @param rows  calls.changes()
      @return None
      """
      self.changes.blockSignals(True)
      self.changes.setRowCount(len(rows))
      for k, cells in enumerate(rows):
         for column, text in enumerate(cells):
            item = QtWidgets.QTableWidgetItem(text)
            if column != VALUE_COLUMN:
               item.setFlags(item.flags() & ~QtCore.Qt.ItemFlag.ItemIsEditable)
            self.changes.setItem(k, column, item)
      self.changes.blockSignals(False)

   def _show_preview(self) -> None:
      """!Shows a call of the method to the species chosen.
      @return None
      """
      doc, name, species = self.battle_doc(), self.methods.shown(), self.species.currentText()
      if doc is None or name is None or not species:
         self.preview.setText("")
         return
      record = calls.test_record(doc, species, self.level.value())
      made = calls.preview(doc, name, record, record, {"contacts": 1, "alike": 1})
      self.preview.setText("" if made is None else calls.preview_text(made))

   # -- editing -------------------------------------------------------------------------------------------------------

   def _edit(self, label: str, fn: object) -> bool:
      """!One edit; a refused one refreshes the page back.
      @param label  undo label
      @param fn     callable
      @return True when it went through
      """
      ok = self.edit(label, fn)
      if not ok:
         self.host.changed()
      return ok

   def box_of(self, kind: str) -> EntryBox:
      """!The box of a kind.
      @param kind  calls.LISTS_KEY or calls.METHODS_KEY
      @return the box
      """
      return self.lists if kind == calls.LISTS_KEY else self.methods

   def _edit_shown(self, kind: str, label: str, name: str, fn: object) -> bool:
      """!An edit after which the box shows an entry by its new name.
      @param kind   the entries' kind
      @param label  undo label
      @param name   the name
      @param fn     callable
      @return True when it went through
      """
      if not self._edit(label, fn):
         return False
      set_combo(self.box_of(kind).which, calls.names(self.battle_doc(), kind), name)
      self.refresh()
      return True

   def add(self, kind: str) -> bool:
      """!Adds an entry (its box shows it).
      @param kind  calls.LISTS_KEY or calls.METHODS_KEY
      @return True when it went through
      """
      doc = self.battle_doc()
      if doc is None or self._filling:
         return False
      name = calls.new_name(doc, kind)
      made = calls.add_list if kind == calls.LISTS_KEY else calls.add_method
      return self._edit_shown(kind, f"Add {calls.KIND_WORDS[kind]}", name, lambda: made(doc, name))

   def remove(self, kind: str) -> bool:
      """!Removes the entry shown.
      @param kind  calls.LISTS_KEY or calls.METHODS_KEY
      @return True when it went through
      """
      doc, name = self.battle_doc(), self.box_of(kind).shown()
      if doc is None or name is None:
         return False
      return self._edit(f"Remove {calls.KIND_WORDS[kind]}", lambda: calls.remove(doc, kind, name))

   def name_edited(self, kind: str) -> bool:
      """!The name's field was left: renames the entry shown; the methods and the game's scripts follow.
      @param kind  calls.LISTS_KEY or calls.METHODS_KEY
      @return True when it went through
      """
      box = self.box_of(kind)
      doc, name, new = self.battle_doc(), box.shown(), box.name.text().strip()
      if self._filling or not box.name.isModified() or doc is None or name is None or new == name:
         return False
      return self._edit_shown(kind, f"Rename {calls.KIND_WORDS[kind]}", new,
                              lambda: calls.rename(doc, kind, name, new))

   def move_entry(self, kind: str, delta: int) -> bool:
      """!Moves the entry shown up or down.
      @param kind   calls.LISTS_KEY or calls.METHODS_KEY
      @param delta  -1 up, +1 down
      @return True when it went through
      """
      doc, name = self.battle_doc(), self.box_of(kind).shown()
      if doc is None or name is None:
         return False
      return self._edit(f"Move {calls.KIND_WORDS[kind]}", lambda: calls.move(doc, kind, name, delta))

   def set_list(self, key: str, value: object) -> bool:
      """!Sets a value of the list shown.
      @param key    one of calls.LIST_ROWS
      @param value  the value
      @return True when it went through
      """
      doc, name = self.battle_doc(), self.lists.shown()
      if doc is None or self._filling or name is None or calls.list_row(doc, name)[key] == value:
         return False
      return self._edit(f"Contact list {key}", lambda: calls.set_list(doc, name, key, value))

   def set_method(self, key: str, value: object) -> bool:
      """!Sets a value of the method shown.
      @param key    one of calls.METHOD_ROWS
      @param value  the value
      @return True when it went through
      """
      doc, name = self.battle_doc(), self.methods.shown()
      if doc is None or self._filling or name is None or calls.method_row(doc, name)[key] == value:
         return False
      return self._edit(f"Call method {key}", lambda: calls.set_method(doc, name, key, value))

   def set_script(self, event: str, script: str) -> bool:
      """!Sets the script an event starts.
      @param event   one of calls.events()
      @param script  its name, or NONE_TEXT
      @return True when it went through
      """
      doc = self.battle_doc()
      chosen = "" if script == NONE_TEXT else script
      if doc is None or self._filling or calls.script_of(doc, event) == chosen:
         return False
      return self._edit(f"Calls {event} script", lambda: calls.set_script(doc, event, chosen or None))

   def add_change(self) -> bool:
      """!Adds the change the row under the table states.
      @return True when it went through
      """
      doc, name = self.battle_doc(), self.methods.shown()
      if doc is None or name is None:
         return False
      moment, role, value = self.moment.currentText(), self.role.currentText(), self.new_value.text()
      ok = self._edit("Add call change", lambda: calls.add_change(doc, name, moment, role, value))
      if ok:
         self.new_value.clear()
      return ok

   def remove_change(self) -> bool:
      """!Removes the change selected.
      @return True when it went through
      """
      doc, name, k = self.battle_doc(), self.methods.shown(), self.changes.currentRow()
      if doc is None or name is None or k < 0:
         return False
      return self._edit("Remove call change", lambda: calls.remove_change(doc, name, k))

   def _change_edited(self, item: QtWidgets.QTableWidgetItem) -> bool:
      """!A change's value was edited in the table.
      @param item  the cell
      @return True when it went through
      """
      doc, name = self.battle_doc(), self.methods.shown()
      if self._filling or doc is None or name is None or item.column() != VALUE_COLUMN:
         return False
      k, value = item.row(), item.text()
      return self._edit("Call change value", lambda: calls.set_change(doc, name, k, value))
