"""!D-36 §3.2 F1: the project settings window's Field frame panel (core.field_profile; the engine's docs/DATA_FORMATS.md
"The field profile").

A game's field profile orders the overworld runner's frame: the engine's stages, the game's own hooks, `end`, and
choices whose first branch whose condition holds runs. The panel shows the profile the project names as a tree and
edits it with undo (the profile is its own Document, saved with the project window); a game without one sees the
engine's default and can take a copy of it ("Give the game its own profile"). Below the tree, the build's check of
the profile as edited (the engine's tools/field_compiler.py).
"""
from __future__ import annotations

from typing import TYPE_CHECKING, Any

from PySide6 import QtCore, QtWidgets

from ...core import engine, field_profile
from ...core.document import DocumentError
from ..panel import EditorPanel
from ..widgets import button

if TYPE_CHECKING:
   from ...core.document import Document
   from ..panel import PanelHost

## Errors reading or creating the profile.
ERRORS = (field_profile.FieldProfileError, DocumentError, OSError, engine.EngineNotFound)
## Where a tree item keeps its node's path.
PATH_ROLE = QtCore.Qt.ItemDataRole.UserRole
## The check's colours.
OK_COLOR, ERROR_COLOR = "#307030", "#c03030"


class FieldFramePanel(EditorPanel):
   """!A game's field profile as an editable tree."""

   ## See EditorPanel.panel_id.
   panel_id = "field_frame"
   ## See EditorPanel.title.
   title = "Field frame"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Builds the panel.
      @param host    PanelHost
      @param parent  parent widget
      """
      super().__init__(host, parent)
      ## The profile's Document, or None (the project names none, or it does not read).
      self.profile_doc = None   # type: Document | None
      ## The project Document the profile was opened for.
      self._profile_for = None   # type: Document | None
      ## The path selected before the tree was filled again.
      self._selected = ()   # type: tuple[int, ...]

      ## What is shown: the file, or why the default is.
      self.header = QtWidgets.QLabel()
      self.header.setWordWrap(True)
      ## Gives the game its own profile.
      self.own_button = button("Give the game its own profile", lambda: self.create(),
                               "Write the engine's default to reference/field.json and name it in the project")
      top = QtWidgets.QHBoxLayout()
      top.addWidget(self.header, 1)
      top.addWidget(self.own_button)

      ## The profile.
      self.tree = QtWidgets.QTreeWidget()
      self.tree.setHeaderLabels(["Frame"])
      self.tree.itemSelectionChanged.connect(lambda: self._remember_selection())

      ## The engine's stages.
      self.stage_choice = QtWidgets.QComboBox()
      ## A hook's name.
      self.hook_name = QtWidgets.QLineEdit()
      self.hook_name.setPlaceholderText("hook name")
      ## A condition: the engine's, negated or not, or hook_if:NAME.
      self.condition = QtWidgets.QComboBox()
      self.condition.setEditable(True)
      self.condition.setToolTip("An engine condition, \"!\" before one to negate it, or hook_if:NAME (a game "
                                "function answering true or false)")

      add_row = QtWidgets.QHBoxLayout()
      add_row.addWidget(self.stage_choice)
      add_row.addWidget(button("Add stage", lambda: self.add_item(self.stage_choice.currentText()),
                               "After the selected item, or at the end of the selected branch"))
      add_row.addWidget(self.hook_name)
      add_row.addWidget(button("Add hook", lambda: self.add_hook(), "A function of the game's (a link error if it "
                                                                     "does not define it)"))
      add_row.addWidget(button("Add end", lambda: self.add_item(field_profile.END), "The frame ends here"))
      add_row.addStretch(1)
      choice_row = QtWidgets.QHBoxLayout()
      choice_row.addWidget(QtWidgets.QLabel("Condition"))
      choice_row.addWidget(self.condition, 1)
      choice_row.addWidget(button("Add choice", lambda: self.add_choice(), "A choice with one branch"))
      choice_row.addWidget(button("Add branch", lambda: self.add_branch(False), "A when branch, before an else"))
      choice_row.addWidget(button("Add else", lambda: self.add_branch(True), "The last branch"))
      choice_row.addWidget(button("Set condition", lambda: self.set_condition(), "The selected branch's"))
      move_row = QtWidgets.QHBoxLayout()
      move_row.addWidget(button("Up", lambda: self.move(field_profile.UP)))
      move_row.addWidget(button("Down", lambda: self.move(field_profile.DOWN)))
      move_row.addWidget(button("Remove", lambda: self.remove()))
      move_row.addStretch(1)

      ## The build's check of the profile as edited.
      self.check_label = QtWidgets.QLabel()
      self.check_label.setWordWrap(True)

      ## The editing widgets (enabled with a profile of the game's; the tree stays enabled, so it scrolls).
      self.editors = [self.stage_choice, self.hook_name, self.condition]
      lay = QtWidgets.QVBoxLayout(self)
      lay.addLayout(top)
      lay.addWidget(self.tree, 1)
      lay.addWidget(self.check_label)
      lay.addLayout(add_row)
      lay.addLayout(choice_row)
      lay.addLayout(move_row)
      self._fill_vocabulary()
      self.refresh()

   def commit(self) -> None:
      """!Nothing waits to be applied: every edit goes into the profile's Document.
      @return None
      """

   # -- documents -------------------------------------------------------------------------------------------------

   def project_doc(self) -> Document | None:
      """!The host's project Document.
      @return Document, or None
      """
      host = self.host   # a local name: Doxygen 1.12 misreads getattr(self.x, ...)
      return getattr(host, "document", None)

   def current_document(self) -> Document | None:
      """!Undo / Redo target: the profile.
      @return Document, or None
      """
      return self.profile_doc

   def own_documents(self) -> list[Document]:
      """!Documents this panel edits besides the host's (saved with it).
      @return [the profile Document] or []
      """
      return [self.profile_doc] if self.profile_doc is not None else []

   def document_replaced(self) -> None:
      """!Another project: its profile is opened.
      @return None
      """
      self.profile_doc, self._profile_for, self._selected = None, None, ()
      self.refresh()

   def _open_profile(self) -> str | None:
      """!Opens the project's profile when it is not open yet.
      @return why there is no profile Document, or None
      """
      project_doc = self.project_doc()
      if project_doc is None:
         self.profile_doc, self._profile_for = None, None
         return "No project open."
      if self._profile_for is project_doc and self.profile_doc is not None:
         return None
      try:
         self.profile_doc = field_profile.open_profile(project_doc)
      except ERRORS as e:
         self.profile_doc = None
         return str(e)
      self._profile_for = project_doc
      if self.profile_doc is None:
         return "The game names no field profile: the engine's default runs."
      return None

   # -- showing ---------------------------------------------------------------------------------------------------

   def _fill_vocabulary(self) -> None:
      """!The engine's stages and conditions in the choosers.
      @return None
      """
      try:
         stages, conditions = field_profile.vocabulary()
      except ERRORS:
         stages, conditions = [], []
      self.stage_choice.clear()
      self.stage_choice.addItems(stages)
      self.condition.clear()
      self.condition.addItems(conditions + [field_profile.NOT_PREFIX + c for c in conditions])

   def shown(self) -> dict[str, Any] | None:
      """!The profile shown: the game's as edited, or the engine's default.
      @return it, or None when neither reads
      """
      if self.profile_doc is not None:
         return self.profile_doc.data
      try:
         return field_profile.engine_default()
      except ERRORS:
         return None

   def refresh(self) -> None:
      """!Re-reads the profile and fills the tree and the check.
      @return None
      """
      why = self._open_profile()
      own = self.profile_doc is not None
      project_doc = self.project_doc()
      self.own_button.setVisible(project_doc is not None and not own and project_doc.data.get(
         field_profile.PROJECT_KEY) is None)
      if own:
         self.header.setText(f"{self.profile_doc.path.name}" + (" *" if self.profile_doc.dirty else ""))
      else:
         self.header.setText(f"{why}\nShown: the engine's default (read only).")
      for w in self.editors:
         w.setEnabled(own)
      self._fill_tree(self.shown())

   def _fill_tree(self, data: dict[str, Any] | None) -> None:
      """!The tree and the check of a profile.
      @param data  the profile, or None
      @return None
      """
      self.tree.blockSignals(True)
      self.tree.clear()
      parents: list[QtWidgets.QTreeWidgetItem] = []
      selected = None
      for row in field_profile.rows(data) if data is not None else []:
         del parents[row.depth:]
         item = QtWidgets.QTreeWidgetItem([row.label])
         item.setData(0, PATH_ROLE, list(row.path))
         if parents:
            parents[-1].addChild(item)
         else:
            self.tree.addTopLevelItem(item)
         parents.append(item)
         if row.path == self._selected:
            selected = item
      self.tree.expandAll()
      if selected is not None:
         self.tree.setCurrentItem(selected)
      self.tree.blockSignals(False)
      problem = field_profile.check(data) if data is not None else "no profile to check"
      color = OK_COLOR if problem is None else ERROR_COLOR
      self.check_label.setStyleSheet(f"color: {color};")
      self.check_label.setText("The build accepts it." if problem is None else f"The build refuses it: {problem}")

   def _remember_selection(self) -> None:
      """!Keeps the selected node's path across refills.
      @return None
      """
      self._selected = self.selected_path()

   def selected_path(self) -> tuple[int, ...]:
      """!The selected node's path.
      @return it, or () when nothing is selected (the frame)
      """
      item = self.tree.currentItem()
      return tuple(item.data(0, PATH_ROLE)) if item is not None else ()

   # -- edits -----------------------------------------------------------------------------------------------------

   def _edit(self, label: str, fn: Any) -> bool:
      """!Runs an edit of the profile with undo; the new selection is what fn() returns.
      @param label  undo label
      @param fn     fn(data) -> the path to select, or None
      @return True when it went through
      """
      doc = self.profile_doc
      if doc is None:
         self.host.show_status(f"{label}: give the game its own profile first")
         return False
      result: list[Any] = []

      def body() -> None:
         """!The edit inside the Document's edit()."""
         result.append(fn(doc.data))
      ok = self.host.run_edit(label, body, doc)
      if ok and result and result[0] is not None:
         self._selected = tuple(result[0])
         self.refresh()
      return ok

   def add_item(self, item: Any) -> bool:
      """!Adds a stage or `end` after the selection.
      @param item  the stage's name or "end"
      @return True when added
      """
      if not item:
         return False
      at = self.selected_path()
      return self._edit(f"Add {item}", lambda data: field_profile.insert_item(data, at, item))

   def add_hook(self) -> bool:
      """!Adds the named hook after the selection.
      @return True when added
      """
      name = self.hook_name.text().strip()
      if not name:
         self.host.show_status("Add hook: name it first")
         return False
      return self.add_item(field_profile.HOOK_PREFIX + name)

   def add_choice(self) -> bool:
      """!Adds a choice with one branch on the condition.
      @return True when added
      """
      condition = self.condition.currentText().strip()
      at = self.selected_path()
      return self._edit("Add choice", lambda data: field_profile.insert_item(
         data, at, field_profile.new_choice(condition)))

   def add_branch(self, otherwise: bool) -> bool:
      """!Adds a branch to the selected choice.
      @param otherwise  the `else` branch (else a `when` branch on the condition)
      @return True when added
      """
      condition = None if otherwise else self.condition.currentText().strip()
      at = self.selected_path()
      return self._edit("Add branch", lambda data: field_profile.add_branch(data, at, condition))

   def set_condition(self) -> bool:
      """!Sets the selected branch's condition.
      @return True when set
      """
      condition = self.condition.currentText().strip()
      at = self.selected_path()

      def change(data: dict[str, Any]) -> tuple[int, ...]:
         """!The change.
         @param data  the profile
         @return the branch's path
         """
         field_profile.set_condition(data, at, condition)
         return at
      return self._edit("Set condition", change)

   def move(self, step: int) -> bool:
      """!Moves the selection up or down.
      @param step  field_profile.UP or DOWN
      @return True when it went through
      """
      at = self.selected_path()
      return self._edit("Move", lambda data: field_profile.move(data, at, step))

   def remove(self) -> bool:
      """!Removes the selection.
      @return True when it went through
      """
      at = self.selected_path()

      def drop(data: dict[str, Any]) -> tuple[int, ...]:
         """!The removal.
         @param data  the profile
         @return the path to select next (the parent)
         """
         field_profile.remove(data, at)
         return at[:-1]
      return self._edit("Remove", drop)

   def create(self) -> bool:
      """!Gives the game its own profile (the engine's default) and opens it.
      @return True when created
      """
      project_doc = self.project_doc()
      if project_doc is None:
         return False
      if not self.host.run_edit("Own field profile", lambda: field_profile.create(project_doc), project_doc):
         return False
      self.profile_doc, self._profile_for = None, None
      self.refresh()
      return self.profile_doc is not None
