"""!The Bestiary panel: a game's bestiary (core.bestiary) in five tabs, Entries (one column per parameter, each
edited with its kind's field), Dexes (each dex's entries in its order), Parameters (the declarations), Areas (the
world's maps each groups; maps with encounter tables in no area are flagged) and Habitat (an entry's habitat
computed from the world's encounter tables, its override and the result), then the tabs plugins register (plugin
API 3, registry.add_bestiary_tab()).

Shown on its own as the bestiary editor app (ui/bestiary_app.py) and as a tab of the Studio's World page. The
bestiary belongs to the game the open world is in (its reference/project.json "bestiary"); without one the panel
offers New bestiary.... Every change goes through the host's run_edit() on the bestiary Document (Undo / Redo, the
unsaved mark and Save work as in the other panels; the Document is the world Project's), and every change is a
`capsule-studio bestiary PROJECT` command too (cli/bestiary_cmds.py). A change the engine's compiler refuses says
why and leaves the data as it was.

A plugin tab's factory gets this panel: bestiary() (the core.bestiary.Bestiary, or None), run_change(label, fn)
(fn() as one undo step of the bestiary) and changed(); the tab's refresh(), when it has one, runs after every
change.
"""
from __future__ import annotations

from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from PySide6 import QtCore, QtGui, QtWidgets

from capsule_studio.core import bestiary as bs
from capsule_studio.core import engine
from capsule_studio.core.document import DocumentError
from capsule_studio.ui.panel import EditorPanel
from capsule_studio.ui.panes import split_box
from capsule_studio.ui.widgets import button, set_enabled

if TYPE_CHECKING:
   from capsule_studio.core.document import Document
   from capsule_studio.plugins.registry import Registry
   from capsule_studio.ui.world_shell import WorldWindow

## Entries table columns before the parameters.
FIXED_COLUMNS = ["#", "Key", "Species"]
## Entries table column of the number.
NUMBER_COLUMN = FIXED_COLUMNS.index("#")
## Entries table column of the key.
KEY_COLUMN = FIXED_COLUMNS.index("Key")
## Entries table column of the species.
SPECIES_COLUMN = FIXED_COLUMNS.index("Species")
## Habitat table columns.
HABITAT_COLUMNS = ["Area", "Computed from the tables", "Override", "In the habitat"]
## Habitat table column of the area.
AREA_COLUMN = HABITAT_COLUMNS.index("Area")
## Habitat table column of the computed record.
COMPUTED_COLUMN = HABITAT_COLUMNS.index("Computed from the tables")
## Habitat table column of the override choice.
OVERRIDE_COLUMN = HABITAT_COLUMNS.index("Override")
## Habitat table column of the result.
RESULT_COLUMN = HABITAT_COLUMNS.index("In the habitat")
## The override choices of an area, as the combo box shows them (index: none, add, remove).
OVERRIDE_CHOICES = ["-", "add", "take out"]
## OVERRIDE_CHOICES index of "add".
OVERRIDE_ADD_INDEX = OVERRIDE_CHOICES.index("add")
## OVERRIDE_CHOICES index of "take out".
OVERRIDE_REMOVE_INDEX = OVERRIDE_CHOICES.index("take out")
## Smallest number a spin box shows (a 32-bit signed value).
INT32_MIN = -0x80000000
## Largest number a spin box shows.
INT32_MAX = 0x7FFFFFFF
## Longest text a text field takes when the compiler gives no cap.
TEXT_CAP = 255
## Colour of a map flagged in the Areas tab (encounter tables, no area).
FLAG_COLOR = (200, 90, 30)
## Most problems listed under the tabs.
MAX_PROBLEMS_SHOWN = 8
## Stretch of a tab's list column.
LIST_STRETCH = 1
## Stretch of a tab's detail column.
DETAIL_STRETCH = 3
## Parameter form fields: (setting key, label); which ones show depends on the kind (core.bestiary.setting_keys()).
PARAM_FIELDS = [("storage", "Storage"), ("bits", "Bits"), ("min", "Lowest"), ("max", "Highest / most characters"),
                ("choices", "Choices (a, b)"), ("flags", "Flags (a, b)"), ("of", "Item kind"),
                ("length", "Most items"), ("default", "Default")]
## Parameter form fields given as whole numbers.
NUMBER_FIELDS = ("bits", "min", "max", "length")
## Parameter form fields given as names.
NAME_FIELDS = ("choices", "flags")

## An entries table cell's parameter: its declaration and the compiler's view of it (ranges), or None.
CellParam = tuple[dict[str, Any], dict[str, Any] | None]


def _item(text: str, editable: bool = False, tip: str | None = None) -> QtWidgets.QTableWidgetItem:
   """!A table cell.
   @param text      its text
   @param editable  the user may edit it
   @param tip       tooltip, or None
   @return QTableWidgetItem
   """
   it = QtWidgets.QTableWidgetItem(text)
   flags = it.flags()
   it.setFlags(flags | QtCore.Qt.ItemFlag.ItemIsEditable if editable else flags & ~QtCore.Qt.ItemFlag.ItemIsEditable)
   if tip:
      it.setToolTip(tip)
   return it


def _record_text(r: bs.HabitatRecord) -> str:
   """!A habitat record as text: "meadow (walk; requires night)".
   @param r  HabitatRecord
   @return text
   """
   need = f"; requires {', '.join(r.conditions)}" if r.conditions else ""
   return f"{r.area} ({', '.join(r.methods) or 'added'}{need})"


def _ask(parent: QtWidgets.QWidget, title: str, label: str, text: str = "") -> str | None:
   """!Asks for a name.
   @param parent  dialog parent
   @param title   dialog title
   @param label   what to type
   @param text    starting text
   @return the text, or None when cancelled
   """
   got, ok = QtWidgets.QInputDialog.getText(parent, title, label, text=text)
   return got.strip() if ok and got.strip() else None


def _row_buttons(specs: list[tuple[str, Callable[[], object], str]]) -> QtWidgets.QHBoxLayout:
   """!A row of buttons.
   @param specs  (text, slot, tooltip) per button
   @return QHBoxLayout
   """
   row = QtWidgets.QHBoxLayout()
   for text, fn, tip in specs:
      row.addWidget(button(text, fn, tip or None))
   row.addStretch(1)
   return row


