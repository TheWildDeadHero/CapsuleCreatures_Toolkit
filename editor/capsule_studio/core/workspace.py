"""!The open game's documents, shared: one Document per file, whichever page or plugin opens it first.

The Studio opens a game's files on several pages, and plugins open them too: battle.json on the Battle page, on the
World page (the Plugin data tab, the Bestiary tab's species) and in plugin panels; project.json on the Project page
and the Bestiary tab; a map on the World page and in a plugin. Opened twice, a file becomes two Documents, and saving
one overwrites the other's unsaved changes. A Workspace keeps one Document per resolved path for the open game:

  - open(path, schema, owner) gives the Document every page and plugin shares (opened on first use), with one undo
    history and one unsaved mark; the loaders take a workspace (core.world.Project, core.battle.BattleProject.open(),
    core.project.open_project(), core.bestiary) and open through it when they have one;
  - adopt(doc, owner) shares a Document a page made itself (a new file not written yet);
  - each holder (a page's Project, a BattleProject, a page) is an owner; release(owner) drops its holds when the page
    opens another file or starts empty, and a Document no owner holds any more leaves the workspace;
  - dirty() lists the Documents with unsaved changes, so the Studio's Save all and close question cover a file
    whichever page or plugin changed it.

A standalone tool has no workspace (None): each loader opens its files as before.

Nothing here imports Qt.
"""
from __future__ import annotations

import weakref
from collections.abc import Callable, Iterable
from pathlib import Path

from .document import Document, DocumentError

## callable(resolved path, schema) -> Document: how a file is opened (Document.open, or a loader's own).
Opener = Callable[[Path, str], Document]


def _default_open(path: Path, schema: str) -> Document:
   """!Opens a manifest.
   @param path    the file
   @param schema  its schema
   @return Document
   """
   return Document.open(path, schema)


class Holder:
   """!An owner for a loader's documents (core.battle.BattleProject keeps one): while it lives, its documents stay in
   the workspace."""
   pass


class Workspace:
   """!The documents of one open game, one per file (see the module docstring)."""

   def __init__(self, project_path: str | Path | None = None) -> None:
      """!Starts with no document.
      @param project_path  the game's reference/project.json, or None (not known yet)
      """
      ## The game's reference/project.json, or None.
      self.project_path = Path(project_path).resolve() if project_path is not None else None
      ## Documents: resolved path -> Document.
      self._docs = {}
      ## Who holds each document: resolved path -> WeakSet of owners (an owner that is gone holds nothing).
      self._holders = {}

   # -- documents -------------------------------------------------------------------------------------------------

   def find(self, path: str | Path) -> Document | None:
      """!A file's shared Document, when one is open.
      @param path  the file
      @return Document, or None
      """
      return self._docs.get(Path(path).resolve())

   def open(self, path: str | Path, schema: str, owner: object, opener: Opener | None = None) -> Document:
      """!A file's shared Document: the open one, or opened now with opener (Document.open by default).
      @param path    the file
      @param schema  the schema it must have
      @param owner   who holds it (released with release(owner))
      @param opener  callable(path, schema) -> Document, for a loader's own opening (a file that does not exist yet)
      @return Document
      @throws DocumentError when the file is open with another schema
      """
      resolved = Path(path).resolve()
      self._prune()
      doc = self._docs.get(resolved)
      if doc is None:
         doc = (opener or _default_open)(resolved, schema)
         self._docs[resolved] = doc
      elif doc.schema != schema:
         raise DocumentError(f"{resolved} is open as {doc.schema}, not {schema}")
      self._hold(resolved, owner)
      return doc

   def adopt(self, doc: Document, owner: object) -> Document:
      """!Shares a Document a loader made itself (a new file). When the file is already open, that Document is the
      shared one: the caller uses the returned Document.
      @param doc    the Document (with a path)
      @param owner  who holds it
      @return the shared Document
      """
      if doc.path is None:
         return doc
      resolved = Path(doc.path).resolve()
      shared = self._docs.setdefault(resolved, doc)
      self._hold(resolved, owner)
      return shared

   def _hold(self, path: Path, owner: object) -> None:
      """!Records a holder.
      @param path   the resolved file
      @param owner  the holder
      @return None
      """
      self._holders.setdefault(path, weakref.WeakSet()).add(owner)

   def release(self, owner: object, keep: Iterable[Document] = ()) -> None:
      """!Drops an owner's holds (a page opened another file or starts empty); a Document nobody holds leaves the
      workspace, unless it has unsaved changes (the Studio's close question still counts it).
      @param owner  the holder
      @param keep   Documents the owner still holds
      @return None
      """
      kept = {Path(d.path).resolve() for d in keep if d.path is not None}
      for path, holders in self._holders.items():
         if path not in kept:
            holders.discard(owner)
      self._prune()

   def _prune(self) -> None:
      """!Drops the Documents nobody holds any more (released, or their owners are gone), unless they have unsaved
      changes (the Studio's close question still counts them; save_dirty() writes and then drops them).
      @return None
      """
      for path in [p for p, h in self._holders.items() if not h]:
         del self._holders[path]
      for path in [p for p, d in self._docs.items() if p not in self._holders and not d.dirty]:
         del self._docs[path]

   def documents(self) -> list[Document]:
      """!Every shared Document.
      @return Documents, in the order they opened
      """
      return list(self._docs.values())

   def dirty(self) -> list[Document]:
      """!The shared Documents with unsaved changes.
      @return Documents
      """
      return [d for d in self._docs.values() if d.dirty]

   def orphans(self) -> list[Document]:
      """!The Documents with unsaved changes that nobody holds any more (the page that changed them opened another
      file since): no page asks about them, so the Studio does.
      @return Documents
      """
      self._prune()
      return [d for p, d in self._docs.items() if d.dirty and p not in self._holders]

   def save_dirty(self) -> list[Path]:
      """!Writes every shared Document with unsaved changes (what a page did not save itself).
      @return the files written
      """
      written = []
      for doc in self.dirty():
         doc.save()
         written.append(doc.path)
      self._prune()   # released earlier, kept only while it had unsaved changes
      return written
