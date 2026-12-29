"""!The Bestiary panel's Held items tab: an entry's unowned held items (the bestiary's held_items function), read
only. The items and their chances are the battle data's: the species' `unowned_items` (Battle > Species, Held items
(unowned)); the tab shows each item's chance and its share of the battle's draw, as the engine compiles them.
"""
from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtCore, QtWidgets

from capsule_studio.core import bestiary as bs
from capsule_studio.ui.panes import split_box

if TYPE_CHECKING:
   from .panel import BestiaryPanel

## The items table's columns.
HELD_COLUMNS = ["Item", "Chance", "Share of the draw"]
## Its column of the item.
ITEM_COLUMN = HELD_COLUMNS.index("Item")
## Its column of the chance.
CHANCE_COLUMN = HELD_COLUMNS.index("Chance")
## Its column of the share.
SHARE_COLUMN = HELD_COLUMNS.index("Share of the draw")
## Stretch of the entry list.
LIST_STRETCH = 1
## Stretch of the detail column.
DETAIL_STRETCH = 3


def _cell(text: str) -> QtWidgets.QTableWidgetItem:
   """!A read-only table cell.
   @param text  its text
   @return QTableWidgetItem
   """
   it = QtWidgets.QTableWidgetItem(text)
   it.setFlags(it.flags() & ~QtCore.Qt.ItemFlag.ItemIsEditable)
   return it


class HeldItemsTab(QtWidgets.QWidget):
   """!An entry's unowned held items with their chances (read only)."""

   def __init__(self, page: BestiaryPanel) -> None:
      """!Builds the tab.
      @param page  the Bestiary panel
      """
      super().__init__()
      ## The Bestiary panel.
      self.page = page
      ## True while the entry list is filled.
      self._filling = False
      ## The entries.
      self.entry_list = QtWidgets.QListWidget()
      self.entry_list.currentRowChanged.connect(lambda _r: self._fill())
      left = QtWidgets.QVBoxLayout()
      left.addWidget(QtWidgets.QLabel("Entries"))
      left.addWidget(self.entry_list, 1)
      ## The chosen entry's items, in the draw's order.
      self.table = QtWidgets.QTableWidget(0, len(HELD_COLUMNS))
      self.table.setHorizontalHeaderLabels(HELD_COLUMNS)
      self.table.verticalHeader().setVisible(False)
      self.table.setEditTriggers(QtWidgets.QAbstractItemView.EditTrigger.NoEditTriggers)
      self.table.horizontalHeader().setSectionResizeMode(QtWidgets.QHeaderView.ResizeMode.ResizeToContents)
      self.table.horizontalHeader().setStretchLastSection(True)
      ## Why there is nothing to show, or where the items come from.
      self.note = QtWidgets.QLabel()
      self.note.setWordWrap(True)
      right = QtWidgets.QVBoxLayout()
      right.addWidget(QtWidgets.QLabel("Unowned held items: what a creature of the entry's species holds when met "
                                       "without an owner (the battle data's species, Held items (unowned))"))
      right.addWidget(self.table, 1)
      right.addWidget(self.note)
      layout = QtWidgets.QHBoxLayout(self)
      for part, stretch in ((left, LIST_STRETCH), (right, DETAIL_STRETCH)):
         box = QtWidgets.QWidget()
         box.setLayout(part)
         layout.addWidget(box, stretch)
      split_box(layout)   # entries | the chosen entry's items

   def chosen(self) -> str | None:
      """!The chosen entry.
      @return its key, or None
      """
      it = self.entry_list.currentItem()
      return it.data(QtCore.Qt.ItemDataRole.UserRole) if it is not None else None

   def choose(self, key: str) -> None:
      """!Shows an entry's items.
      @param key  the entry
      @return None
      """
      for i in range(self.entry_list.count()):
         if self.entry_list.item(i).data(QtCore.Qt.ItemDataRole.UserRole) == key:
            self.entry_list.setCurrentRow(i)
            return

   def refresh(self) -> None:
      """!Fills the entries and the chosen one's items.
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
      """!Shows the chosen entry's items.
      @return None
      """
      if self._filling:
         return
      b = self.page.bestiary()
      key = self.chosen()
      self.table.setRowCount(0)
      if b is None or key is None:
         self.note.setText("")
         return
      if b.held_items_name() is None:
         self.note.setText("The bestiary declares no held items function (Add held items function above the tabs, "
                           f"or `bestiary PROJECT function add {bs.DEFAULT_HELD_ITEMS_NAME} --kind "
                           f"{bs.HELD_ITEMS_KIND}`).")
         return
      items = b.held_items(key)
      if items is None:
         self.note.setText(f"Not computed: {b.error()}")
         return
      self.table.setRowCount(len(items))
      for row, h in enumerate(items):
         self.table.setItem(row, ITEM_COLUMN, _cell(h.item))
         self.table.setItem(row, CHANCE_COLUMN, _cell(h.chance))
         self.table.setItem(row, SHARE_COLUMN, _cell(f"{h.share} of {h.out_of}"))
      self.note.setText("" if items else "The entry's species lists no unowned held items (or it has no species).")
