"""!Runs a game's plugins for the C# editor: plugins are Python code, so what they declare and check is asked here.

Reads one JSON object from standard input and writes one to standard output:
  engine   the engine's folder
  editor   the Python editor's source folder, or null (then only connectors can be asked)
  project  the game's reference/project.json
  sources  {path: value}: files as they are in the editor, with their unsaved changes
  calls    a list of [name, {argument: value}]
The answer is a list with {"result": value} or {"error": text} for each call. A call that edits documents gives the
changed ones as {path: value} under "changed"; nothing is written to disk here.
"""
from __future__ import annotations

import argparse
import contextlib
import json
import os
import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

## A JSON value.
Json = Any


class Host:
   """!The calls the editor can make."""

   def __init__(self, request: dict[str, Json]) -> None:
      """!Makes the engine's and the editor's modules importable.
      @param request  the request
      """
      ## The game's project manifest.
      self.project = Path(request["project"])
      ## Files with unsaved changes: path -> value.
      self.sources = {Path(path): value for path, value in request["sources"].items()}
      ## Whether the Python editor is there.
      self.has_editor = bool(request["editor"])
      ## The registry with the game's plugins, or None before it is needed.
      self._registry = None
      sys.path.insert(0, str(Path(request["engine"]) / "tools"))
      os.environ["CAPSULE_ENGINE"] = request["engine"]
      if request["editor"]:
         sys.path.insert(0, request["editor"])

   # -- the engine's connectors ----------------------------------------------------------------------------------------
   def connectors(self, folders: list[str]) -> list[Json]:
      """!What each plugin's connector declares.
      @param folders  the plugin folders
      @return for each {"id", "title", "points": {point: schema}}, null without a connector, or {"error"}
      """
      import connectors
      out: list[Json] = []
      for folder in folders:
         try:
            plugin = connectors.load_plugin(folder)
            out.append(None if plugin is None else {"id": plugin.plugin_id, "title": plugin.title,
                                                    "points": plugin.spec.describe()})
         except connectors.ConnectorError as e:
            out.append({"error": str(e)})
      return out

   def check(self) -> list[Json]:
      """!The checks of every connector.
      @return [severity, plugin, message, attach point, record] for each problem
      """
      import connectors
      found = connectors.run(self.project, self.sources, emit=False)
      return [[p.severity, p.plugin, p.message, *p.record] for p in found.problems]

   # -- the editor's plugins -------------------------------------------------------------------------------------------
   def registry(self) -> Any:
      """!The registry with the game's plugins.
      @return plugins.registry.Registry
      """
      if not self.has_editor:
         raise ValueError("this needs the Python editor, which was not found")
      from capsule_studio.plugins import loader
      if self._registry is None:
         self._registry = loader.builtin_registry().copy()
         self._registry.errors = []
         loader.load_game_plugins(self._registry, None, project_path=self.project)
      return self._registry

   def contributions(self) -> dict[str, Json]:
      """!What the game's own plugins add to the editor.
      @return {kind: list of what it is}
      """
      from capsule_studio.plugins import loader
      reg = self.registry()
      own = {p for p in reg.plugins if p not in loader.builtin_registry().plugins}
      return {
         "loaded": sorted(own),
         "follows_renames": bool(reg.rename_hooks()),
         "checks_worlds": any(kind == "validator" and p in own for kind, p, _ in reg._items),
         "checks_bestiaries": any(kind == "bestiary_validator" and p in own for kind, p, _ in reg._items),
         "errors": [[where, message] for where, message in reg.errors],
         "panels": [[p.plugin, p.panel_id, p.title, p.needs, list(p.suffixes), list(p.hosts)]
                    for p in reg._of("panel") if p.plugin in own],
         "commands": [[c.plugin, c.group, c.name, c.help, arguments_of(c.setup)]
                      for c in reg.commands() if c.plugin in own],
         "formats": [[f.plugin, f.id, f.title, f.suffix, f.can_export(), f.can_import()] for f in reg.formats()],
         "previews": [[p.plugin, p.id, p.title, list(p.attach_points)] for p in reg.previews()],
         "templates": [[plugin, str(path)] for plugin, path in reg.battle_templates()],
         "importers": [[plugin, i.id, i.title, i.description, i.file_filter]
                       for kind, plugin, i in reg._items if kind == "bestiary_importer"],
         "others": [[plugin, kind, str(getattr(item, "title", None) or getattr(item, "label", None) or "")]
                    for kind, plugin, item in reg._items
                    if plugin in own and kind in ("tool", "overlay", "hover", "designer", "bestiary_tab")],
      }

   def workspace(self) -> Any:
      """!The game's documents, those with unsaved changes as the editor has them.
      @return core.workspace.Workspace
      """
      from capsule_studio.core.document import Document
      from capsule_studio.core.workspace import Workspace
      made = Workspace(self.project)
      for path, value in self.sources.items():
         made.adopt(Document(value, path=path, schema=value.get("schema")), self)
      return made

   def data(self) -> Any:
      """!The plugins' data in the game.
      @return core.plugin_data.PluginData
      """
      from capsule_studio.core import plugin_data
      shared = self.workspace()
      store = plugin_data.OpenerStore(lambda path: shared.open(path, plugin_data.schema_of(path), self))
      for path in self.sources:
         store.document(path)   # so checks read it instead of the file
      return plugin_data.PluginData(self.project, store)

   def preview(self, preview: str, attach: str, name: str, block: Json) -> str:
      """!A plugin's preview of a record.
      @param preview  the preview's id
      @param attach   the attach point
      @param name     the record
      @param block    its block with the defaults filled in
      @return text
      """
      return self.registry().find("preview", preview).render(self.data(), attach, name, block)

   def export(self, format: str) -> str:
      """!A plugin's blocks in one of its file formats.
      @param format  the format's id
      @return the file's text
      """
      return self.data().export(self.registry().find("format", format))

   def read(self, format: str, text: str) -> list[Json]:
      """!The block changes a file of a plugin's format asks for.
      @param format  the format's id
      @param text    the file's text
      @return [attach point, record, block or null] for each
      """
      return [list(change) for change in self.data().import_changes(self.registry().find("format", format), text)]

   def rename(self, kind: str, old: str, new: str | None, label: str) -> dict[str, Json]:
      """!Follows a rename in the battle data into what the plugins' own hooks know.
      @param kind   the battle list
      @param old    the name
      @param new    the new name, or null to only look it up
      @param label  the undo label
      @return {"places", "changed"}
      """
      from capsule_studio.core.document import DocumentError
      from capsule_studio.plugins.registry import RenameChange
      shared = self.workspace()
      change = RenameChange(kind, old, new, label, lambda path, schema: shared.open(path, schema, self), self.project)
      places = []
      for plugin, hook in self.registry().rename_hooks():
         try:
            places += [f"{plugin}: {place}" for place in hook(change) or []]
         except DocumentError:
            raise
         except Exception as e:   # a plugin's bug refuses the rename rather than leaving half of it done
            raise DocumentError(f"plugin {plugin}: its rename hook failed: {type(e).__name__}: {e}") from e
      return {"places": places, "changed": changed(shared, self.sources)}

   def validate(self, world: str, map: str | None) -> list[Json]:
      """!What the game's plugins find wrong in the world.
      @param world  the world file
      @param map    only this map, or null
      @return [level, message, map, cell, plugin] for each
      """
      from capsule_studio.core.world import Project
      from capsule_studio.plugins import loader
      reg = self.registry()
      reg.forget(loader.builtin_registry().plugins)
      found = reg.validate(Project.open(world, self.workspace()), map)
      return [[d.level, d.message, d.map, list(d.at) if d.at else None, d.plugin] for d in found]

   def bestiary(self, world: str | None) -> tuple[Any, Any]:
      """!The game's bestiary.
      @param world  the world file, or null
      @return (core.bestiary.Bestiary, its documents' workspace)
      """
      from capsule_studio.core import project
      from capsule_studio.core.bestiary import SCHEMA, Bestiary, bestiary_path
      from capsule_studio.core.world import Project
      shared = self.workspace()
      if world is None:
         return Bestiary.open(self.project, None), shared
      opened = Project.open(world, shared)
      path = bestiary_path(opened.document(self.project, project.SCHEMA))
      if path is not None and path in self.sources:
         opened.document(path, SCHEMA)   # a new one is in no file yet
      return Bestiary.open(self.project, opened), shared

   def validate_bestiary(self, world: str | None) -> list[Json]:
      """!What the plugins find wrong in the bestiary.
      @param world  the world file, or null
      @return [level, message, map, cell, plugin] for each
      """
      found = self.registry().validate_bestiary(self.bestiary(world)[0])
      return [[d.level, d.message, d.map, None, d.plugin] for d in found]

   def import_bestiary(self, world: str | None, importer: str, file: str, options: list[str]) -> dict[str, Json]:
      """!Runs a plugin's importer on the bestiary.
      @param world     the world file, or null
      @param importer  the importer's id
      @param file      the file it reads
      @param options   its own options
      @return {"places": what it says, "changed"}
      """
      from capsule_studio.core import bestiary
      found, shared = self.bestiary(world)
      lines = bestiary.run_importer(found, self.registry(), importer, Path(file), options)
      documents = {str(d.path): d.data for d in found.documents() if d.dirty}
      return {"places": list(lines or []), "changed": {**changed(shared, self.sources), **documents}}


