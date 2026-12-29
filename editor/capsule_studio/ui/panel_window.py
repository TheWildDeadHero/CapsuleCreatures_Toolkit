"""!One plugin panel in a window of its own: the plugin-panel launcher's window for a panel that needs no world
(plugins.registry add_panel(needs="game" | "file" | "nothing")).

The window is the panel's PanelHost with only what the panel declared it needs:

  - needs "game": the game's reference/project.json is open (host.document, host.project_path()), and the game's
    other files open through the window's workspace (core.workspace), as on a Studio page;
  - needs "file" or "nothing": no game is needed (host.document is None until the panel opens its own file, and
    host.project_path() is None unless the window was given a game).

It has a File menu (Save, Close), an Edit menu (Undo, Redo on the panel's current_document()) and a status bar;
Save writes the project manifest, the panel's current_document() (a file it opened itself), the files it lists in
extra_documents() and every shared file with unsaved changes, and closing asks about them. A panel that needs a
world opens in the map editor's window with only that panel instead (ui/panel_app.py).
"""
from __future__ import annotations

from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING

from PySide6 import QtGui, QtWidgets

from ..core import project as project_core
from ..core.document import Document, DocumentError
from ..core.workspace import Workspace
from .panel import guard_plugin_panel
from .panes import fit_panel
from .widgets import STATUS_MS, report_failure

if TYPE_CHECKING:
   from ..plugins.registry import PanelSpec, Registry
   from .panel import EditorPanel

## Width of the window when it opens, pixels.
WINDOW_WIDTH = 1000
## Height of the window when it opens, pixels.
WINDOW_HEIGHT = 700


