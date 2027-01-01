"""!Runs what a game's plugins hold in Python, for the native editor: it starts this text with the Python editor's
folder on the import path, writes one JSON request a line and reads one JSON answer a line.

A request is {"call": NAME, "project": reference/project.json, ...}; the functions below named in CALLS answer it. An
answer is {"result": VALUE, "printed": TEXT}, {"refused": MESSAGE} for an error with a message of its own, or
{"failed": "TYPE: MESSAGE"} for a plugin's bug. "sources" is always {path: data} of the files with unsaved changes.
"""
from __future__ import annotations

import sys

sys.path[:] = [folder for folder in sys.path if folder]   # never the current folder

import contextlib  # noqa: E402
import copy  # noqa: E402
import io  # noqa: E402
import json  # noqa: E402
import os  # noqa: E402
from pathlib import Path  # noqa: E402
from typing import Any  # noqa: E402

from capsule_studio.core import engine, plugin_data  # noqa: E402
from capsule_studio.core.document import Document, DocumentError  # noqa: E402
from capsule_studio.plugins import loader, manifest, native_remote, project, purity, registry, view  # noqa: E402

sys.dont_write_bytecode = True   # plugins are read from the game's folder, which gets no files of Python's own

## Errors whose text is a message for the user.
MESSAGES = (DocumentError, plugin_data.PluginDataError, engine.EngineNotFound, ValueError, OSError)
## The schema of world files.
WORLD_SCHEMA = "capsule.world/1"
## The schema of project manifests.
PROJECT_SCHEMA = "capsule.project/1"
## The kinds of contributions a registry holds.
KINDS = ("panel", "tool", "overlay", "hover", "command", "validator", "template", "designer", "format", "preview",
         "bestiary_tab", "bestiary_importer", "bestiary_validator", "rename_hook")


class Loaded:
   """!A game's plugins."""

   def __init__(self, folders: list[str]) -> None:
      """!Loads plugin folders after the studio's own extensions.
      @param folders  the folders, in order
      """
      ## Everything registered.
      self.registry = loader.builtin_registry().copy()
      own = len(self.registry._items)
      self.registry.errors = []
      loader.load_folders(self.registry, folders)
      ## Only what the game's plugins registered.
      self.own = registry.Registry()
      self.own._items = self.registry._items[own:]


## Loaded plugins by the game's project manifest.
GAMES: dict[str, Loaded] = {}
## Loaded connectors by the game's project manifest: {plugin id: connectors.Plugin}.
CONNECTORS: dict[str, dict[str, Any]] = {}
## The native panels on screen by the game's project manifest.
PANELS: dict[str, native_remote.Panels] = {}


def loaded(request: dict[str, Any]) -> Loaded:
   """!The plugins of the request's game (loaded again when this program started anew).
   @param request  the request
   @return Loaded
   """
   path = request["project"]
   if path not in GAMES:
      GAMES[path] = Loaded(project.plugin_folders(path, project.game_of(path)))
   return GAMES[path]


def connectors_of(request: dict[str, Any]) -> dict[str, Any]:
   """!The connectors of the request's game.
   @param request  the request
   @return {plugin id: connectors.Plugin}
   """
   if request["project"] not in CONNECTORS:
      connectors(request)
   return CONNECTORS[request["project"]]


class Unsaved:
   """!Documents of a game's files, with the unsaved data given (a store of core.plugin_data)."""

   def __init__(self, sources: dict[str, Any]) -> None:
      """!Wraps the unsaved data.
      @param sources  {path: data}
      """
      ## Data that replaces files.
      self.sources = {Path(path).resolve(): data for path, data in sources.items()}
      ## Opened Documents.
      self.docs = {}
      for path in self.sources:
         self.document(path)

   def document(self, path: str | Path, schema: str | None = None) -> Document:
      """!A file's Document.
      @param path    the file
      @param schema  its schema, or None to read it from the file
      @return Document
      """
      path = Path(path).resolve()
      if path not in self.docs:
         if path in self.sources:
            data = copy.deepcopy(self.sources[path])
            self.docs[path] = Document(data, path, schema or data.get("schema"))
         else:
            self.docs[path] = Document.open(path, schema or plugin_data.schema_of(path))
      return self.docs[path]

   def opened(self) -> list[Document]:
      """!The Documents opened so far.
      @return list
      """
      return list(self.docs.values())

   def changed(self) -> list[list[Any]]:
      """!The files whose Documents were edited here.
      @return [[path, schema, data]]
      """
      return [[str(path), doc.schema, doc.data] for path, doc in self.docs.items() if doc.revision]