class FlagsEditor(QtWidgets.QWidget):
   """!A flags value: one check box per flag (an entries table cell's editor)."""

   def __init__(self, flags: list[str], parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the boxes.
      @param flags   the flag names
      @param parent  parent widget
      """
      super().__init__(parent)
      self.setAutoFillBackground(True)
      ## The check boxes, by flag.
      self.boxes = {f: QtWidgets.QCheckBox(f) for f in flags}
      row = QtWidgets.QHBoxLayout(self)
      row.setContentsMargins(0, 0, 0, 0)
      for box in self.boxes.values():
         row.addWidget(box)

   def set_value(self, value: Any) -> None:
      """!Ticks the flags a value sets.
      @param value  a list of flag names, or None
      @return None
      """
      on = set(value) if isinstance(value, list) else set()
      for f, box in self.boxes.items():
         box.setChecked(f in on)

   def value(self) -> list[str]:
      """!The ticked flags.
      @return names, in declaration order
      """
      return [f for f, box in self.boxes.items() if box.isChecked()]


class ValueDelegate(QtWidgets.QStyledItemDelegate):
   """!The entries table's editors: a spin box with the parameter's range, a line edit with its length cap, a combo
   box of its choices, flag check boxes, species and area pickers, a line edit for lists; the key and the species
   columns too. A finished edit goes to the tab (one undo step), never into the table."""

   def __init__(self, tab: EntriesTab) -> None:
      """!Binds the delegate to its tab.
      @param tab  EntriesTab
      """
      super().__init__(tab.table)
      ## The tab the edits go to.
      self.tab = tab

   def createEditor(self, parent: QtWidgets.QWidget, option: QtWidgets.QStyleOptionViewItem,
                    index: QtCore.QModelIndex) -> QtWidgets.QWidget:
      """!The field for a cell.
      @param parent  the editor's parent
      @param option  style options
      @param index   the cell
      @return QWidget
      """
      col = index.column()
      if col == SPECIES_COLUMN:
         combo = QtWidgets.QComboBox(parent)
         combo.addItems([bs.NONE_TEXT] + self.tab.species())
         return combo
      cell = self.tab.cell_param(col)
      if cell is None:
         return QtWidgets.QLineEdit(parent)
      decl, compiled = cell
      kind = decl.get("kind")
      if kind == "number":
         spin = QtWidgets.QSpinBox(parent)
         lo = compiled["min"] if compiled else decl.get("min", INT32_MIN)
         hi = compiled["max"] if compiled else decl.get("max", INT32_MAX)
         spin.setRange(max(INT32_MIN, lo), min(INT32_MAX, hi))
         return spin
      if kind == "choice":
         combo = QtWidgets.QComboBox(parent)
         combo.addItems([str(c) for c in decl.get("choices", [])])
         return combo
      if kind == "flags":
         return FlagsEditor([str(f) for f in decl.get("flags", [])], parent)
      if kind in ("species", "area"):
         combo = QtWidgets.QComboBox(parent)
         combo.addItems([bs.NONE_TEXT] + (self.tab.species() if kind == "species" else self.tab.areas()))
         return combo
      line = QtWidgets.QLineEdit(parent)
      if kind == "text":
         line.setMaxLength(compiled.get("text_max", TEXT_CAP) if compiled else decl.get("max", TEXT_CAP))
      else:
         line.setToolTip("Items separated by commas (a list of flags: a+b, c)")
      return line

   def setEditorData(self, editor: QtWidgets.QWidget, index: QtCore.QModelIndex) -> None:
      """!Shows the cell's value in its field.
      @param editor  the field
      @param index   the cell
      @return None
      """
      key = self.tab.row_key(index.row())
      col = index.column()
      b = self.tab.page.bestiary()
      if b is None or key is None:
         return
      if col == KEY_COLUMN:
         editor.setText(key)
         return
      if col == SPECIES_COLUMN:
         editor.setCurrentText(b.entry(key).get("species") or bs.NONE_TEXT)
         return
      cell = self.tab.cell_param(col)
      if cell is None:
         return
      decl = cell[0]
      value = b.value(key, decl.get("name"))
      if value is None:
         value = decl.get("default")
      if isinstance(editor, QtWidgets.QSpinBox):
         editor.setValue(value if isinstance(value, int) else editor.minimum() if editor.minimum() > 0 else 0)
      elif isinstance(editor, FlagsEditor):
         editor.set_value(value)
      elif isinstance(editor, QtWidgets.QComboBox):
         editor.setCurrentText(str(value) if value is not None else bs.NONE_TEXT)
      else:
         editor.setText(bs.format_value(decl, value))

   def setModelData(self, editor: QtWidgets.QWidget, model: QtCore.QAbstractItemModel,
                    index: QtCore.QModelIndex) -> None:
      """!Sends the field's value to the tab (the table is filled again from the data afterwards).
      @param editor  the field
      @param model   the table's model (not written)
      @param index   the cell
      @return None
      """
      col = index.column()
      if col == KEY_COLUMN:
         self.tab.rename_entry(index.row(), editor.text())
         return
      if col == SPECIES_COLUMN:
         self.tab.set_species(index.row(), editor.currentText())
         return
      cell = self.tab.cell_param(col)
      if cell is None:
         return
      decl = cell[0]
      if isinstance(editor, QtWidgets.QSpinBox):
         value: Any = editor.value()
      elif isinstance(editor, FlagsEditor):
         value = editor.value()
      elif isinstance(editor, QtWidgets.QComboBox):
         value = None if editor.currentText() == bs.NONE_TEXT and decl.get("kind") in ("species", "area") \
            else editor.currentText()
      else:
         try:
            value = bs.parse_value(decl, editor.text())
         except DocumentError as e:
            self.tab.page.host.show_status(f"{decl.get('name')}: {e}")
            return
      self.tab.set_value(index.row(), decl.get("name"), value)


class EntriesTab(QtWidgets.QWidget):
   """!The entries: one row per entry, one column per parameter."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## The parameters by column (after FIXED_COLUMNS), as CellParam pairs.
      self._params = []
      ## The table.
      self.table = QtWidgets.QTableWidget(0, len(FIXED_COLUMNS))
      self.table.setHorizontalHeaderLabels(FIXED_COLUMNS)
      self.table.verticalHeader().setVisible(False)
      self.table.setSelectionBehavior(QtWidgets.QAbstractItemView.SelectionBehavior.SelectItems)
      self.table.setSelectionMode(QtWidgets.QAbstractItemView.SelectionMode.SingleSelection)
      self.table.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.DoubleClicked |
                                 QtWidgets.QAbstractItemView.EditTrigger.EditKeyPressed |
                                 QtWidgets.QAbstractItemView.EditTrigger.SelectedClicked)
      self.table.horizontalHeader().setSectionResizeMode(QtWidgets.QHeaderView.ResizeMode.ResizeToContents)
      self.table.setItemDelegate(ValueDelegate(self))
      self.table.setToolTip("Double-click a cell to edit it. A value in brackets is the parameter's default; "
                            "save parameters get their values from play")
      layout = QtWidgets.QVBoxLayout(self)
      layout.addWidget(self.table, 1)
      layout.addLayout(_row_buttons([
         ("Add entry", lambda: self.add_entry(), "A new entry after the chosen one"),
         ("Remove", lambda: self.remove_entry(), "Its values and its places in the dexes go"),
         ("Up", lambda: self.move_entry(-1), "Its number in the bestiary's order"),
         ("Down", lambda: self.move_entry(1), ""),
         ("Fill from species", lambda: self.fill(), "An entry for every species of the battle data no entry has"),
         ("Clear value", lambda: self.clear_value(), "The chosen entry takes the parameter's default")]))

   def species(self) -> list[str]:
      """!The battle data's species.
      @return names ([] when they cannot be read)
      """
      b = self.page.bestiary()
      try:
         return b.species_names() if b is not None else []
      except DocumentError:
         return []

   def areas(self) -> list[str]:
      """!The bestiary's areas.
      @return names
      """
      b = self.page.bestiary()
      return b.area_names() if b is not None else []

   def cell_param(self, col: int) -> CellParam | None:
      """!The parameter a column shows.
      @param col  column
      @return (declaration, compiled parameter or None), or None for the fixed columns
      """
      i = col - len(FIXED_COLUMNS)
      return self._params[i] if 0 <= i < len(self._params) else None

   def row_key(self, row: int) -> str | None:
      """!The entry a row shows.
      @param row  row
      @return its key, or None
      """
      it = self.table.item(row, KEY_COLUMN)
      return it.text() if it is not None and 0 <= row < self.table.rowCount() else None

   def chosen(self) -> str | None:
      """!The chosen entry.
      @return its key, or None
      """
      return self.row_key(self.table.currentRow())

   def refresh(self) -> None:
      """!Fills the table from the bestiary.
      @return None
      """
      b = self.page.bestiary()
      keep = self.chosen()
      keep_col = self.table.currentColumn()
      self.table.blockSignals(True)
      if b is None:
         self._params = []
         self.table.setRowCount(0)
         self.table.blockSignals(False)
         return
      result = b.compile()[0]
      compiled = {p["name"]: p for p in result["params"]} if result is not None else {}
      self._params = [(p, compiled.get(p.get("name"))) for p in b.params()]
      self.table.setColumnCount(len(FIXED_COLUMNS) + len(self._params))
      self.table.setHorizontalHeaderLabels(FIXED_COLUMNS + [f"{p.get('name')} ({p.get('kind')})"
                                                            for p, _c in self._params])
      entries = b.entries()
      self.table.setRowCount(len(entries))
      for r, e in enumerate(entries):
         key = e.get("key")
         self.table.setItem(r, NUMBER_COLUMN, _item(str(r + 1)))
         self.table.setItem(r, KEY_COLUMN, _item(key, True, "Rename: its dexes and values follow"))
         self.table.setItem(r, SPECIES_COLUMN, _item(e.get("species") or bs.NONE_TEXT, True))
         for c, (p, _compiled) in enumerate(self._params, len(FIXED_COLUMNS)):
            save = p.get("storage") == "save"
            text = bs.shown_value(b, key, p.get("name"))
            self.table.setItem(r, c, _item(f"(save) {text}".strip() if save else text, not save,
                                           "values come from play; a new game starts at the default" if save
                                           else None))
      self.table.blockSignals(False)
      keys = b.entry_keys()
      if keep in keys:
         self.table.setCurrentCell(keys.index(keep), max(keep_col, 0))

   def _change(self, label: str, fn: Callable[[bs.Bestiary], object]) -> bool:
      """!A change through the page.
      @param label  undo label
      @param fn     callable(Bestiary)
      @return True when it went through
      """
      return self.page.run_change(label, fn)

   def add_entry(self, key: str | None = None, species: str | None = None) -> bool:
      """!Adds an entry after the chosen one.
      @param key      its key, or None to ask
      @param species  its species, or None
      @return True when added
      """
      if self.page.bestiary() is None:
         return self.page.why("Add entry")
      key = key or _ask(self, "Add entry", "Key of the new entry:")
      if key is None:
         return False
      b = self.page.bestiary()
      chosen = self.chosen()
      at = b.entry_keys().index(chosen) + 1 if chosen in b.entry_keys() else None
      return self._change("Add entry", lambda b: bs.add_entry(b, key, species, at))

   def remove_entry(self) -> bool:
      """!Removes the chosen entry.
      @return True when removed
      """
      key = self.chosen()
      if key is None:
         return self.page.why("Remove entry", "entry")
      return self._change("Remove entry", lambda b: bs.remove_entry(b, key))

   def move_entry(self, delta: int) -> bool:
      """!Moves the chosen entry.
      @param delta  -1 up, 1 down
      @return True when it went through
      """
      key = self.chosen()
      if key is None:
         return self.page.why("Move entry", "entry")
      col = self.table.currentColumn()
      ok = self._change("Move entry", lambda b: bs.move_entry(b, key, delta))
      if ok:
         row = self.table.currentRow() + delta
         if 0 <= row < self.table.rowCount():
            self.table.setCurrentCell(row, max(col, 0))
      return ok

   def fill(self) -> bool:
      """!An entry for every species no entry has.
      @return True when it went through
      """
      if self.page.bestiary() is None:
         return self.page.why("Fill from species")
      return self._change("Fill entries", lambda b: bs.fill_entries(b))

   def clear_value(self) -> bool:
      """!The chosen entry takes the chosen column's default.
      @return True when it went through
      """
      key = self.chosen()
      cell = self.cell_param(self.table.currentColumn())
      if key is None or cell is None:
         return self.page.why("Clear value", "parameter cell")
      return self.set_value(self.table.currentRow(), cell[0].get("name"), None)

   def set_value(self, row: int, param: str, value: Any) -> bool:
      """!Sets an entry's value.
      @param row    the entry's row
      @param param  the parameter
      @param value  the value, or None for the default
      @return True when it went through
      """
      key = self.row_key(row)
      if key is None:
         return self.page.why("Set value", "entry")
      return self._change(f"{key} {param}", lambda b: bs.set_value(b, key, param, value))

   def rename_entry(self, row: int, new: str) -> bool:
      """!Renames an entry.
      @param row  its row
      @param new  the new key
      @return True when it went through
      """
      key = self.row_key(row)
      if key is None or new == key:
         return False
      return self._change("Rename entry", lambda b: bs.set_entry(b, key, new))

   def set_species(self, row: int, species: str) -> bool:
      """!Sets an entry's species.
      @param row      its row
      @param species  the species, or NONE_TEXT for none
      @return True when it went through
      """
      key = self.row_key(row)
      if key is None:
         return False
      none = species == bs.NONE_TEXT
      return self._change("Entry species", lambda b: bs.set_entry(b, key, None, None if none else species, none))


