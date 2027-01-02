"""!What every editor's side of a native panel does the same way (plugins/native.py), without Qt.

Host is what a panel gets (native.NativeHost) but for where files come from and how a change becomes an undo step:
ui/native_panel.py has the Python editor's, plugins/native_remote.py the one for editors written in other languages.
failure_text() and failure_form() word and show what a plugin's bug did.
"""
from __future__ import annotations

import json
from collections.abc import Callable, Sequence
from pathlib import Path
from typing import Any

from ..core import plugin_data
from ..core import project as project_core
from ..core.document import Document, DocumentError, group
from . import native

## Id of the text a failed panel shows instead of its form.
FAILURE_ID = "failure"


class Host:
   """!What a native panel gets from its editor. Subclasses say where files come from (_open()), how a change becomes
   an undo step (_run_edit()), which game is open (project_path()) and where the status line is (say())."""

   def __init__(self) -> None:
      """!Starts without files."""
      ## Files the panel opened: resolved path -> Document.
      self._docs = {}
      ## The connectors' data and the project's plugin list it was made for, or None.
      self._data = None

   def forget(self) -> None:
      """!Another file was opened: lets go of the files opened for the last one.
      @return None
      """
      self._docs.clear()
      self._forget_data()

   def _forget_data(self) -> None:
      """!Makes the connectors' data anew the next time: it keeps the files it was given.
      @return None
      """
      self._data = None

   def documents(self) -> list[Document]:
      """!The files the panel opened.
      @return Documents
      """
      return list(self._docs.values())

   def _open(self, path: Path, schema: str) -> Document:
      """!Finds or opens a file (see document()).
      @param path    the resolved file
      @param schema  its schema
      @return Document
      @throws DocumentError, OSError when it cannot be opened
      """
      raise NotImplementedError

   def _run_edit(self, label: str, change: Callable[[], None], document: Document) -> bool:
      """!Runs a change as one undo step of a document, and shows the DocumentError it may raise.
      @param label     what Undo calls it
      @param change    callable() that changes the document
      @param document  the Document
      @return True when it went through
      """
      raise NotImplementedError

   # -- native.NativeHost --------------------------------------------------------------------------------------------

   def project_path(self) -> Path | None:
      """!The open game's reference/project.json.
      @return Path, or None without a game
      """
      raise NotImplementedError

   def say(self, text: str) -> None:
      """!Shows a line in the status bar.
      @param text  the line
      @return None
      """
      raise NotImplementedError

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
      """!A file as the editor has it open (opened by _open() the first time).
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

      return self._run_edit(label, reported, document)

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


# -- failures ----------------------------------------------------------------------------------------------------------

def failure_text(title: str, where: str, error: Exception) -> str:
   """!Why a panel has no form.
   @param title  the panel's title
   @param where  what failed ("form()")
   @param error  the exception
   @return the text
   """
   return f"{title} cannot be shown: {where}: {type(error).__name__}: {error}"


def failure_form(text: str) -> native.Node:
   """!What a failed panel shows instead of its form.
   @param text  failure_text()
   @return the form
   """
   return native.column("page", [native.text(FAILURE_ID, text, tone="problem")])
