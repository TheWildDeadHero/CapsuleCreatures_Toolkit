"""!The Unowned held items page (structure): the structure manifest's "unowned_item_roll", the one draw a battle's
start makes for each unowned battler holding nothing against its species' unowned held items (core.unowned_items;
the species' lists are on Content > Species).

    "unowned_item_roll": {"out_of": 100, "empty": "first"}

Draw size: Default takes the least common multiple of every species' chances (the section leaves "out_of" out), else
a number of outcomes every chance is a whole share of. No item's share: where the share of no item lies in the draw,
after the items' shares (the default) or before them. Under them the effective draw is explained: its outcomes and
where they come from, and each listing species' outcomes as ranges in the draw's order (a species whose one item has
the whole share holds it without a draw). Every change is one undo step; a change the engine refuses (a chance that
is no whole share of the draw) is refused with its message and the page shows the data as it is. Also
`capsule-studio battle FILE unowned-roll [--out-of N|default] [--empty last|first] [--explain]`.
"""
from __future__ import annotations

from typing import TYPE_CHECKING

from PySide6 import QtWidgets

from ....core import unowned_items as unowned_model
from ...widgets import set_enabled
from ..battle_common import STRUCTURE, BattlePanel, set_check, set_combo, set_spin, set_spin_max

if TYPE_CHECKING:
   from ...panel import PanelHost

## The smallest draw (one outcome).
MIN_OUT_OF = 1
## The draw size a spin box starts at before the data gives one (a percentage draw).
START_OUT_OF = 100
## What the page says at the top.
NOTE = ("When a battle starts, every battler of an unowned party that holds no item draws once against its species' "
        "unowned held items (Content > Species: Unowned items): the draw falls into an item's share, in the list's "
        "order, or into the share of no item. The draw's outcomes are by default the least common multiple of the "
        "chances; give a size when the game rolls a fixed number (100, 256) that every chance divides.")


class UnownedRollPanel(BattlePanel):
   """!The draw layout of the unowned held items, with the effective draw explained.

   @var errors
   Compile result line.
   @var _filling
   True while the panel fills its own widgets.
   """

   ## The file the page edits: the structure manifest.
   manifest = STRUCTURE
   ## See EditorPanel.panel_id.
   panel_id = "unowned_roll"
   ## See EditorPanel.title.
   title = "Unowned held items"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the size row, the empty share's place and the explanation.
      @param host    PanelHost with a BattleProject
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## Default draw size (the chances' least common multiple).
      self.default_box = QtWidgets.QCheckBox("Default (the chances' least common multiple)")
      self.default_box.toggled.connect(lambda _on: self.apply_size())
      ## The draw's outcomes when given.
      self.out_of = QtWidgets.QSpinBox()
      self.out_of.setRange(MIN_OUT_OF, unowned_model.max_out_of())
      self.out_of.setValue(START_OUT_OF)
      self.out_of.editingFinished.connect(lambda: self.apply_size())
      ## Where the share of no item lies.
      self.empty_box = QtWidgets.QComboBox()
      self.empty_box.activated.connect(lambda _i: self.set_empty(self.empty_box.currentText()))
      ## The effective draw, explained (read-only; scrolls).
      self.draw_view = QtWidgets.QPlainTextEdit()
      self.draw_view.setReadOnly(True)
      self.draw_view.setLineWrapMode(QtWidgets.QPlainTextEdit.LineWrapMode.WidgetWidth)
      note = QtWidgets.QLabel(NOTE)
      note.setWordWrap(True)
      size_row = QtWidgets.QHBoxLayout()
      size_row.addWidget(self.out_of)
      size_row.addWidget(self.default_box)
      size_row.addStretch(1)
      form = QtWidgets.QFormLayout()
      form.addRow("Draw size (out_of)", size_row)
      form.addRow("No item's share", self.empty_box)
      lay = QtWidgets.QVBoxLayout(self)
      lay.addWidget(note)
      lay.addLayout(form)
      lay.addWidget(QtWidgets.QLabel("The draw:"))
      lay.addWidget(self.draw_view, 1)
      lay.addWidget(self.errors)

   def refresh(self) -> None:
      """!Re-reads the layout and the draw.
      @return None
      """
      doc = self.structure_doc()
      set_enabled(self, doc is not None)
      if doc is None:
         return
      now = unowned_model.roll(doc)
      self._filling = True
      try:
         given = now[unowned_model.OUT_OF_KEY]
         set_check(self.default_box, given is None)
         set_spin_max(self.out_of, unowned_model.max_out_of())
         t = unowned_model.table(doc)
         set_spin(self.out_of, given if given is not None else (t["out_of"] if t is not None else START_OUT_OF))
         self.out_of.setEnabled(given is not None)
         set_combo(self.empty_box, unowned_model.empty_places(), now[unowned_model.EMPTY_KEY])
      finally:
         self._filling = False
      self.draw_view.setPlainText("\n".join(unowned_model.draw_lines(doc)))
      self.show_errors()

   def _edit(self, label: str, out_of: int | None, empty: str | None) -> bool:
      """!One layout edit; a refused or empty one refreshes the page back.
      @param label   undo label
      @param out_of  the draw's outcomes, or None: the default
      @param empty   the empty share's place, or None: kept
      @return True when the layout changed
      """
      doc = self.structure_doc()
      if self._filling or doc is None:
         return False
      changed = []
      ok = self.edit(label, lambda: changed.append(unowned_model.set_roll(doc, out_of, empty)))
      if not (ok and any(changed)):
         self.host.changed()
         return False
      return True

   def apply_size(self) -> bool:
      """!Writes the size the widgets show (Default ticked: the chances' least common multiple).
      @return True when the layout changed
      """
      if self._filling:
         return False
      out_of = None if self.default_box.isChecked() else self.out_of.value()
      self.out_of.setEnabled(out_of is not None)
      return self._edit("Unowned item draw size", out_of, None)

   def set_size(self, out_of: int | None) -> bool:
      """!Sets the draw's outcomes (the widgets follow).
      @param out_of  outcomes, or None: the default
      @return True when the layout changed
      """
      doc = self.structure_doc()
      return doc is not None and self._edit("Unowned item draw size", out_of, None)

   def set_empty(self, place: str) -> bool:
      """!Sets where the share of no item lies.
      @param place  one of core.unowned_items.empty_places()
      @return True when the layout changed
      """
      doc = self.structure_doc()
      if doc is None:
         return False
      return self._edit("Unowned item draw empty share", unowned_model.roll(doc)[unowned_model.OUT_OF_KEY], place)
