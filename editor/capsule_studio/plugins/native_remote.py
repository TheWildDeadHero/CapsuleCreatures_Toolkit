"""!Native panels (plugins/native.py) for an editor that is not written in Python.

Such an editor runs plugins in a Python program beside it and draws their native panels itself. That program passes
the editor's requests to Panels.answer(), which gives the panel's form and what the user's action changed. All of it
is plain JSON; the files stay the editor's: it sends the data of those with unsaved changes, and makes the changes
in an answer itself, as undo steps of its own.

A request: {"view": one number per panel on screen, "panel": its id, "part": what it is, one of PARTS ("panel" when left
out), "sources": {path: data} of the files with unsaved changes, "event": native.Event as an object, or None to only ask
for the form}.

Its answer: {"form": the form, which passed native.check_form(), "steps": [[label, [[path, schema, data]]]] the files
each change left, in order, "problems": [[label, text]] of the changes that were refused, "status": [text] for the
status bar, "opened": [[path, schema]] of the files the panel works on}.
"""
from __future__ import annotations

import copy
import sys
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING, Any

from ..core import manifest_io
from ..core.document import Document, DocumentError
from . import native
from .native_host import Host, failure_form, failure_text

if TYPE_CHECKING:
   from .registry import NativeFactory, Registry

## What a request's "part" can be: a page (add_native_panel()), a tab of the Bestiary page, a map tool's settings.
PARTS = ("panel", "bestiary_tab", "tool")
## What a file on disk looked like when it was read: its time of change in nanoseconds and its size.
Stamp = tuple[int, int]


def _stamp(path: Path) -> Stamp | None:
   """!What tells that a file changed on disk.
   @param path  the file
   @return Stamp, or None when it cannot be read
   """
   try:
      found = path.stat()
   except OSError:
      return None
   return found.st_mtime_ns, found.st_size


class RemoteHost(Host):
   """!What a native panel gets when its editor is another program: copies of the files, and a note of what changed."""

   def __init__(self, project: Path) -> None:
      """!Starts without files.
      @param project  the game's reference/project.json
      """
      super().__init__()
      ## The game.
      self._project = project
      ## The editor's unsaved data: resolved path -> data.
      self._sources = {}
      ## The state of each Document that is as its file: resolved path -> (Stamp, revision).
      self._clean = {}
      ## The changes made since take(): [label, [[path, schema, data]]].
      self._steps = []
      ## The changes refused since take(): [label, text].
      self._problems = []
      ## Lines for the status bar since take().
      self._lines = []

   def follow(self, sources: dict[str, Any]) -> None:
      """!Takes over what the editor's files hold now. A Document the panel keeps stays the same object.
      @param sources  {path: data} of the files with unsaved changes; the others are as on disk
      @return None
      """
      self._sources = {Path(path).resolve(): data for path, data in sources.items()}
      for path, doc in list(self._docs.items()):
         if path in self._sources:
            self._replace(path, doc, self._sources[path])
         elif self._clean.get(path) != (_stamp(path), doc.revision):
            stamp = _stamp(path)
            try:
               self._replace(path, doc, manifest_io.load(path))
            except (OSError, ValueError):   # gone or broken: opening it again says so to the panel
               del self._docs[path]
               self._forget_data()
               continue
            self._clean[path] = (stamp, doc.revision)

   def _replace(self, path: Path, doc: Document, data: Any) -> None:
      """!Gives a Document other data. The editor keeps the history, so there is none here.
      @param path  its resolved path
      @param doc   the Document
      @param data  the data
      @return None
      """
      self._clean.pop(path, None)
      doc._undo.clear()
      doc._redo.clear()
      if doc.data != data:
         doc.data = data
         doc._notify()

   def take(self) -> dict[str, Any]:
      """!What happened since the last call.
      @return the answer's "steps", "problems", "status" and "opened" (see the module docstring)
      """
      taken = {"steps": self._steps, "problems": self._problems, "status": self._lines,
               "opened": [[str(path), doc.schema] for path, doc in self._docs.items()]}
      self._steps, self._problems, self._lines = [], [], []
      return taken

   # -- Host ---------------------------------------------------------------------------------------------------------

   def project_path(self) -> Path | None:
      """!See Host.project_path().
      @return Path
      """
      return self._project

   def say(self, text: str) -> None:
      """!See Host.say().
      @param text  the line
      @return None
      """
      self._lines.append(str(text))

   def _open(self, path: Path, schema: str) -> Document:
      """!See Host._open(): the editor's unsaved data, or the file.
      @param path    the resolved file
      @param schema  its schema
      @return Document
      @throws DocumentError, OSError when it cannot be opened
      """
      sources = self._sources   # local name for "in": Doxygen 1.12 misreads "in self.x"
      if path in sources:
         data = sources[path]
         found = data.get("schema") if isinstance(data, dict) else None
         if found != schema:
            raise DocumentError(f"{path} is open as {found}, not {schema}")
         return Document(data, path, schema)
      stamp = _stamp(path)
      try:
         doc = Document.open(path, schema)
      except ValueError as e:   # no JSON
         raise DocumentError(f"{path}: {e}") from e
      self._clean[path] = (stamp, doc.revision)
      return doc

   def _unsaved(self) -> list[tuple[Path, str]]:
      """!See Host._unsaved().
      @return (resolved file, schema) for each
      """
      found = [(path, data.get("schema")) for path, data in self._sources.items() if isinstance(data, dict)]
      return [(path, schema) for path, schema in found if isinstance(schema, str)]

   def _run_edit(self, label: str, change: Callable[[], None], document: Document) -> bool:
      """!See Host._run_edit(): notes the files it changed, for the editor.
      @param label     what Undo calls it
      @param change    callable() that changes the document
      @param document  the Document
      @return True when it went through
      """
      before = {path: doc.revision for path, doc in self._docs.items()}
      try:
         with document.edit(label):
            change()
      except DocumentError as e:
         self._problems.append([label, str(e)])
         return False
      changed = [[str(path), doc.schema, copy.deepcopy(doc.data)] for path, doc in self._docs.items()
                 if doc.revision != before.get(path, 0)]   # copied: the panel's next change is another step
      if changed:
         self._steps.append([label, changed])
      return True


