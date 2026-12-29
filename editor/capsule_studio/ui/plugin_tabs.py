"""!Plugin panels on any page: the panels the open game's plugins register for a page's host id, kept in step with
the game.

The World page and the map editor have always shown extension panels (ui/world_shell.py). Every other page hosts
them through a PluginTabs: the scene editor and Assets page (registry.SCENE_EDITOR), the battle editor and Battle
page (BATTLE_EDITOR: a page of its Plugins group), the project settings and Project page (PROJECT_SETTINGS) and the
audio editor and Audio page (AUDIO_EDITOR). A page

  - makes one PluginTabs with its host id and two callbacks: add(panel, title) puts a panel where the page's own
    panels are (a tab, a navigator page) and into the page's panels list, remove(panel) takes it out again;
  - calls load_for(file) when it opens a file: the plugins of the game the file belongs to load (the Studio's open
    game, else the project.json found above the file) and their panels for this host appear; another game's go;
  - counts extra_documents() with its own files: the page's Save, unsaved mark and close question cover the files
    its plugin panels edit beside the page's Document.

A plugin panel gets the page as its host (ui/panel.py PanelHost): document, run_edit(), show_status(),
selection_changed(); workspace (the open game's shared documents, core.workspace, or None standalone) and
project_path() (the game's reference/project.json, or None). It opens the game's other files through the workspace,
so every page shows the same Document of a file.
"""
from __future__ import annotations

from collections.abc import Callable
from pathlib import Path
from typing import TYPE_CHECKING

from PySide6 import QtWidgets

from ..plugins import loader
from .panel import guard_plugin_panel
from .panes import fit_panel

if TYPE_CHECKING:
   from ..core.document import Document
   from ..plugins.registry import Registry
   from .panel import EditorPanel

## callable(panel, title) -> False when the page has no place for it (a tool showing one panel alone), else None:
## puts a plugin panel on the page (and into its panels list).
AddPanel = Callable[["EditorPanel", str], "bool | None"]
## callable(panel): takes a plugin panel off the page (and out of its panels list).
RemovePanel = Callable[["EditorPanel"], None]


class PluginTabs:
   """!A page's plugin panels (see the module docstring)."""

   def __init__(self, host: QtWidgets.QMainWindow, host_id: str, add: AddPanel, remove: RemovePanel) -> None:
      """!Starts with the studio's own extensions (no game's plugins yet).
      @param host     the page (a PanelHost)
      @param host_id  its host id (plugins.registry.PAGE_HOSTS)
      @param add      callable(panel, title): puts a panel on the page
      @param remove   callable(panel): takes it off
      """
      ## The page.
      self.host = host
      ## Its host id.
      self.host_id = host_id
      ## Puts a panel on the page.
      self._add = add
      ## Takes a panel off the page.
      self._remove = remove
      ## The studio's own extensions plus the open game's plugins.
      self.registry = loader.builtin_registry().copy()
      ## Plugin ids the open game loaded (dropped when another game's file opens).
      self._loaded = []
      ## The open game's reference/project.json, or None.
      self.project_path = None
      ## Panels shown: panel id -> EditorPanel.
      self.panels = {}
      self.sync()

   def load_for(self, file: str | Path | None) -> list[str]:
      """!Loads the plugins of the game a file belongs to and shows their panels for this page.
      @param file  the file the page opened (or None: no game)
      @return the problems loading (plugin and message), also shown in the status bar
      """
      workspace = getattr(self.host, "workspace", None)
      known = workspace.project_path if workspace is not None else None
      ids, path = loader.load_game_plugins(self.registry, file, self._loaded, known)
      self._loaded = ids
      self.project_path = path
      self.sync()
      failed = [f"{where}: {msg}" for where, msg in self.registry.errors]
      self.registry.errors.clear()
      if failed:
         self.host.show_status("Some plugins were not loaded: " + "; ".join(failed))
      return failed

   def sync(self) -> None:
      """!Adds the panels registered for this page (and removes those of plugins no longer loaded).
      @return None
      """
      specs = {s.panel_id: s for s in self.registry.panels(self.host_id)}
      for pid in [k for k in self.panels if k not in specs]:
         panel = self.panels.pop(pid)
         panel.stop()
         self._remove(panel)
         panel.deleteLater()
      for pid, spec in specs.items():
         if pid in self.panels:
            continue
         try:
            panel = spec.factory(self.host)
         except Exception as e:   # a broken plugin panel must not stop the page
            self.registry.errors.append((spec.plugin, f"panel {pid}: {e}"))
            continue
         guard_plugin_panel(panel, spec.plugin, self.registry.errors)   # its hooks' errors reported, not raised
         fit_panel(panel)   # [RZ] scroll bars instead of a page larger than the screen
         panel.title = spec.title   # pages that relabel their navigator (the Battle page) read the panel's title
         if self._add(panel, spec.title) is False:
            panel.deleteLater()   # no place for it on this page
            continue
         self.panels[pid] = panel
         panel.document_replaced()

   def extra_documents(self) -> list[Document]:
      """!The files the plugin panels edit beside the page's Document (EditorPanel.extra_documents()).
      @return Documents, each once
      """
      seen = set()
      out = []
      for panel in self.panels.values():
         for d in panel.extra_documents():
            if id(d) not in seen:
               seen.add(id(d))
               out.append(d)
      return out

   def unsaved(self) -> bool:
      """!Whether a file a plugin panel edits has unsaved changes.
      @return True when one has
      """
      return any(d.dirty for d in self.extra_documents())

   def save(self) -> None:
      """!Writes the files the plugin panels changed.
      @return None
      @throws DocumentError, OSError when one cannot be written (the page reports it)
      """
      for d in self.extra_documents():
         if d.dirty:
            d.save()
