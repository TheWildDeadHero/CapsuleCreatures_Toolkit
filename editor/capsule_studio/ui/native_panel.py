"""!Hosts a native panel (plugins/native.py) as a panel of this editor.

NativeEditorPanel is the EditorPanel ExtensionContext.add_native_panel() registers: every host of plugin panels shows
it as any other (ui/plugin_tabs.py, ui/world_shell.py, ui/panel_window.py). It draws the panel's form with a
native_form.FormView and passes the user's actions on. _Host is what the plugin's panel sees (native.NativeHost).

The form is asked for again after the signal that changed something has returned, so no control is replaced while it
reports an action. A panel whose form() or handle() fails says so where its form would be; the editor goes on.
"""
from __future__ import annotations

import json
import sys
from collections.abc import Callable, Sequence
from pathlib import Path
from typing import TYPE_CHECKING, Any

from PySide6 import QtCore, QtWidgets

from ..core import plugin_data
from ..core import project as project_core
from ..core.document import Document, DocumentError, group
from ..plugins import native
from .native_form import FormView
from .panel import EditorPanel

if TYPE_CHECKING:
   from ..plugins.native import Event, NativeHost, NativePanel
   from .panel import PanelHost

## Id of the text a failed panel shows instead of its form.
FAILURE_ID = "failure"


class _Host:
   """!What a native panel gets from this editor (native.NativeHost), over the page showing it."""

   def __init__(self, page: PanelHost, edited: Callable[[Document], None]) -> None:
      """!Wraps the page.
      @param page    the page (ui.panel.PanelHost)
      @param edited  callable(Document), told which file an edit changed
      """
      ## The page.
      self._page = page
      ## Told about edits.
      self._edited = edited
      ## Files the panel opened: resolved path -> Document.
      self._docs = {}
      ## The connectors' data and the project's plugin list it was made for, or None.
      self._data = None

   def forget(self) -> None:
      """!The page opened another file: lets go of the files opened for the last one.
      @return None
      """
      workspace = getattr(self._page, "workspace", None)
      if workspace is not None:
         workspace.release(self)
      self._docs.clear()
      self._data = None

   def documents(self) -> list[Document]:
      """!The files the panel opened.
      @return Documents
      """
      return list(self._docs.values())

   # -- native.NativeHost --------------------------------------------------------------------------------------------

   def project_path(self) -> Path | None:
      """!The open game's reference/project.json.
      @return Path, or None without a game
      """
      path = self._page.project_path()
      return Path(path) if path is not None else None

   def game_file(self, key: str) -> Path | None:
      """!A data file of the open game.
      @param key  its key in the project manifest
      @return Path, or None
      """
      path = self.project_path()
      if path is None:
         return None
      return project_core.game_files(self.document(path, project_core.SCHEMA)).get(key)

   def document(self, path: str | Path, schema: str) -> Document:
      """!A file as the editor has it open: the game's shared Document in the Studio, the page's own in a standalone
      tool, else one opened for this panel.
      @param path    the file
      @param schema  its schema
      @return Document
      @throws DocumentError, OSError when it cannot be opened
      """
      resolved = Path(path).resolve()
      docs = self._docs   # local name for "in": Doxygen 1.12 misreads "in self.x"
      if resolved not in docs:
         docs[resolved] = self._open(resolved, schema)
      doc = docs[resolved]
      if doc.schema != schema:
         raise DocumentError(f"{resolved} is open as {doc.schema}, not {schema}")
      return doc

   def _open(self, path: Path, schema: str) -> Document:
      """!Finds or opens a file (see document()).
      @param path    the resolved file
      @param schema  its schema
      @return Document
      """
      workspace = getattr(self._page, "workspace", None)
      if workspace is not None:
         return workspace.open(path, schema, self)
      project = getattr(self._page, "project", None)   # the page's world or battle data
      own = [getattr(self._page, "document", None)] + (project.documents() if project is not None else [])
      for doc in own:
         if doc is not None and doc.path is not None and Path(doc.path).resolve() == path:
            return doc
      if hasattr(project, "document"):   # a world: it saves the files opened through it
         return project.document(path, schema)
      return Document.open(path, schema, keep_layout=True)

   def edit(self, label: str, document: Document, change: Callable[[], object]) -> bool:
      """!Changes a document as one undo step.
      @param label     what Undo calls it
      @param document  the Document
      @param change    callable() that changes it
      @return True when it went through
      """
      def reported() -> None:
         """!The change; every error is one each page shows (they let a plugin's other errors through)."""
         try:
            change()
         except DocumentError:
            raise
         except ValueError as e:   # a refusal in the plugin's own words
            raise DocumentError(str(e)) from e
         except Exception as e:   # a plugin's bug
            raise DocumentError(f"{type(e).__name__}: {e}") from e

      if not self._page.run_edit(label, reported, document):
         return False
      self._edited(document)
      return True

   def data(self) -> plugin_data.PluginData | None:
      """!The blocks of the game's connectors.
      @return PluginData, or None when the game has no connector
      """
      path = self.project_path()
      if path is None:
         return None
      project = self.document(path, project_core.SCHEMA)
      plugins = json.dumps(project.data.get("plugins"))
      if self._data is None or self._data[0] != plugins:
         found = None
         if plugin_data.lists_connectors(path, project_core.game_folder(project)):
            store = plugin_data.OpenerStore(lambda file: self.document(file, plugin_data.schema_of(file)))
            found = plugin_data.PluginData(path, store)
         self._data = (plugins, found)
      return self._data[1]

   def set_data(self, plugin_id: str, changes: Sequence[tuple[str, str, Any]], label: str) -> bool:
      """!Changes blocks of a connector as one undo step.
      @param plugin_id  the connector's plugin
      @param changes    (attach point, record, block or None) for each
      @param label      what Undo calls it
      @return True when it went through
      """
      try:
         data = self.data()
         if data is None:
            raise DocumentError("the game has no plugin with a connector")
         if not changes:
            return True
         attach, name, _block = changes[0]
         first = data.store.document(data.target(attach, name).path)
      except Exception as e:   # an unknown record, a game the engine cannot read
         self.say(f"{label}: {e}")
         return False
      with group(label):   # the changes may be in several files
         return self.edit(label, first, lambda: data.apply(plugin_id, changes, label))

   def say(self, text: str) -> None:
      """!Shows a line in the status bar.
      @param text  the line
      @return None
      """
      self._page.show_status(text)