class PanelWindow(QtWidgets.QMainWindow):
   """!Hosts one plugin panel (implements PanelHost, see panel.py)."""

   def __init__(self, spec: PanelSpec, registry: Registry, project_path: str | Path | None = None) -> None:
      """!Builds the window and the panel.
      @param spec          the panel (plugins.registry.PanelSpec)
      @param registry      the registry it comes from (the game's plugins loaded)
      @param project_path  the game's reference/project.json, or None (needs "file" / "nothing")
      @throws DocumentError when the panel needs a game and none is given, or the panel cannot be built
      """
      super().__init__()
      if spec.needs == "game" and project_path is None:
         raise DocumentError(f"panel {spec.panel_id} needs a game: give its reference/project.json")
      ## The panel's registration.
      self.spec = spec
      ## The registry (the game's plugins).
      self.extensions = registry
      ## The game's shared documents.
      self.workspace = Workspace(project_path)
      ## The project manifest's Document (needs "game"), or None.
      self.document = None
      if project_path is not None:
         self.document = project_core.open_project(project_path, self.workspace, self)
      ## Unused; present for the PanelHost contract.
      self.reports = None
      ## Unused: this window hosts no world (PanelHost of world panels).
      self.project = None
      try:
         panel = spec.factory(self)
      except Exception as e:   # a broken plugin panel: say so instead of a crash
         raise DocumentError(f"panel {spec.panel_id} ({spec.plugin}): {type(e).__name__}: {e}") from e
      guard_plugin_panel(panel, spec.plugin, registry.errors)   # its hooks' errors reported, not raised
      panel.title = spec.title
      fit_panel(panel)
      ## The hosted panel (a list, as every host has).
      self.panels = [panel]
      self.setCentralWidget(panel)
      self._build_menus()
      self.resize(WINDOW_WIDTH, WINDOW_HEIGHT)
      panel.document_replaced()
      self._update_title()

   # -- PanelHost -------------------------------------------------------------------------------------------------

   def show_status(self, text: str) -> None:
      """!Shows a message in the status bar.
      @param text  message
      @return None
      """
      self.statusBar().showMessage(text, STATUS_MS)

   def run_edit(self, label: str, fn: Callable[[], object], document: Document | None = None) -> bool:
      """!Calls fn() inside (document or the panel's current document).edit(label).
      @param label     undo label
      @param fn        the edit
      @param document  the Document to edit, or None
      @return True when it went through
      """
      doc = document or self.panels[0].current_document()
      if doc is None:
         self.show_status(f"{label}: nothing is open to change")
         return False
      try:
         with doc.edit(label):
            fn()
      except (DocumentError, ValueError, KeyError, OSError) as e:
         report_failure(self, label, str(e))
         return False
      self.changed()
      return True

   def selection_changed(self) -> None:
      """!The panel's current_document() changed.
      @return None
      """
      self._update_title()

   def changed(self) -> None:
      """!Something was edited outside run_edit(): the panel refreshes.
      @return None
      """
      self.panels[0].refresh()
      self._update_title()

   def shows_map(self) -> bool:
      """!No Map tab here.
      @return False
      """
      return False

   def project_path(self) -> Path | None:
      """!The game's reference/project.json, or None.
      @return Path, or None
      """
      return self.workspace.project_path

   def dialog_parent(self) -> QtWidgets.QWidget:
      """!The window dialogs belong to.
      @return this window
      """
      return self

   # -- files ---------------------------------------------------------------------------------------------------

   def documents(self) -> list[Document]:
      """!Every file the window may save: the project manifest, the panel's current document (what Undo and Redo act
      on: a file the panel opened itself) and its other files, the shared ones.
      @return Documents, each once
      """
      out = [self.document] if self.document is not None else []
      current = self.panels[0].current_document()
      for d in ([current] if current is not None else []) + self.panels[0].extra_documents() + \
            self.workspace.documents():
         if d not in out:
            out.append(d)
      return out

   def unsaved(self) -> bool:
      """!Whether a file has unsaved changes.
      @return True when one has
      """
      return any(d.dirty for d in self.documents())

   def save(self) -> bool:
      """!Writes every file with unsaved changes.
      @return True when saved
      """
      self.panels[0].commit()
      try:
         for d in self.documents():
            if d.dirty:
               d.save()
      except (DocumentError, OSError) as e:
         report_failure(self, "Save", str(e))
         return False
      self.show_status("Saved")
      self._update_title()
      return True

   def _confirm_discard(self) -> bool:
      """!Asks about unsaved changes.
      @return True to go ahead
      """
      self.panels[0].commit()
      if not self.unsaved():
         return True
      b = QtWidgets.QMessageBox.StandardButton
      answer = QtWidgets.QMessageBox.question(self, "Unsaved changes", "Save changes first?",
                                              b.Save | b.Discard | b.Cancel, b.Save)
      if answer == b.Save:
         return self.save()
      return answer == b.Discard

   def closeEvent(self, event: QtGui.QCloseEvent) -> None:
      """!Asks about unsaved changes before closing.
      @param event  QCloseEvent
      @return None
      """
      if self._confirm_discard():
         self.panels[0].stop()
         event.accept()
      else:
         event.ignore()

   # -- menus ---------------------------------------------------------------------------------------------------

   def _build_menus(self) -> None:
      """!File (Save, Close) and Edit (Undo, Redo).
      @return None
      """
      keys = QtGui.QKeySequence.StandardKey
      file_menu = self.menuBar().addMenu("&File")
      ## Save.
      self.save_action = file_menu.addAction("&Save", lambda: self.save())
      self.save_action.setShortcut(keys.Save)
      file_menu.addAction("&Close", lambda: self.close())
      edit_menu = self.menuBar().addMenu("&Edit")
      ## Undo on the panel's current document.
      self.undo_action = edit_menu.addAction("&Undo", lambda: self._step(undo=True))
      self.undo_action.setShortcut(keys.Undo)
      ## Redo on the panel's current document.
      self.redo_action = edit_menu.addAction("&Redo", lambda: self._step(undo=False))
      self.redo_action.setShortcut(keys.Redo)

   def _step(self, undo: bool) -> None:
      """!Undo or Redo on the panel's current document.
      @param undo  True for Undo
      @return None
      """
      doc = self.panels[0].current_document()
      if doc is not None and (doc.undo() if undo else doc.redo()):
         self.changed()

   def _update_title(self) -> None:
      """!Title (the panel and the game, an unsaved mark) and enabled actions.
      @return None
      """
      game = f" - {self.document.path.parent.parent.name}" if self.document is not None else ""
      mark = " *" if self.unsaved() else ""
      self.setWindowTitle(f"{self.spec.title}{game}{mark} - CapsuleCreatures")
      self.save_action.setEnabled(self.unsaved())
      doc = self.panels[0].current_document() if self.panels else None
      undo = doc.undo_label() if doc is not None else None
      redo = doc.redo_label() if doc is not None else None
      self.undo_action.setEnabled(undo is not None)
      self.undo_action.setText(f"Undo {undo}" if undo else "Undo")
      self.redo_action.setEnabled(redo is not None)
      self.redo_action.setText(f"Redo {redo}" if redo else "Redo")
