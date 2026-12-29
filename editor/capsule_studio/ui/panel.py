"""!The contract between editor panels and whatever hosts them.

Each editor is an EditorPanel: a self-contained widget that edits the host's
Document through capsule_studio.core. Each tool's window hosts its panels
in tabs (ui/*_shell.py); the Studio (ui/studio_shell.py) hosts those windows
as its pages, so the same panels run standalone and in the Studio. A panel
never opens files, owns menus or talks to another panel directly; it goes
through its PanelHost.

A host provides:
  - document:          the core Document being edited (may be replaced)
  - reports:           (problems, {key: AssetReport}) from the last validation
  - show_status(text): a short message for the status bar
  - run_edit(label, fn, document=None): calls fn() inside
                       (document or host.document).edit(label), turning
                       exceptions into a message instead of a crash; returns
                       True on success
  - selection_changed(): the panel's current_document() changed (another
                       map or tileset picked); the host updates Undo / Redo
Every page of the Studio (and its standalone tool) also provides, for plugin
panels (ui/plugin_tabs.py):
  - workspace:         the open game's shared documents (core.workspace), or
                       None in a standalone tool: a plugin opens the game's
                       other files through it, so every page shares them
  - project_path():    the game's reference/project.json, or None
A host of world panels (maps, tilesets) also provides:
  - project:           the core world Project (may be replaced)
  - changed():         the project was edited outside run_edit (a map or
                       tileset added); every panel is refreshed once, after
                       the current signal handler returns
  - shows_map():       whether a Map tab is hosted (extension panels offer to
                       follow its map only then); selected_map() and
                       select_map(name) read and set that tab's map
Undo and Redo act on the active panel's current_document().
A panel action that cannot run (no world, nothing chosen) says why with
explain(), never by returning silently; a panel with nothing to show greys
itself with widgets.set_enabled(self, False), which keeps its scroll bars.
[S2] A panel that edits files besides the host's Document (the text tables
and fonts an asset manifest names) lists them in extra_documents(); the
scene editor saves them with its manifest and counts them as unsaved changes.

Two guards keep one panel's mistake from breaking its host:
  - a panel may not set an instance attribute named like one of
    EditorPanel's methods (self.stop = QCheckBox() would hide stop(), which
    the host calls before saving): it raises HiddenMethodError at once, so
    the host refuses the panel with a message naming it;
  - a plugin panel's host hooks (HOST_HOOKS) are guarded by
    guard_plugin_panel(): an exception in one is reported (status bar, the
    registry's errors, stderr) and the hook gives EditorPanel's default,
    instead of stopping the page or a save.
"""
from __future__ import annotations

import functools
import sys
from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING, Any, Protocol

from PySide6 import QtWidgets

from .widgets import install_wheel_guard

if TYPE_CHECKING:
   from ..core.document import AssetReport, Document
   from ..core.world import Project

## Why a world panel's action did nothing while its host has no world (hosts give their own: no_world_reason).
NO_WORLD_REASON = "no world is open"
## Results of the last validation: (problems, {asset key: AssetReport}), or None before the first one.
Reports = tuple[list[str], dict[str | None, "AssetReport"]] | None


class PanelHost(Protocol):
   """!What every panel host provides (see the module docstring); for type annotations only."""

   ## The core Document being edited (may be replaced).
   document: Document
   ## Results of the last validation.
   reports: Reports

   def show_status(self, text: str) -> None:
      """!Shows a short message in the status bar.
      @param text  the message
      @return None
      """

   def run_edit(self, label: str, fn: Callable[[], object], document: Document | None = None) -> bool:
      """!Calls fn() inside (document or host.document).edit(label).
      @param label     undo label
      @param fn        the edit
      @param document  the Document to edit, or None for the host's
      @return True on success
      """

   def selection_changed(self) -> None:
      """!The panel's current_document() changed.
      @return None
      """


class HiddenMethodError(TypeError):
   """!A panel set an instance attribute named like one of EditorPanel's methods (it would hide the method)."""