def world_of(path: str | Path, sources: dict[str, Any]) -> Any:
   """!A world with the unsaved data given.
   @param path     world.json
   @param sources  {path: data}
   @return core.world.Project
   """
   from capsule_studio.core.world import Project
   world = Project.open(path)
   for file, data in sources.items():
      doc = world.document(file, data.get("schema"))
      doc.data = data
      doc.revision += 1
   return world


## The world the last request about one was for; a request without "sources" is about the same one.
SHOWN: dict[str, Any] = {}


def shown_world(request: dict[str, Any]) -> Any:
   """!The world a request reads.
   @param request  "world", and "sources" unless nothing changed since the last request about it
   @return core.world.Project
   """
   if "sources" in request:
      SHOWN["world"] = None
      SHOWN["world"] = world_of(request["world"], request["sources"])
   return SHOWN["world"]


def finding(found: registry.Diagnostic) -> dict[str, Any]:
   """!A validator's finding as JSON.
   @param found  registry.Diagnostic
   @return dict
   """
   return {"level": found.level, "message": str(found.message), "map": found.map,
           "at": list(found.at) if found.at is not None else None, "plugin": found.plugin}


# -- loading -----------------------------------------------------------------------------------------------------------

def load(request: dict[str, Any]) -> dict[str, Any]:
   """!Loads the game's plugins and says what they registered.
   @param request  "folders": the plugin folders
   @return {"plugins", "errors", one list per kind}
   """
   found = GAMES[request["project"]] = Loaded(request["folders"])
   PANELS.pop(request["project"], None)   # they are of the plugins as they were before
   reg, own = found.registry, found.own
   shown = {
      "panel": lambda o: {"plugin": o.plugin, "id": o.panel_id, "title": o.title, "hosts": list(o.hosts),
                          "shown": o.shown_if is None or bool(o.shown_if(reg)), "needs": o.needs,
                          "suffixes": list(o.suffixes), "native": o.native is not None},
      "tool": lambda o: {"id": o.id, "label": o.label, "tooltip": o.tooltip, "stroke": o.stroke,
                         "options": type(o).options is not registry.MapTool.options},
      "overlay": lambda o: {"id": o.id, "title": o.title},
      "command": lambda o: {"plugin": o.plugin, "group": o.group, "name": o.name, "help": o.help},
      "template": str,
      "designer": lambda o: {"id": o.system_id, "title": o.title},
      "format": lambda o: {"id": o.id, "title": o.title, "suffix": o.suffix, "plugin": o.plugin,
                           "exports": o.can_export(), "imports": o.can_import()},
      "preview": lambda o: {"id": o.id, "title": o.title, "plugin": o.plugin, "points": list(o.attach_points)},
      "bestiary_tab": lambda o: {"plugin": o.plugin, "id": o.tab_id, "title": o.title},
      "bestiary_importer": lambda o: {"id": o.id, "title": o.title, "description": o.description,
                                      "filter": o.file_filter},
   }
   out = {kind: [[pid, shown[k](o) if k in shown else None] for k, pid, o in own._items if k == kind]
          for kind in KINDS}
   out["plugins"] = [{"id": pid, "title": info.title, "connector": info.connector is not None}
                     for pid, info in reg.plugins.items() if not info.builtin]
   out["errors"] = [[where, message] for where, message in reg.errors]
   return out


def connectors(request: dict[str, Any]) -> list[dict[str, Any]]:
   """!Loads the connectors of the plugins the project manifest lists.
   @param request  "sources": the project manifest when it has unsaved changes
   @return [{"id", "title", "folder", "points", "resolves", "validates", "files"}]
   @throws PluginDataError when one cannot be loaded
   """
   c = plugin_data.tool()
   try:
      found = c.load_plugins(c.Game(request["project"], sources_of(request)))
   except c.ConnectorError as e:
      raise plugin_data.PluginDataError(str(e)) from None
   CONNECTORS[request["project"]] = {p.plugin_id: p for p in found}
   return [{"id": p.plugin_id, "title": p.title, "folder": str(p.folder), "points": p.spec.describe(),
            "resolves": len(p.spec.resolvers), "validates": len(p.spec.validators), "files": [str(f) for f in p.files]}
           for p in found]


def sources_of(request: dict[str, Any]) -> dict[Path, Any]:
   """!The request's unsaved data by path.
   @param request  the request
   @return {Path: data}
   """
   return {Path(path): data for path, data in request.get("sources", {}).items()}