class DexesTab(QtWidgets.QWidget):
   """!The dexes: each one's entries in its order."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## True while the widgets are filled.
      self._filling = False
      ## The dexes.
      self.dex_list = QtWidgets.QListWidget()
      self.dex_list.currentRowChanged.connect(lambda _r: self._fill_entries())
      left = QtWidgets.QVBoxLayout()
      left.addWidget(QtWidgets.QLabel("Dexes (each its own numbering)"))
      left.addWidget(self.dex_list, 1)
      left.addLayout(_row_buttons([("Add", lambda: self.add_dex(), "A new dex of every entry"),
                                   ("Rename", lambda: self.rename_dex(), ""),
                                   ("Remove", lambda: self.remove_dex(), "A bestiary keeps at least one"),
                                   ("Up", lambda: self.move_dex(-1), ""), ("Down", lambda: self.move_dex(1), "")]))
      ## Whether the chosen dex numbers every entry in the bestiary's order.
      self.all_box = QtWidgets.QCheckBox("Numbers every entry, in the bestiary's order")
      self.all_box.toggled.connect(lambda on: self._all_toggled(on))
      ## The chosen dex's entries, number 1 first.
      self.entry_list = QtWidgets.QListWidget()
      ## Entries the chosen dex does not number.
      self.missing = QtWidgets.QComboBox()
      right = QtWidgets.QVBoxLayout()
      right.addWidget(self.all_box)
      right.addWidget(self.entry_list, 1)
      add_row = QtWidgets.QHBoxLayout()
      add_row.addWidget(self.missing, 1)
      add_row.addWidget(button("Add to dex", lambda: self.add_entry(), "Numbers it after the chosen entry"))
      right.addLayout(add_row)
      right.addLayout(_row_buttons([("Up", lambda: self.move_entry(-1), "Its number in this dex"),
                                    ("Down", lambda: self.move_entry(1), ""),
                                    ("Take out", lambda: self.remove_entry(), "This dex no longer numbers it")]))
      layout = QtWidgets.QHBoxLayout(self)
      for part, stretch in ((left, LIST_STRETCH), (right, DETAIL_STRETCH)):
         box = QtWidgets.QWidget()
         box.setLayout(part)
         layout.addWidget(box, stretch)
      split_box(layout)   # dexes | the chosen dex's entries: the user drags the boundary

   def chosen(self) -> str | None:
      """!The chosen dex.
      @return its name, or None
      """
      it = self.dex_list.currentItem()
      return it.text() if it is not None else None

   def chosen_entry(self) -> str | None:
      """!The chosen entry of the dex.
      @return its key, or None
      """
      it = self.entry_list.currentItem()
      return it.data(QtCore.Qt.ItemDataRole.UserRole) if it is not None else None

   def refresh(self) -> None:
      """!Fills the lists.
      @return None
      """
      b = self.page.bestiary()
      keep = self.chosen()
      self._filling = True
      self.dex_list.clear()
      names = [d.get("name") for d in b.dexes()] if b is not None else []
      self.dex_list.addItems(names)
      self._filling = False
      if names:
         self.dex_list.setCurrentRow(names.index(keep) if keep in names else 0)
      self._fill_entries()

   def _fill_entries(self) -> None:
      """!Fills the chosen dex's entries.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      name = self.chosen()
      keep = self.chosen_entry()
      self._filling = True
      self.entry_list.clear()
      self.missing.clear()
      if b is not None and name is not None:
         species = {e.get("key"): e.get("species") for e in b.entries()}
         listed = b.dex_entries(name)
         self.all_box.setChecked(b.dex(name).get("entries", bs.ALL) == bs.ALL)
         for n, key in enumerate(listed, 1):
            it = QtWidgets.QListWidgetItem(f"{n}. {key}" + (f"  ({species[key]})" if species.get(key) else ""))
            it.setData(QtCore.Qt.ItemDataRole.UserRole, key)
            self.entry_list.addItem(it)
         self.missing.addItems([k for k in b.entry_keys() if k not in listed])
         if keep in listed:
            self.entry_list.setCurrentRow(listed.index(keep))
      self._filling = False

   def _all_toggled(self, on: bool) -> None:
      """!The dex numbers every entry (on) or keeps its own list (off: the entries as they are now).
      @param on  the box's state
      @return None
      """
      if self._filling:
         return
      name = self.chosen()
      b = self.page.bestiary()
      if name is None or b is None:
         self.page.why("Number every entry", "dex")
         return
      listed = bs.ALL if on else b.dex_entries(name)
      self.page.run_change(f"Dex {name}", lambda b: bs.set_dex(b, name, listed))

   def add_dex(self, name: str | None = None) -> bool:
      """!Adds a dex of every entry.
      @param name  its name, or None to ask
      @return True when added
      """
      if self.page.bestiary() is None:
         return self.page.why("Add dex")
      name = name or _ask(self, "Add dex", "Name of the new dex:")
      return name is not None and self.page.run_change("Add dex", lambda b: bs.add_dex(b, name))

   def rename_dex(self, new: str | None = None) -> bool:
      """!Renames the chosen dex.
      @param new  the new name, or None to ask
      @return True when renamed
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Rename dex", "dex")
      new = new or _ask(self, "Rename dex", "New name:", name)
      return new is not None and self.page.run_change("Rename dex", lambda b: bs.rename_dex(b, name, new))

   def remove_dex(self) -> bool:
      """!Removes the chosen dex.
      @return True when removed
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Remove dex", "dex")
      return self.page.run_change("Remove dex", lambda b: bs.remove_dex(b, name))

   def move_dex(self, delta: int) -> bool:
      """!Moves the chosen dex.
      @param delta  -1 or 1
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Move dex", "dex")
      return self.page.run_change("Move dex", lambda b: bs.move_dex(b, name, delta))

   def add_entry(self, key: str | None = None) -> bool:
      """!Adds an entry to the chosen dex after its chosen entry.
      @param key  the entry, or None for the one picked beside the button
      @return True when added
      """
      name = self.chosen()
      key = key or self.missing.currentText() or None
      if name is None or key is None:
         return self.page.why("Add to dex", "dex" if name is None else "entry outside the dex")
      b = self.page.bestiary()
      listed = b.dex_entries(name)
      after = self.chosen_entry()
      at = listed.index(after) + 1 if after in listed else None
      return self.page.run_change("Add to dex", lambda b: bs.dex_add_entry(b, name, key, at))

   def remove_entry(self) -> bool:
      """!Takes the chosen entry out of the chosen dex.
      @return True when it went through
      """
      name, key = self.chosen(), self.chosen_entry()
      if name is None or key is None:
         return self.page.why("Take out of dex", "dex entry")
      return self.page.run_change("Take out of dex", lambda b: bs.dex_remove_entry(b, name, key))

   def move_entry(self, delta: int) -> bool:
      """!Moves the chosen entry up or down the chosen dex.
      @param delta  -1 or 1
      @return True when it went through
      """
      name, key = self.chosen(), self.chosen_entry()
      if name is None or key is None:
         return self.page.why("Move in dex", "dex entry")
      return self.page.run_change("Move in dex", lambda b: bs.dex_move_entry(b, name, key, delta))


class ParamsTab(QtWidgets.QWidget):
   """!The parameter declarations: name, kind and the kind's settings."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## True while the widgets are filled.
      self._filling = False
      ## The parameters.
      self.param_list = QtWidgets.QListWidget()
      self.param_list.currentRowChanged.connect(lambda _r: self._fill_form())
      left = QtWidgets.QVBoxLayout()
      left.addWidget(QtWidgets.QLabel("Parameters (every entry has each)"))
      left.addWidget(self.param_list, 1)
      left.addLayout(_row_buttons([("Add", lambda: self.add_param(), "A new parameter"),
                                   ("Rename", lambda: self.rename_param(), "Every entry's value follows"),
                                   ("Remove", lambda: self.remove_param(), "With every entry's value of it"),
                                   ("Up", lambda: self.move_param(-1), ""), ("Down", lambda: self.move_param(1), "")]))
      ## The kind.
      self.kind = QtWidgets.QComboBox()
      self.kind.currentTextChanged.connect(lambda _t: self._show_fields())
      ## The settings' fields by key (a combo box for storage and of, a line edit for the others).
      self.fields: dict[str, QtWidgets.QWidget] = {}
      ## The form.
      self.form = QtWidgets.QFormLayout()
      self.form.addRow("Kind", self.kind)
      for key, label in PARAM_FIELDS:
         field = QtWidgets.QComboBox() if key in ("storage", "of") else QtWidgets.QLineEdit()
         if isinstance(field, QtWidgets.QLineEdit):
            field.setPlaceholderText("(the default)")
         self.fields[key] = field
         self.form.addRow(label, field)
      ## Drop the values that no longer fit (else such a change is refused).
      self.drop_values = QtWidgets.QCheckBox("Drop every entry's value of it")
      self.drop_values.setToolTip("Without it a change the existing values do not fit is refused")
      right = QtWidgets.QVBoxLayout()
      right.addLayout(self.form)
      right.addWidget(self.drop_values)
      right.addLayout(_row_buttons([("Apply", lambda: self.apply(), "Change the parameter (checked by the compiler)")]))
      right.addStretch(1)
      layout = QtWidgets.QHBoxLayout(self)
      for part, stretch in ((left, LIST_STRETCH), (right, DETAIL_STRETCH)):
         box = QtWidgets.QWidget()
         box.setLayout(part)
         layout.addWidget(box, stretch)
      split_box(layout)   # parameters | the chosen one's settings

   def chosen(self) -> str | None:
      """!The chosen parameter.
      @return its name, or None
      """
      it = self.param_list.currentItem()
      return it.data(QtCore.Qt.ItemDataRole.UserRole) if it is not None else None

   def refresh(self) -> None:
      """!Fills the list and the form.
      @return None
      """
      b = self.page.bestiary()
      keep = self.chosen()
      self._filling = True
      if self.kind.count() == 0:
         try:
            self.kind.addItems(bs.kinds())
            self.fields["storage"].addItems(bs.storages())
            self.fields["of"].addItems(bs.item_kinds())
         except (engine.EngineNotFound, ImportError, AttributeError):
            pass   # no engine: the form stays empty (the page says why)
      self.param_list.clear()
      names = []
      for p in b.params() if b is not None else []:
         it = QtWidgets.QListWidgetItem(f"{p.get('name')}: {p.get('kind')}" +
                                        (" (save)" if p.get("storage") == "save" else ""))
         it.setData(QtCore.Qt.ItemDataRole.UserRole, p.get("name"))
         self.param_list.addItem(it)
         names.append(p.get("name"))
      self._filling = False
      if names:
         self.param_list.setCurrentRow(names.index(keep) if keep in names else 0)
      self._fill_form()

   def _fill_form(self) -> None:
      """!Shows the chosen parameter's settings.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      name = self.chosen()
      decl = b.param(name) if b is not None and name is not None else {}
      self._filling = True
      self.kind.setCurrentText(decl.get("kind", ""))
      for key, field in self.fields.items():
         value = decl.get(key)
         if isinstance(field, QtWidgets.QComboBox):
            field.setCurrentText(str(value) if value is not None else (field.itemText(0) if field.count() else ""))
         elif key == "default":
            field.setText(bs.format_value(decl, value))
         elif key in NAME_FIELDS:
            field.setText(", ".join(value) if isinstance(value, list) else "")
         else:
            field.setText("" if value is None else str(value))
      self.drop_values.setChecked(False)
      self._filling = False
      self._show_fields()

   def _show_fields(self) -> None:
      """!Shows the settings the chosen kind takes.
      @return None
      """
      kind = self.kind.currentText()
      try:
         keys = set(bs.setting_keys(kind)) if kind else set()
      except (DocumentError, engine.EngineNotFound, ImportError):
         keys = set()
      for key, field in self.fields.items():
         self.form.setRowVisible(field, key in keys)

   def settings(self) -> dict[str, Any]:
      """!The form's settings (an empty field: the setting goes, its default applies).
      @return {key: value or None}
      """
      kind = self.kind.currentText()
      keys = set(bs.setting_keys(kind))
      out: dict[str, Any] = {}
      for key, field in self.fields.items():
         if key not in keys:
            continue
         if isinstance(field, QtWidgets.QComboBox):
            out[key] = field.currentText() or None
            continue
         text = field.text().strip()
         if not text:
            out[key] = None
         elif key in NUMBER_FIELDS:
            try:
               out[key] = int(text, 0)
            except ValueError:
               raise DocumentError(f"{key}: a whole number, got {text!r}") from None
         elif key in NAME_FIELDS:
            out[key] = bs.split_names(text)
         elif key == "default":
            out[key] = bs.parse_value({"kind": kind, "of": out.get("of")}, text)
      if out.get("storage") == bs.storages()[0]:
         out["storage"] = None   # "rom" is the default: not written
      return out

   def apply(self) -> bool:
      """!Changes the chosen parameter to the form's kind and settings.
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Apply", "parameter")
      try:
         settings = self.settings()
      except DocumentError as e:
         self.page.host.show_status(f"Apply: {e}")
         return False
      kind = self.kind.currentText()
      drop = self.drop_values.isChecked()
      return self.page.run_change(f"Parameter {name}", lambda b: bs.set_param(b, name, kind, settings, drop))

   def add_param(self, name: str | None = None, kind: str | None = None) -> bool:
      """!Declares a parameter.
      @param name  its name, or None to ask
      @param kind  its kind, or None to ask
      @return True when added
      """
      if self.page.bestiary() is None:
         return self.page.why("Add parameter")
      name = name or _ask(self, "Add parameter", "Name of the new parameter:")
      if name is None:
         return False
      if kind is None:
         kind, ok = QtWidgets.QInputDialog.getItem(self, "Add parameter", "Kind:", bs.kinds(), 0, False)
         if not ok:
            return False
      return self.page.run_change("Add parameter", lambda b: bs.add_param(b, name, kind))

   def rename_param(self, new: str | None = None) -> bool:
      """!Renames the chosen parameter (every value follows).
      @param new  the new name, or None to ask
      @return True when renamed
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Rename parameter", "parameter")
      new = new or _ask(self, "Rename parameter", "New name:", name)
      return new is not None and self.page.run_change("Rename parameter", lambda b: bs.rename_param(b, name, new))

   def remove_param(self) -> bool:
      """!Removes the chosen parameter with its values.
      @return True when removed
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Remove parameter", "parameter")
      return self.page.run_change("Remove parameter", lambda b: bs.remove_param(b, name))

   def move_param(self, delta: int) -> bool:
      """!Moves the chosen parameter.
      @param delta  -1 or 1
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Move parameter", "parameter")
      return self.page.run_change("Move parameter", lambda b: bs.move_param(b, name, delta))


class AreasTab(QtWidgets.QWidget):
   """!The areas: each one's maps, ticked in a list of the world's maps."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## True while the widgets are filled.
      self._filling = False
      ## The areas.
      self.area_list = QtWidgets.QListWidget()
      self.area_list.currentRowChanged.connect(lambda _r: self._fill_maps())
      left = QtWidgets.QVBoxLayout()
      left.addWidget(QtWidgets.QLabel("Areas (groups of the world's maps)"))
      left.addWidget(self.area_list, 1)
      left.addLayout(_row_buttons([("Add", lambda: self.add_area(), "A new area without maps"),
                                   ("Rename", lambda: self.rename_area(), "Values and overrides follow"),
                                   ("Remove", lambda: self.remove_area(), "Overrides drop it"),
                                   ("Up", lambda: self.move_area(-1), ""), ("Down", lambda: self.move_area(1), "")]))
      ## The world's maps, ticked when the chosen area groups them.
      self.map_list = QtWidgets.QListWidget()
      self.map_list.itemChanged.connect(lambda it: self._map_toggled(it))
      self.map_list.setToolTip("Tick the maps of the chosen area. A map marked with ! has encounter tables but is "
                               "in no area: its species are left out of every habitat")
      ## The maps with encounter tables in no area.
      self.unplaced = QtWidgets.QLabel()
      self.unplaced.setWordWrap(True)
      right = QtWidgets.QVBoxLayout()
      right.addWidget(QtWidgets.QLabel("The chosen area's maps"))
      right.addWidget(self.map_list, 1)
      right.addWidget(self.unplaced)
      layout = QtWidgets.QHBoxLayout(self)
      for part, stretch in ((left, LIST_STRETCH), (right, DETAIL_STRETCH)):
         box = QtWidgets.QWidget()
         box.setLayout(part)
         layout.addWidget(box, stretch)
      split_box(layout)   # areas | the chosen area's maps

   def chosen(self) -> str | None:
      """!The chosen area.
      @return its name, or None
      """
      it = self.area_list.currentItem()
      return it.text() if it is not None else None

   def refresh(self) -> None:
      """!Fills the lists.
      @return None
      """
      b = self.page.bestiary()
      keep = self.chosen()
      self._filling = True
      self.area_list.clear()
      names = b.area_names() if b is not None else []
      self.area_list.addItems(names)
      self._filling = False
      if names:
         self.area_list.setCurrentRow(names.index(keep) if keep in names else 0)
      self._fill_maps()
      unplaced = b.unplaced_maps() if b is not None else []
      self.unplaced.setText(f"Maps with encounter tables in no area: {', '.join(unplaced)}" if unplaced else "")

   def _fill_maps(self) -> None:
      """!Fills the map list for the chosen area.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      name = self.chosen()
      self._filling = True
      self.map_list.clear()
      if b is not None:
         ours = set(b.area(name).get("maps", [])) if name is not None else set()
         of_maps = b.area_of_maps()
         unplaced = set(b.unplaced_maps())
         for m in b.map_names():
            it = QtWidgets.QListWidgetItem(m + ("  ! encounter tables, in no area" if m in unplaced else ""))
            it.setData(QtCore.Qt.ItemDataRole.UserRole, m)
            it.setFlags(it.flags() | QtCore.Qt.ItemFlag.ItemIsUserCheckable)
            it.setCheckState(QtCore.Qt.CheckState.Checked if m in ours else QtCore.Qt.CheckState.Unchecked)
            others = [a for a in of_maps.get(m, []) if a != name]
            if others:
               it.setToolTip(f"also in {', '.join(others)}")
            if m in unplaced:
               it.setForeground(QtGui.QColor(*FLAG_COLOR))
            self.map_list.addItem(it)
      self._filling = False

   def _map_toggled(self, it: QtWidgets.QListWidgetItem) -> None:
      """!A map was ticked or unticked.
      @param it  its item
      @return None
      """
      if self._filling:
         return
      self.set_map(it.data(QtCore.Qt.ItemDataRole.UserRole), it.checkState() == QtCore.Qt.CheckState.Checked)

   def set_map(self, map_name: str, on: bool) -> bool:
      """!Puts a map in the chosen area or takes it out.
      @param map_name  the map
      @param on        True to put it in
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Area maps", "area")
      return self.page.run_change(f"Area {name} maps", lambda b: bs.set_area_map(b, name, map_name, on))

   def add_area(self, name: str | None = None) -> bool:
      """!Adds an area.
      @param name  its name, or None to ask
      @return True when added
      """
      if self.page.bestiary() is None:
         return self.page.why("Add area")
      name = name or _ask(self, "Add area", "Name of the new area:")
      return name is not None and self.page.run_change("Add area", lambda b: bs.add_area(b, name))

   def rename_area(self, new: str | None = None) -> bool:
      """!Renames the chosen area.
      @param new  the new name, or None to ask
      @return True when renamed
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Rename area", "area")
      new = new or _ask(self, "Rename area", "New name:", name)
      return new is not None and self.page.run_change("Rename area", lambda b: bs.rename_area(b, name, new))

   def remove_area(self) -> bool:
      """!Removes the chosen area.
      @return True when removed
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Remove area", "area")
      return self.page.run_change("Remove area", lambda b: bs.remove_area(b, name))

   def move_area(self, delta: int) -> bool:
      """!Moves the chosen area.
      @param delta  -1 or 1
      @return True when it went through
      """
      name = self.chosen()
      if name is None:
         return self.page.why("Move area", "area")
      return self.page.run_change("Move area", lambda b: bs.move_area(b, name, delta))