class _Shown:
   """!A panel on the editor's screen."""

   def __init__(self, project: Path, title: str, factory: NativeFactory) -> None:
      """!Makes the plugin's panel.
      @param project  the game's reference/project.json
      @param title    its title
      @param factory  makes the panel
      """
      ## Its title, for messages.
      self.title = title
      ## What it works through.
      self.host = RemoteHost(project)
      ## The plugin's panel.
      self.panel = factory(self.host)
      ## The failure reported last ("" for none), so one that stays is printed once.
      self.reported = ""
      if not isinstance(self.panel, native.NativePanel):
         raise TypeError(f"a native panel derives from NativePanel, not {type(self.panel).__name__}")

   def start(self) -> native.Node | None:
      """!Tells the panel that a game is open.
      @return the form of its failure, or None
      """
      try:
         self.panel.game_changed()
      except Exception as e:
         return self.failed("game_changed()", e)
      return None

   def failed(self, where: str, error: Exception) -> native.Node:
      """!What shows instead of the form.
      @param where  what failed
      @param error  the exception
      @return the form
      """
      text = failure_text(self.title, where, error)
      if text != self.reported:
         self.reported = text
         print(f"capsule-studio: {text}", file=sys.stderr)
      return failure_form(text)

   def handle(self, event: dict[str, Any]) -> None:
      """!Passes on what the user did.
      @param event  native.Event as an object
      @return None
      """
      try:
         self.panel.handle(native.Event(**event))
      except Exception as e:
         text = f"{self.title}: {event.get('id')}: {type(e).__name__}: {e}"
         print(f"capsule-studio: {text}", file=sys.stderr)
         self.host.say(text)

   def form(self) -> native.Node:
      """!What the panel shows now.
      @return the form, or why there is none
      """
      try:
         form = self.panel.form()
         native.check_form(form)
      except Exception as e:   # a plugin's bug, or a file it cannot read
         return self.failed("form()", e)
      self.reported = ""
      return form


class Panels:
   """!The native panels one editor shows of a game."""

   def __init__(self, project: str | Path, registry: Registry) -> None:
      """!Starts with none.
      @param project   the game's reference/project.json
      @param registry  the game's plugins
      """
      ## The game.
      self._project = Path(project).resolve()
      ## Where the panels are registered.
      self._registry = registry
      ## The panels by the request's "view".
      self._shown = {}

   def _make(self, part: str, panel_id: str) -> _Shown:
      """!Makes a panel.
      @param part      one of PARTS
      @param panel_id  its id
      @return the panel
      @throws DocumentError when the game has no such native panel
      """
      title, factory = "", None
      if part == "panel":
         spec = self._registry.panel(panel_id)
         if spec is not None:
            title, factory = spec.title, spec.native
      elif part == "bestiary_tab":
         tab = next((t for t in self._registry.bestiary_tabs() if t.tab_id == panel_id), None)
         if tab is not None:
            title, factory = tab.title, tab.factory
      elif part == "tool":
         tool = next((t for t in self._registry.map_tools() if t.id == panel_id), None)
         if tool is not None and tool.has_options():
            title, factory = tool.label, tool.options
      if factory is None:
         raise DocumentError(f"no native {part.replace('_', ' ')} {panel_id!r}")
      return _Shown(self._project, title, factory)

   def answer(self, request: dict[str, Any]) -> dict[str, Any]:
      """!Answers a request of the editor (see the module docstring). A "view" it does not know gets a new panel.
      @param request  the request
      @return the answer
      @throws DocumentError when the game has no such native panel
      """
      view = request["view"]
      known = self._shown   # a local name: Doxygen 1.12 misreads "in self.x"
      failure = None
      if view not in known:
         known[view] = self._make(request.get("part", PARTS[0]), request["panel"])
         known[view].host.follow(request["sources"])
         failure = known[view].start()
      shown = known[view]
      shown.host.follow(request["sources"])
      if request.get("event") is not None:
         shown.handle(request["event"])
      form = failure or shown.form()
      return {"form": form, **shown.host.take()}