class NativeEditorPanel(EditorPanel):
   """!A native panel on a page of this editor."""

   def __init__(self, host: PanelHost, factory: Callable[[NativeHost], NativePanel]) -> None:
      """!Makes the plugin's panel; its form is drawn when the page calls document_replaced().
      @param host     the page
      @param factory  callable(native.NativeHost) -> native.NativePanel
      """
      super().__init__(host)
      ## The file the panel's last edit changed, or None: what Undo and Redo act on.
      self._last_edited = None
      ## current_document() is asking the page, which may ask back.
      self._asking = False
      ## A redraw is scheduled.
      self._redraw_pending = False
      ## The failure reported last ("" for none), so one that stays is printed once.
      self._reported = ""
      ## What the plugin's panel works through.
      self.native_host = _Host(host, self._remember)
      ## The plugin's panel.
      self.native = factory(self.native_host)
      if not isinstance(self.native, native.NativePanel):
         raise TypeError(f"a native panel derives from NativePanel, not {type(self.native).__name__}")
      ## The form's controls.
      self.view = FormView(self._handle)
      layout = QtWidgets.QVBoxLayout(self)
      layout.addWidget(self.view)

   def _remember(self, document: Document) -> None:
      """!Notes the file an edit changed, and tells the page that Undo acts on it.
      @param document  the Document
      @return None
      """
      self._last_edited = document
      self.host.selection_changed()

   # -- EditorPanel hooks --------------------------------------------------------------------------------------------

   def current_document(self) -> Document | None:
      """!The file the panel changed last, else the page's.
      @return Document, or None
      """
      if self._last_edited is not None:
         return self._last_edited
      if self._asking:
         return None   # the page's document is its front panel's, which is this one
      self._asking = True
      try:
         return super().current_document()
      finally:
         self._asking = False

   def own_documents(self) -> list[Document]:
      """!The file Undo acts on when it is not the page's (the Project page asks).
      @return Documents
      """
      return [self._last_edited] if self._last_edited is not None else []

   def extra_documents(self) -> list[Document]:
      """!The files the panel opened, which the page saves with its own.
      @return Documents
      """
      return self.native_host.documents()

   def document_replaced(self) -> None:
      """!The page opened another file: the panel starts over with it.
      @return None
      """
      self._last_edited = None
      self.native_host.forget()
      try:
         self.native.game_changed()
      except Exception as e:
         self._fail("game_changed()", e)
         return
      self._redraw()

   def refresh(self) -> None:
      """!Draws the form again, once the current signal handler has returned.
      @return None
      """
      if not self._redraw_pending:
         self._redraw_pending = True
         QtCore.QTimer.singleShot(0, self, lambda: self._redraw())   # not once the panel is deleted

   def commit(self) -> None:
      """!Hands over what is being typed.
      @return None
      """
      self.view.commit()

   # -- the form ----------------------------------------------------------------------------------------------------

   def _redraw(self) -> None:
      """!Asks for the form and shows it.
      @return None
      """
      self._redraw_pending = False
      try:
         form = self.native.form()
         native.check_form(form)
      except Exception as e:   # a plugin's bug, or a file it cannot read
         self._fail("form()", e)
         return
      self._reported = ""
      self.view.show_form(form)

   def _handle(self, event: Event) -> None:
      """!Passes on what the user did; the form is drawn again after it.
      @param event  Event
      @return None
      """
      try:
         self.native.handle(event)
      except Exception as e:
         message = f"{self.title}: {event.id}: {type(e).__name__}: {e}"
         print(f"capsule-studio: {message}", file=sys.stderr)
         self.host.show_status(message)
      self.refresh()

   def _fail(self, where: str, error: Exception) -> None:
      """!Shows why there is no form, where it would be.
      @param where  what failed
      @param error  the exception
      @return None
      """
      message = f"{self.title} cannot be shown: {where}: {type(error).__name__}: {error}"
      if message != self._reported:
         self._reported = message
         print(f"capsule-studio: {message}", file=sys.stderr)
      self.view.show_form(native.column("page", [native.text(FAILURE_ID, message, tone="problem")]))