class HabitatTab(QtWidgets.QWidget):
   """!An entry's habitat: what the world's encounter tables give, the override and the result."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## True while the widgets are filled.
      self._filling = False
      ## The entries.
      self.entry_list = QtWidgets.QListWidget()
      self.entry_list.currentRowChanged.connect(lambda _r: self._fill())
      left = QtWidgets.QVBoxLayout()
      left.addWidget(QtWidgets.QLabel("Entries"))
      left.addWidget(self.entry_list, 1)
      ## One row per area: the computed record, the override, the result.
      self.table = QtWidgets.QTableWidget(0, len(HABITAT_COLUMNS))
      self.table.setHorizontalHeaderLabels(HABITAT_COLUMNS)
      self.table.verticalHeader().setVisible(False)
      self.table.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.NoEditTriggers)
      self.table.horizontalHeader().setSectionResizeMode(QtWidgets.QHeaderView.ResizeMode.ResizeToContents)
      self.table.horizontalHeader().setStretchLastSection(True)
      ## The override hides the habitat.
      self.hidden = QtWidgets.QCheckBox("Hidden (the game shows the habitat as unknown)")
      self.hidden.toggled.connect(lambda on: self._hidden_toggled(on))
      ## The habitat the game reads, and its maps.
      self.result = QtWidgets.QLabel()
      self.result.setWordWrap(True)
      ## Why there is nothing to show.
      self.note = QtWidgets.QLabel()
      self.note.setWordWrap(True)
      right = QtWidgets.QVBoxLayout()
      right.addWidget(QtWidgets.QLabel("Areas: the methods and conditions the world's encounter tables give, the "
                                       "entry's override (add: gifts, events, roaming; take out) and the result"))
      right.addWidget(self.table, 1)
      right.addWidget(self.hidden)
      right.addWidget(self.result)
      right.addWidget(self.note)
      layout = QtWidgets.QHBoxLayout(self)
      for part, stretch in ((left, LIST_STRETCH), (right, DETAIL_STRETCH)):
         box = QtWidgets.QWidget()
         box.setLayout(part)
         layout.addWidget(box, stretch)
      split_box(layout)   # entries | the chosen entry's habitat

   def chosen(self) -> str | None:
      """!The chosen entry.
      @return its key, or None
      """
      it = self.entry_list.currentItem()
      return it.data(QtCore.Qt.ItemDataRole.UserRole) if it is not None else None

   def choose(self, key: str) -> None:
      """!Shows an entry's habitat.
      @param key  the entry
      @return None
      """
      for i in range(self.entry_list.count()):
         if self.entry_list.item(i).data(QtCore.Qt.ItemDataRole.UserRole) == key:
            self.entry_list.setCurrentRow(i)
            return

   def refresh(self) -> None:
      """!Fills the entries and the chosen one's habitat.
      @return None
      """
      b = self.page.bestiary()
      keep = self.chosen()
      self._filling = True
      self.entry_list.clear()
      keys = []
      for e in b.entries() if b is not None else []:
         it = QtWidgets.QListWidgetItem(e.get("key") + (f"  ({e.get('species')})" if e.get("species") else ""))
         it.setData(QtCore.Qt.ItemDataRole.UserRole, e.get("key"))
         self.entry_list.addItem(it)
         keys.append(e.get("key"))
      self._filling = False
      if keys:
         self.entry_list.setCurrentRow(keys.index(keep) if keep in keys else 0)
      self._fill()

   def _fill(self) -> None:
      """!Shows the chosen entry's habitat.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      key = self.chosen()
      self._filling = True
      self.table.setRowCount(0)
      self.result.setText("")
      view = None
      if b is not None and key is not None:
         if b.habitat_name() is None:
            self.note.setText("The bestiary declares no habitat function (Add habitat function below the tabs, or "
                              "`bestiary PROJECT function add habitat`).")
         else:
            view = b.habitat(key)
            self.note.setText("" if view is not None else f"Not computed: {b.error()}")
      if view is not None:
         computed = {r.area: r for r in view.computed}
         final = {r.area for r in view.records}
         areas = b.area_names()
         self.table.setRowCount(len(areas))
         for row, area in enumerate(areas):
            rec = computed.get(area)
            text = ""
            if rec is not None:
               text = ", ".join(rec.methods) + (f"; requires {', '.join(rec.conditions)}" if rec.conditions else "")
            self.table.setItem(row, AREA_COLUMN, _item(area))
            self.table.setItem(row, COMPUTED_COLUMN, _item(text))
            combo = QtWidgets.QComboBox()
            combo.addItems(OVERRIDE_CHOICES)
            combo.setCurrentIndex(OVERRIDE_ADD_INDEX if area in view.added else
                                  OVERRIDE_REMOVE_INDEX if area in view.removed else 0)
            combo.activated.connect(lambda i, a=area: self.set_override(a, i))
            self.table.setCellWidget(row, OVERRIDE_COLUMN, combo)
            self.table.setItem(row, RESULT_COLUMN, _item("yes" if area in final else ""))
         self.hidden.setChecked(view.hidden)
         maps = [m for a in b.areas() if a.get("name") in final for m in a.get("maps", [])]
         shown = "hidden" if view.hidden else ", ".join(_record_text(r) for r in view.records) or "none"
         self.result.setText(f"Habitat: {shown}" + (f"\nMaps: {', '.join(dict.fromkeys(maps))}"
                                                    if maps and not view.hidden else ""))
      else:
         self.hidden.setChecked(False)
      self._filling = False

   def set_override(self, area: str, choice: int) -> bool:
      """!Changes the chosen entry's override of an area.
      @param area    the area
      @param choice  OVERRIDE_CHOICES index (none, add, take out)
      @return True when it went through
      """
      key = self.chosen()
      if key is None:
         return self.page.why("Habitat override", "entry")
      add = [area] if choice == OVERRIDE_ADD_INDEX else []
      remove = [area] if choice == OVERRIDE_REMOVE_INDEX else []
      clear = [area] if choice not in (OVERRIDE_ADD_INDEX, OVERRIDE_REMOVE_INDEX) else []
      return self.page.run_change(f"{key} habitat", lambda b: bs.set_override(b, key, add, remove, clear))

   def _hidden_toggled(self, on: bool) -> None:
      """!The Hidden box changed.
      @param on  its state
      @return None
      """
      if not self._filling:
         self.set_hidden(on)

   def set_hidden(self, on: bool) -> bool:
      """!Hides the chosen entry's habitat, or shows it again.
      @param on  True to hide
      @return True when it went through
      """
      key = self.chosen()
      if key is None:
         return self.page.why("Hidden habitat", "entry")
      return self.page.run_change(f"{key} habitat", lambda b: bs.set_override(b, key, hidden=on))