class EditorPanel(QtWidgets.QWidget):
   """!Base class of every editor panel."""

   ## Identifier used on the command line (--panel) and in settings.
   panel_id = "panel"
   ## Tab title.
   title = "Panel"

   def __init__(self, host: PanelHost, parent: QtWidgets.QWidget | None = None) -> None:
      """!Creates the panel.
      @param host    PanelHost
      @param parent  parent widget
      """
      super().__init__(parent)
      ## The PanelHost this panel belongs to.
      self.host = host
      install_wheel_guard()   # the wheel scrolls the panel's pages over its fields (widgets.WheelGuard)

   def __setattr__(self, name: str, value: Any) -> None:
      """!Refuses an instance attribute that would hide one of EditorPanel's methods (protected_names()).
      @param name   the attribute
      @param value  its value
      @return None
      @throws HiddenMethodError naming the panel class and the method
      """
      if name in protected_names():
         raise HiddenMethodError(f"{type(self).__name__} sets self.{name}, which would hide EditorPanel.{name}() "
                                 f"(the host calls it); give the attribute another name")
      super().__setattr__(name, value)

   def host_project(self) -> Project | None:
      """!The host's world Project, for world panels.
      @return Project, or None (hosts of asset panels have none)
      """
      return getattr(self.host, "project", None)

   def explain(self, action: str, missing: str | None = None) -> bool:
      """!Says in the status bar why an action did nothing: no action returns silently. Without a world open the
      reason is the host's (WorldWindow.no_world_reason: open or make one); else "no <missing> is chosen".
      @param action   what was asked, as its button reads ("New tileset")
      @param missing  what it needs besides a world ("map", "tileset"), or None
      @return False (handlers that report success return it)
      """
      if self.host_project() is None:
         why = getattr(self.host, "no_world_reason", NO_WORLD_REASON)
      else:
         why = f"no {missing or 'entry'} is chosen"
      self.host.show_status(f"{action}: {why}")
      return False

   @property
   def doc(self) -> Document:
      """!The host's current Document.
      @return Document
      """
      return self.host.document

   def current_document(self) -> Document | None:
      """!The document Undo / Redo should act on while this panel is active.
      @return a core Document, or None
      """
      return getattr(self.host, "document", None)

   def extra_documents(self) -> list[Document]:
      """![S2] Documents this panel edits besides the host's (saved and asked about with it).
      @return Documents (default none)
      """
      return []

   def document_replaced(self) -> None:
      """!Called when the host switches to another Document (new/open).
      Default: refresh().
      @return None
      """
      self.refresh()

   def refresh(self) -> None:
      """!Called after every change to the Document (edits, undo, redo).
      Panels re-read what they show; selection should survive.
      @return None
      """
      pass

   def reports_changed(self) -> None:
      """!Called when new validation results are in host.reports.
      @return None
      """
      pass

   def stop(self) -> None:
      """!Called before the panel is hidden or the host closes (stop timers).
      @return None
      """
      pass

   def commit(self) -> None:
      """!Called before the host saves or asks about unsaved changes: puts what is being typed into the document
      (the project settings and audio editor ask every panel). Default: nothing.
      @return None
      """
      pass

   def open_file(self, path: Path) -> bool:
      """!Opens a file of one of the suffixes the panel registered (add_panel(needs="file", suffixes=...)): the
      plugin-panel launcher calls it with the file it was given. Default: opens nothing.
      @param path  the file
      @return True when it opened (the panel reports a failure itself, in the host's status bar)
      """
      return False


## The panel methods hosts call (ui/*_shell.py, plugin_tabs.py, panel_window.py): guarded on plugin panels.
HOST_HOOKS = ("current_document", "extra_documents", "document_replaced", "refresh", "reports_changed", "stop",
              "commit", "open_file")


@functools.cache
def protected_names() -> frozenset[str]:
   """!The names a panel may not set as instance attributes: EditorPanel's own methods and properties.
   @return the names
   """
   return frozenset(n for n, v in vars(EditorPanel).items()
                    if not n.startswith("_") and (callable(v) or isinstance(v, property)))


def guard_plugin_panel(panel: EditorPanel, plugin: str, errors: list[tuple[str, str]] | None = None) -> None:
   """!Guards a plugin panel's host hooks: an exception in one is reported once (the registry's errors, stderr) and
   in the status bar each time, and the hook gives EditorPanel's default result, so the page and its saves go on.
   @param panel   the plugin panel
   @param plugin  its plugin's id (named in the reports)
   @param errors  the registry's errors list (plugin, message), or None
   @return None
   """
   reported: set[str] = set()

   def guarded(name: str, method: Callable[..., Any]) -> Callable[..., Any]:
      """!One hook, guarded.
      @param name    the hook
      @param method  the panel's bound method
      @return the guarded method
      """
      @functools.wraps(method)
      def call(*args: Any, **kwargs: Any) -> Any:
         try:
            return method(*args, **kwargs)
         except Exception as e:   # a plugin's bug: reported, the host goes on with the default
            message = f"panel {getattr(panel, 'title', type(panel).__name__)}: {name}() failed: {type(e).__name__}: {e}"
            if name not in reported:
               reported.add(name)
               if errors is not None:
                  errors.append((plugin, message))
               print(f"capsule-studio: plugin {plugin}: {message}", file=sys.stderr)
            show = getattr(panel.host, "show_status", None)
            if callable(show):
               show(f"Plugin {plugin}: {message}")
            return getattr(EditorPanel, name)(panel, *args, **kwargs)
      return call

   for name in HOST_HOOKS:
      # Set past EditorPanel.__setattr__: the guarded hook is the panel's own method, wrapped.
      QtWidgets.QWidget.__setattr__(panel, name, guarded(name, getattr(panel, name)))


def report_for(host: PanelHost, key: str | None) -> AssetReport | None:
   """!The validation report of one asset.
   @param host  PanelHost
   @param key   asset key
   @return AssetReport, or None before the first validation
   """
   reports = host.reports[1] if host.reports else {}
   return reports.get(key)