def hooks(request: dict[str, Any]) -> list[list[Any]]:
   """!Runs a connector's resolve and validate hooks on records that are already checked and resolved.
   @param request  "plugin", "records": [[point, name, where, block, number, values]], "numbers": {kind: {name: n}}
   @return [[severity, message, point, name]]
   """
   c = plugin_data.tool()
   plugin = connectors_of(request)[request["plugin"]]
   game = c.Game(request["project"], sources_of(request))
   game._numbers = request["numbers"]
   records = [c.Record(attach, name, where, block, number, values)
              for attach, name, where, block, number, values in request["records"]]
   problems = []
   ctx = c.Context(game, plugin, records, problems)
   for stage, fns in (("resolve", plugin.spec.resolvers), ("validate", plugin.spec.validators)):
      for fn in fns:
         for record in records:
            c._call(plugin, stage, problems, fn, record, ctx)
   return [[p.severity, p.message, *p.record] for p in problems]


# -- plugin data -------------------------------------------------------------------------------------------------------

def data_of(request: dict[str, Any]) -> plugin_data.PluginData:
   """!The game's plugin data with its unsaved changes.
   @param request  the request
   @return core.plugin_data.PluginData
   """
   data = plugin_data.PluginData(request["project"], Unsaved(request["sources"]))
   if request["project"] in CONNECTORS:   # otherwise it loads them when it needs them
      data._plugins = list(CONNECTORS[request["project"]].values())
   return data


def export(request: dict[str, Any]) -> str:
   """!A plugin's blocks as a file of one of its formats.
   @param request  "format"
   @return the text
   """
   return data_of(request).export(loaded(request).registry.find("format", request["format"]))


def changes(request: dict[str, Any]) -> list[list[Any]]:
   """!The block changes a format's file makes.
   @param request  "format", "text"
   @return [[point, record, block or None]]
   """
   fmt = loaded(request).registry.find("format", request["format"])
   return [list(change) for change in data_of(request).import_changes(fmt, request["text"])]


def preview(request: dict[str, Any]) -> str:
   """!A preview of a record.
   @param request  "preview", "point", "name", "block"
   @return the text
   """
   shown = loaded(request).registry.find("preview", request["preview"])
   return str(shown.render(data_of(request), request["point"], request["name"], request["block"]))


# -- native panels -----------------------------------------------------------------------------------------------------

def panel(request: dict[str, Any]) -> dict[str, Any]:
   """!A native panel's form, after what the user did.
   @param request  "view", "panel", "event" (see plugins/native_remote.py)
   @return {"form", "steps", "problems", "status", "opened"}
   """
   if request["project"] not in PANELS:
      PANELS[request["project"]] = native_remote.Panels(request["project"], loaded(request).registry)
   return PANELS[request["project"]].answer(request)


# -- validators, renames, the bestiary, map tools ----------------------------------------------------------------------

def validate(request: dict[str, Any]) -> list[dict[str, Any]]:
   """!The plugins' validators over a world.
   @param request  "world", "map"
   @return findings
   """
   world = shown_world(request)
   return [finding(d) for d in loaded(request).own.validate(world, request["map"])]


def rename(request: dict[str, Any]) -> dict[str, Any]:
   """!The plugins' rename hooks.
   @param request  "kind", "old", "new", "label"
   @return {"places": [text], "changed": [[path, schema, data]]}
   """
   files = Unsaved(request["sources"])
   change = registry.RenameChange(request["kind"], request["old"], request["new"], request["label"], files.document,
                                  Path(request["project"]))
   places = []
   for plugin_id, hook in loaded(request).own.rename_hooks():
      try:
         places += [f"{plugin_id}: {where}" for where in hook(change) or []]
      except DocumentError:
         raise
      except Exception as e:
         raise DocumentError(f"plugin {plugin_id}: its rename hook failed: {type(e).__name__}: {e}") from e
   return {"places": places, "changed": files.changed()}


def bestiary_of(request: dict[str, Any]) -> Any:
   """!The game's bestiary with its unsaved changes.
   @param request  the request
   @return core.bestiary.Bestiary
   """
   from capsule_studio.core.bestiary import Bestiary
   world = world_of(request["world"], request["sources"]) if request.get("world") else None
   if world is not None:
      return Bestiary.open(request["project"], world)
   b = Bestiary.open(request["project"])
   for doc in b.documents():
      doc.data = request["sources"].get(str(doc.path), doc.data)
   return b