class BestiaryPanel(EditorPanel):
   """!Edits the game's bestiary (core.bestiary)."""

   ## See EditorPanel.panel_id.
   panel_id = "bestiary"
   ## See EditorPanel.title.
   title = "Bestiary"

   def __init__(self, host: WorldWindow, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the panel.
      @param host    PanelHost with a project
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## The bestiary shown, or None.
      self._b = None
      ## Why there is none (the game names none, its project does not read, ...), or None.
      self._why = None
      ## The Document the last change made a step in (core.document.Document; Undo goes there first), or None.
      self._last_doc = None
      ## Changes came while the panel was hidden: refresh() runs when it shows.
      self._stale = True
      ## The bestiary file and what it reads.
      self.heading = QtWidgets.QLabel()
      self.heading.setWordWrap(True)
      ## Makes a bestiary for the game.
      self.new_button = button("New bestiary...", lambda: self.new_bestiary(),
                               "A bestiary for this game: an entry per species, one dex, the habitat function")
      ## Declares the habitat function when the bestiary has none.
      self.habitat_button = button("Add habitat function", lambda: self.add_habitat(),
                                   "The areas each entry's species appears in, from the world's encounter tables")
      ## The plugins' importers.
      self.import_button = QtWidgets.QToolButton()
      self.import_button.setText("Import")
      self.import_button.setPopupMode(QtWidgets.QToolButton.ToolButtonPopupMode.InstantPopup)
      self.import_button.setMenu(QtWidgets.QMenu(self.import_button))
      self.import_button.setToolTip("Importers the game's plugins add")
      top = QtWidgets.QHBoxLayout()
      top.addWidget(self.heading, 1)
      top.addWidget(self.habitat_button)
      top.addWidget(self.new_button)
      top.addWidget(self.import_button)
      ## The tabs.
      self.tabs = QtWidgets.QTabWidget()
      ## The Entries tab.
      self.entries_tab = EntriesTab(self)
      ## The Dexes tab.
      self.dexes_tab = DexesTab(self)
      ## The Parameters tab.
      self.params_tab = ParamsTab(self)
      ## The Areas tab.
      self.areas_tab = AreasTab(self)
      ## The Habitat tab.
      self.habitat_tab = HabitatTab(self)
      for tab, text in ((self.entries_tab, "Entries"), (self.dexes_tab, "Dexes"), (self.params_tab, "Parameters"),
                        (self.areas_tab, "Areas"), (self.habitat_tab, "Habitat")):
         self.tabs.addTab(tab, text)
      ## The plugins' tabs: tab id -> widget.
      self.plugin_tabs: dict[str, QtWidgets.QWidget] = {}
      ## The compiler's message and warnings, the plugins' findings.
      self.problems = QtWidgets.QLabel()
      self.problems.setWordWrap(True)
      layout = QtWidgets.QVBoxLayout(self)
      layout.addLayout(top)
      layout.addWidget(self.tabs, 1)
      layout.addWidget(self.problems)
      self.refresh()

   def showEvent(self, event: QtGui.QShowEvent) -> None:
      """!Fills the tabs when the panel shows after changes made while it was hidden.
      @param event  QShowEvent
      @return None
      """
      super().showEvent(event)
      if self._stale:
         self.refresh()

   # -- what plugin tabs use ----------------------------------------------------------------------------------

   def bestiary(self) -> bs.Bestiary | None:
      """!The bestiary shown.
      @return core.bestiary.Bestiary, or None
      """
      return self._b

   def registry(self) -> Registry | None:
      """!The host's plugin registry (the studio's extensions and the game's plugins).
      @return plugins.Registry, or None
      """
      # through a local name: Doxygen 1.9.8 takes getattr(self.host, ...) here for a new, undocumented member
      host = self.host
      return getattr(host, "extensions", None)

   def run_change(self, label: str, fn: Callable[[bs.Bestiary], object]) -> bool:
      """!Runs fn(bestiary) as one undo step of the bestiary (the host reports a refusal).
      @param label  undo label
      @param fn     callable(Bestiary)
      @return True when it went through
      """
      b = self._b
      if b is None:
         return self.why(label)
      self._last_doc = b.doc
      return self.host.run_edit(label, lambda: fn(b), b.doc)

   def changed(self) -> None:
      """!Something changed outside run_change(): the host refreshes every panel.
      @return None
      """
      self.host.changed()

   def why(self, action: str, missing: str | None = None) -> bool:
      """!Says why an action did nothing (explain(), with the reason the game has no bestiary).
      @param action   what was asked
      @param missing  what it needs chosen, or None
      @return False
      """
      if self.host_project() is not None and self._b is None:
         self.host.show_status(f"{action}: {self._why or 'the game names no bestiary'}")
         return False
      return self.explain(action, missing)

   # -- documents -------------------------------------------------------------------------------------------------

   def current_document(self) -> Document | None:
      """!Undo / Redo target: the Document of the last change made here, else the bestiary.
      @return Document, or None
      """
      p = self.host_project()
      if p is None:
         return None
      last = self._last_doc
      if last is not None and last in p.documents() and (last.undo_label() or last.redo_label()):
         return last
      return self._b.doc if self._b is not None else None

   def document_replaced(self) -> None:
      """!Another world was opened (with its game's plugins).
      @return None
      """
      self._b = None
      self._last_doc = None
      self._sync_plugins()
      self.refresh()

   def _resolve(self) -> None:
      """!Finds the bestiary of the open world's game (again when the world or the project's "bestiary" changed).
      @return None
      """
      p = self.host_project()
      if p is None:
         self._b, self._why = None, None
         return
      b = self._b
      if b is not None and b.world is p and b.project_doc in p.documents():
         try:
            same = bs.bestiary_path(b.project_doc) == b.path and b.doc in p.documents()
         except DocumentError:
            same = False
         if same:
            return
      try:
         self._b = bs.Bestiary.for_world(p)
         self._why = None if self._b is not None else "the game names no bestiary (New bestiary... makes one)"
      except (DocumentError, OSError, ValueError, engine.EngineNotFound) as e:
         self._b, self._why = None, str(e)

   def _game_project(self) -> Any:
      """!The project manifest of the open world's game.
      @return Path, or None
      """
      from capsule_studio.plugins import project as plugin_project
      p = self.host_project()
      return plugin_project.find_project(p.world.path)[0] if p is not None else None

   def _sync_plugins(self) -> None:
      """!Adds the tabs and importers the loaded plugins registered (and drops those of unloaded ones).
      @return None
      """
      reg = self.registry()
      specs = {s.tab_id: s for s in reg.bestiary_tabs()} if reg is not None else {}
      for tid in [t for t in self.plugin_tabs if t not in specs]:
         w = self.plugin_tabs.pop(tid)
         self.tabs.removeTab(self.tabs.indexOf(w))
         w.deleteLater()
      for tid, spec in specs.items():
         if tid in self.plugin_tabs:
            continue
         try:
            w = spec.factory(self)
         except Exception as e:   # a broken plugin tab must not stop the editor
            if reg is not None:
               reg.errors.append((spec.plugin, f"bestiary tab {tid}: {e}"))
            continue
         self.plugin_tabs[tid] = w
         self.tabs.addTab(w, spec.title)
      menu = self.import_button.menu()
      menu.clear()
      for imp in reg.bestiary_importers() if reg is not None else []:
         act = menu.addAction(imp.title)
         act.setToolTip(imp.description)
         act.triggered.connect(lambda _c=False, i=imp.id: self.run_import(i))
      self.import_button.setVisible(not menu.isEmpty())

   # -- refresh ---------------------------------------------------------------------------------------------------

   def refresh(self) -> None:
      """!Re-reads the bestiary and fills every tab; while the panel is hidden (another tab of the World page in front)
      only notes that it must, so an edit elsewhere in the world does not compile the habitat each time (showEvent()
      fills it). Without a world it greys itself at once.
      @return None
      """
      if not self.isVisible() and self.host_project() is not None:
         self._stale = True
         return
      self._stale = False
      self._resolve()
      if not self.plugin_tabs and self.registry() is not None and self.registry().bestiary_tabs():
         self._sync_plugins()
      p = self.host_project()
      b = self._b
      set_enabled(self.tabs, b is not None)
      self.new_button.setVisible(p is not None and b is None)
      set_enabled(self.new_button, p is not None and b is None and self._game_project() is not None)
      self.habitat_button.setVisible(b is not None and b.habitat_name() is None)
      set_enabled(self.import_button, b is not None)
      if p is None:
         self.heading.setText("No world is open: the bestiary belongs to the game the world is in.")
      elif b is None:
         self.heading.setText(self._why or "")
      else:
         battle = b.battle_path()
         self.heading.setText(f"{b.path.name}: {len(b.entries())} entries, {len(b.dexes())} dexes, "
                              f"{len(b.params())} parameters, {len(b.areas())} areas; species from "
                              f"{battle.name if battle else '(no battle data)'}")
      for tab in (self.entries_tab, self.dexes_tab, self.params_tab, self.areas_tab, self.habitat_tab,
                  *self.plugin_tabs.values()):
         fn = getattr(tab, "refresh", None)
         if callable(fn):
            try:
               fn()
            except (DocumentError, engine.EngineNotFound) as e:
               self.host.show_status(f"Bestiary: {e}")
      self._show_problems()

   def _show_problems(self) -> None:
      """!Lists the compiler's message and warnings and the plugins' findings.
      @return None
      """
      b = self._b
      if b is None:
         self.problems.setText("")
         return
      try:
         found = b.diagnostics(self.registry())
      except engine.EngineNotFound as e:
         self.problems.setText(str(e))
         return
      lines = [f"{d.level}: {d.message}" + (f" [{d.plugin}]" if d.plugin else "") for d in found]
      more = len(lines) - MAX_PROBLEMS_SHOWN
      self.problems.setText("\n".join(lines[:MAX_PROBLEMS_SHOWN]) + (f"\n... and {more} more" if more > 0 else "")
                            if lines else "The bestiary compiles.")

   # -- page actions ----------------------------------------------------------------------------------------------

   def new_bestiary(self) -> bool:
      """!Makes a bestiary for the open world's game (an entry per species, one dex, the habitat function).
      @return True when made
      """
      p = self.host_project()
      if p is None:
         return self.explain("New bestiary")
      found = self._game_project()
      if found is None:
         self.host.show_status("New bestiary: the world is in no game (no reference/project.json names it)")
         return False
      try:
         b = bs.create(found, p)
      except (DocumentError, OSError, engine.EngineNotFound) as e:
         QtWidgets.QMessageBox.warning(self, "New bestiary", str(e))
         return False
      self._b = b
      self._last_doc = b.project_doc
      self.host.changed()
      self.host.show_status(f"New bestiary {b.path.name} (unsaved: Save all writes it and project.json)")
      return True

   def add_habitat(self) -> bool:
      """!Declares the habitat function.
      @return True when it went through
      """
      return self.run_change("Add habitat function", lambda b: bs.add_function(b, bs.DEFAULT_HABITAT_NAME))

   def run_import(self, importer_id: str, source: str | None = None, options: list[str] | None = None) -> bool:
      """!Runs a plugin's importer as one undo step.
      @param importer_id  its id
      @param source       the file, or None to ask
      @param options      its options, or None
      @return True when it went through
      """
      reg = self.registry()
      imp = reg.bestiary_importer(importer_id) if reg is not None else None
      if self._b is None or imp is None:
         return self.why("Import")
      if source is None:
         source, _ = QtWidgets.QFileDialog.getOpenFileName(self, imp.title, "", imp.file_filter)
         if not source:
            return False
      report: list[str] = []
      ok = self.run_change(imp.title, lambda b: report.extend(bs.run_importer(b, reg, importer_id, source,
                                                                               options or [])))
      if ok and report:
         self.host.show_status("; ".join(report))
      return ok