def changed(shared: Any, sources: dict[Path, Json]) -> dict[str, Json]:
   """!The documents a call changed.
   @param shared   the workspace
   @param sources  the documents that were sent
   @return values by path
   """
   return {str(d.path): d.data for d in shared.documents() if d.dirty and (d.path not in sources or d.undo_label())}


def arguments_of(setup: Callable[[argparse.ArgumentParser], object]) -> list[Json]:
   """!A command's arguments, for a form.
   @param setup  adds them to a parser
   @return {"name", "flag", "help", "choices", "required", "kind", "default"} for each; kind is "text", "list" (any
      number of values), "repeated" (the flag again before each value) or "switch"
   """
   parser = argparse.ArgumentParser(add_help=False)
   setup(parser)
   out: list[Json] = []
   for action in parser._actions:
      many = action.nargs in ("*", "+", argparse.REMAINDER) or isinstance(action.nargs, int) and action.nargs > 1
      kind = "switch" if action.nargs == 0 else "repeated" if isinstance(action, argparse._AppendAction) else \
         "list" if many else "text"
      default = action.default if isinstance(action.default, (str, int, float)) else None
      out.append({"name": action.metavar if isinstance(action.metavar, str) else action.dest,
                  "flag": action.option_strings[-1] if action.option_strings else None, "help": action.help or "",
                  "choices": [str(c) for c in action.choices] if action.choices else None, "kind": kind,
                  "required": action.required and action.nargs not in ("?", "*"),
                  "default": None if default is None or kind == "switch" else str(default)})
   return out


## The calls by name.
CALLS = {"connectors": Host.connectors, "check": Host.check, "contributions": Host.contributions,
         "preview": Host.preview, "export": Host.export, "read": Host.read, "rename": Host.rename,
         "validate": Host.validate, "validate_bestiary": Host.validate_bestiary,
         "import_bestiary": Host.import_bestiary}


def main() -> int:
   """!Answers a request.
   @return exit status
   """
   request = json.loads(sys.stdin.buffer.read().decode("utf-8"))
   answers: list[Json] = []
   with contextlib.redirect_stdout(sys.stderr):   # what a plugin prints must not get into the answer
      host = Host(request)
      for name, arguments in request["calls"]:
         try:
            answers.append({"result": json.loads(json.dumps(CALLS[name](host, **arguments)))})
         except Exception as e:   # a plugin may raise anything; the editor shows it
            known = type(e).__name__ in ("ConnectorError", "PluginDataError", "DocumentError", "ValueError")
            answers.append({"error": str(e) if known else f"{type(e).__name__}: {e}"})
   sys.stdout.buffer.write(json.dumps(answers).encode("utf-8"))
   return 0


if __name__ == "__main__":
   sys.exit(main())