def check_bestiary(request: dict[str, Any]) -> list[dict[str, Any]]:
   """!The plugins' bestiary validators.
   @param request  the request
   @return findings
   """
   return [finding(d) for d in loaded(request).own.validate_bestiary(bestiary_of(request))]


def import_bestiary(request: dict[str, Any]) -> dict[str, Any]:
   """!Runs a bestiary importer.
   @param request  "importer", "source", "options"
   @return {"report": [text], "data": the bestiary}
   """
   b = bestiary_of(request)
   data = copy.deepcopy(b.doc.data)
   report = loaded(request).registry.bestiary_importer(request["importer"]).run(b, data, Path(request["source"]),
                                                                                request["options"])
   return {"report": [str(line) for line in report or []], "data": data}


def map_view(world: Any, name: str) -> tuple[view.MapView, list[str]]:
   """!A map as tools and overlays see it.
   @param world  the world
   @param name   the map
   @return (plugins.view.MapView, the list its status lines go to)
   """
   lines = []
   return view.MapView(world, name, None, lines.append), lines


def overlay(request: dict[str, Any]) -> list[list[Any]]:
   """!An overlay's cells.
   @param request  "overlay", "cells": [[x, y, attribute cell or None]]
   @return [[x, y, color or None, text or None]] of the cells it shows something on
   """
   shown = next(o for o in loaded(request).own.map_overlays() if o.id == request["overlay"])
   draw = shown.prepare(map_view(shown_world(request), request["map"])[0])
   out = []
   for x, y, cell in request["cells"]:
      color, text = draw(x, y, cell)
      if color is not None or text:
         out.append([x, y, list(color) if color is not None else None, text])
   return out


def hover(request: dict[str, Any]) -> list[str]:
   """!The plugins' texts about a cell.
   @param request  "x", "y", "cell"
   @return [text]
   """
   shown = map_view(shown_world(request), request["map"])[0]
   out = []
   for fn in loaded(request).own.hover_texts():
      try:
         text = fn(shown, request["x"], request["y"], request["cell"])
      except Exception as e:   # a broken extension must not break hovering
         text = f"({e})"
      if text:
         out.append(str(text))
   return out


def tool(request: dict[str, Any]) -> dict[str, Any]:
   """!Applies a map tool's stroke.
   @param request  "tool", "cells": [[x, y]]
   @return {"changed": [[path, schema, data, label]], "status": [text]}
   """
   world = world_of(request["world"], request["sources"])
   for doc in world.documents():
      doc.revision = 0
   shown, lines = map_view(world, request["map"])
   used = next(t for t in loaded(request).own.map_tools() if t.id == request["tool"])
   used.apply(shown, [tuple(cell) for cell in request["cells"]])
   changed = [[str(doc.path), doc.schema, doc.data, doc.undo_label() or used.label] for doc in world.documents()
              if doc.revision]
   return {"changed": changed, "status": lines}


## The requests answered.
CALLS = {fn.__name__: fn for fn in (load, connectors, hooks, export, changes, preview, panel, validate,
                                    rename, check_bestiary, import_bestiary, overlay, hover, tool)}


def answer(request: dict[str, Any]) -> dict[str, Any]:
   """!Runs one request.
   @param request  the request
   @return the answer
   """
   printed = io.StringIO()
   try:
      with contextlib.redirect_stdout(printed):
         result = CALLS[request["call"]](request)
      return {"result": result, "printed": printed.getvalue()}
   except (manifest.ManifestError, purity.PurityError, loader.PluginError, *MESSAGES) as e:
      return {"refused": str(e), "printed": printed.getvalue()}
   except Exception as e:   # a plugin's bug must not end this program
      return {"failed": f"{type(e).__name__}: {e}", "printed": printed.getvalue()}


def main() -> None:
   """!Answers requests until the input ends.
   @return None
   """
   out = os.fdopen(os.dup(sys.stdout.fileno()), "w", encoding="utf-8", newline="\n")
   os.dup2(sys.stderr.fileno(), sys.stdout.fileno())   # what native code or a child prints is no answer
   for line in io.TextIOWrapper(sys.stdin.buffer, encoding="utf-8"):
      try:
         text = json.dumps(answer(json.loads(line)))
      except (TypeError, ValueError) as e:
         text = json.dumps({"failed": f"{type(e).__name__}: {e}"})
      out.write(text + "\n")
      out.flush()


main()
