"""!The Battle context page (engine D-51): the structure manifest's "battle_context" section, the names effect logic
compares what a battle is about with (`field.encounter_method == wade`, `field.map_kind == deep`,
`field.battle_kind == roaming`, `field.time_of_day == night`; core.structure.battle_context).

One row per list: its names in order, comma separated (empty: none; Clear takes the list out, so times_of_day goes
back to the transformation's time_of_day values). Copy from a world... fills the encounter methods and map kinds
from a world manifest (they must be the world's, in its order: the world's compile checks them) and says where they
differ. Every change is one undo step; the compile result shows at the bottom.

A name changed in its place (one name of a list, the others kept) is a rename: the effect logic comparing with it and
the plugins' data naming it (a capture device's conditions) follow in the same undo step, and the line under the
lists says how many places did. Taking out a name the logic still uses is refused, naming where.
"""
from __future__ import annotations

from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from PySide6 import QtWidgets

from ....core.document import DocumentError
from ....core.structure import battle_context as context_model
from ...widgets import button, set_enabled
from ..battle_common import STRUCTURE, BattlePanel

if TYPE_CHECKING:
   from ...panel import PanelHost

## Separator of a list's text.
LIST_SEPARATOR = ","
## The world file dialog's filter.
WORLD_FILTER = "World manifest (world.json *.json);;All files (*)"
## What the page says at the top.
NOTE = ("The game fills a battle's context when it sets the battle up (battle::Setup::context: the encounter method "
        "that started it, the map's kind, its kind of battle); effect logic compares it with these names, a recruit "
        "device's logic for example (`if field.map_kind == deep { recruit holder 35; }`). The time of day is the "
        "game's clock. Encounter methods and map kinds are the world's, in its order. Changing one name in its place "
        "renames it: the logic and the plugins' data naming it follow; a name still in use cannot be taken out.")


class BattleContextPanel(BattlePanel):
   """!The battle context's name lists.

   @var errors
   Compile result line.
   @var _filling
   True while the panel fills its own widgets.
   """

   ## The file the page edits: the structure manifest.
   manifest = STRUCTURE
   ## See EditorPanel.panel_id.
   panel_id = "battle_context"
   ## See EditorPanel.title.
   title = "Battle context"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds a row per list, the world buttons and the check line.
      @param host    PanelHost with a BattleProject
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## Each list's names: key -> line edit.
      self.fields = {}
      ## Each list's Clear button: key -> button.
      self.clears = {}
      form = QtWidgets.QFormLayout()
      for key in context_model.lists():
         edit = QtWidgets.QLineEdit()
         edit.setToolTip(f"Names in order, comma separated ({context_model.READS[key]} == NAME)")
         edit.editingFinished.connect(lambda k=key: self.set_text(k, self.fields[k].text()))
         clear = button("Clear", lambda k=key: self.clear(k), "Take the list out")
         row = QtWidgets.QHBoxLayout()
         row.addWidget(edit, 1)
         row.addWidget(clear)
         self.fields[key] = edit
         self.clears[key] = clear
         form.addRow(f"{key} ({context_model.READS[key]})", row)
      ## Copies the world's lists.
      self.world_button = button("Copy from a world...", lambda: self.copy_from_world(),
                                 "Fill the encounter methods and map kinds from a world manifest")
      ## Where the lists stand against the last world looked at.
      self.check = QtWidgets.QLabel()
      self.check.setWordWrap(True)
      note = QtWidgets.QLabel(NOTE)
      note.setWordWrap(True)
      buttons = QtWidgets.QHBoxLayout()
      buttons.addWidget(self.world_button)
      buttons.addStretch(1)
      lay = QtWidgets.QVBoxLayout(self)
      lay.addWidget(note)
      lay.addLayout(form)
      lay.addLayout(buttons)
      lay.addWidget(self.check)
      lay.addStretch(1)
      lay.addWidget(self.errors)

   def refresh(self) -> None:
      """!Re-reads the lists.
      @return None
      """
      doc = self.structure_doc()
      set_enabled(self, doc is not None)
      if doc is None:
         return
      self._filling = True
      try:
         for key, edit in self.fields.items():
            edit.setText(f"{LIST_SEPARATOR} ".join(context_model.names(doc, key)))
            given = context_model.is_given(doc, key)
            edit.setPlaceholderText("" if given else "none")
            self.clears[key].setEnabled(given)
      finally:
         self._filling = False
      self.show_errors()

   def _edit(self, label: str, fn: Callable[[], Any]) -> bool:
      """!One edit; a refused one refreshes the page back.
      @param label  undo label
      @param fn     callable
      @return True when it went through
      """
      if self._filling:
         return False
      ok = self.edit(label, fn)
      if not ok:
         self.host.changed()
      return ok

   def set_text(self, key: str, text: str) -> bool:
      """!Sets a list from its comma separated names (unchanged text changes nothing).
      @param key   the list
      @param text  the names
      @return True when it went through
      """
      doc = self.structure_doc()
      values = [v.strip() for v in text.split(LIST_SEPARATOR) if v.strip()]
      if doc is None or (values == context_model.names(doc, key) and
                         (context_model.is_given(doc, key) or not values)):
         return False
      pair = context_model.renamed_pair(context_model.names(doc, key), values)
      followed = []
      ok = self._edit(f"Battle context {key}", lambda: followed.extend(context_model.set_names(doc, key, values)))
      if ok and pair is not None:
         world = " The world names its own list: rename it there too." if key in context_model.WORLD_LISTS else ""
         self.check.setText(f"Renamed {pair[0]} to {pair[1]}: {len(followed)} place(s) naming it followed.{world}")
      return ok

   def clear(self, key: str) -> bool:
      """!Takes a list out.
      @param key  the list
      @return True when it went through
      """
      doc = self.structure_doc()
      return doc is not None and self._edit(f"Clear battle context {key}",
                                            lambda: context_model.set_names(doc, key, None))

   def copy_from_world(self, path: str | None = None) -> bool:
      """!Fills the world lists from a world manifest (asks for one when none is given) and shows the check.
      @param path  world.json, or None: a file dialog
      @return True when an edit went through
      """
      doc = self.structure_doc()
      if doc is None:
         return False
      if path is None:
         path, _filter = QtWidgets.QFileDialog.getOpenFileName(self, "World manifest", "", WORLD_FILTER)
         if not path:
            return False
      try:
         world = context_model.read_world(path)
      except DocumentError as e:
         self.check.setText(str(e))
         return False
      ok = self._edit("Battle context from the world", lambda: context_model.from_world(doc, world))
      problems = context_model.check_world(doc, world)
      self.check.setText("; ".join(problems) if problems else "The battle context agrees with the world.")
      return ok
