#!/usr/bin/env python3
"""!Runs a game's plugins for ProjectTurquoise, whose own code is not Python.

The application starts it once for the open game (python3 plugin_host.py PROJECT_JSON PLUGIN_FOLDER..., with the
toolkit's editor/ in PYTHONPATH and the engine in CAPSULE_ENGINE) and asks it one question at a time: a JSON object on
a line of the standard input, {"do": name, ...}, answered by {"ok": value} or {"error": words} on a line of the
standard output. It ends with its input. What plugins print goes to the standard error.

Questions about the game's data carry "sources", the files with unsaved changes: they stand in for the files.
Nothing here writes a file.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from collections.abc import Callable
from pathlib import Path
from types import SimpleNamespace
from typing import Any, TextIO

from capsule_studio.core import battle, plugin_data
from capsule_studio.core import project as project_core
from capsule_studio.core.bestiary import Bestiary, bestiary_path
from capsule_studio.core.document import Document
from capsule_studio.core.world import Project
from capsule_studio.plugins import loader, registry

## A parsed JSON object.
JsonDict = dict[str, Any]
## What plugins can add to the editor besides panels, commands, file formats and previews: the registry's kind and the
## words for one and for several.
POINTS = (("tool", "map tool", "map tools"), ("overlay", "map overlay", "map overlays"),
          ("hover", "text for map cells", "texts for map cells"), ("validator", "check", "checks"),
          ("template", "battle template", "battle templates"), ("designer", "designer system", "designer systems"),
          ("bestiary_tab", "tab of the bestiary", "tabs of the bestiary"),
          ("bestiary_importer", "bestiary importer", "bestiary importers"),
          ("bestiary_validator", "bestiary check", "bestiary checks"),
          ("rename_hook", "step after a rename", "steps after a rename"))


class Host:
   """!The plugins of one game."""

   def __init__(self, project: Path, folders: list[str]) -> None:
      """!Loads them.
      @param project  the game's reference/project.json
      @param folders  the plugins' folders, in the order they load in
      """
      ## The game's manifest.
      self.project = project.resolve()
      own = loader.builtin_registry()
      ## Everything loaded: the studio's own parts, then the game's plugins.
      self.registry = own.copy()
      loader.load_folders(self.registry, folders)
      ## The same without the studio's own parts.
      self.added = self.registry.copy()
      self.added.forget(own.plugins)
      ## The connectors, loaded once.
      self.connectors: list[Any] | None = None

   # -- what there is ------------------------------------------------------------------------------------------------

   def describe(self, request: JsonDict) -> JsonDict:
      """!Everything the game's plugins add.
      @param request  the question
      @return the description
      """
      added = self.added
      return {
         "plugins": [{"id": p.id, "title": p.title, "version": p.version, "folder": str(p.folder),
                      "adds": self._adds(p.id)} for p in added.plugins.values()],
         "errors": [[where, words] for where, words in self.registry.errors],
         "panels": [{"id": p.panel_id, "title": p.title, "plugin": p.plugin, "needs": p.needs,
                     "suffixes": list(p.suffixes)} for p in added._of("panel")],
         "commands": [{"plugin": c.plugin, "group": c.group, "name": c.name, "help": c.help,
                       "arguments": arguments(c)} for c in added.commands()],
         "formats": [{"id": f.id, "title": f.title, "suffix": f.suffix, "plugin": f.plugin, "exports": f.can_export(),
                      "imports": f.can_import()} for f in added.formats()],
         "previews": [{"id": p.id, "title": p.title, "plugin": p.plugin, "points": list(p.attach_points)}
                      for p in added.previews()],
         "templates": [[plugin, str(path)] for plugin, path in added.battle_templates()],
         "has_map_parts": bool(added.map_tools() or added.map_overlays() or added.hover_texts()),
         "bestiary_importers": [{"id": i.id, "title": i.title, "description": i.description,
                                 "extensions": re.findall(r"\*\.(\w+)", i.file_filter)}
                                for i in added.bestiary_importers()],
         "has_bestiary_checks": any(kind == "bestiary_validator" for kind, _plugin, _item in added._items),
         "has_checks": any(kind == "validator" for kind, _plugin, _item in added._items),
         "has_rename_hooks": bool(added.rename_hooks()),
         "connectors": self._connectors(request)}

   def _adds(self, plugin: str) -> list[str]:
      """!What a plugin adds that has no list of its own in the description.
      @param plugin  its id
      @return words such as "2 map tools"
      """
      kinds = [kind for kind, owner, _item in self.added._items if owner == plugin]
      return [f"{kinds.count(kind)} {one if kinds.count(kind) == 1 else several}" for kind, one, several in POINTS
              if kind in kinds]

   def _connectors(self, request: JsonDict) -> JsonDict:
      """!The connectors with the forms of their data.
      @param request  the question
      @return {"plugins": [...]} or {"error": words}
      """
      if not self.added.connectors():
         return {"plugins": []}
      try:
         plugins = self._data(request).plugins()
      except (plugin_data.PluginDataError, ImportError) as e:
         return {"error": str(e)}
      self.connectors = plugins
      return {"plugins": [{"id": p.plugin_id, "title": p.title or p.plugin_id, "points": p.spec.describe()}
                          for p in plugins]}

   # -- the game's data ----------------------------------------------------------------------------------------------

   def _data(self, request: JsonDict) -> plugin_data.PluginData:
      """!The game's plugin data as it is edited now.
      @param request  the question, with "sources"
      @return the data
      """
      store = plugin_data.FileStore()
      for path, source in (request.get("sources") or {}).items():
         store._docs[Path(path).resolve()] = Document(source, path, source.get("schema"))
      data = plugin_data.PluginData(self.project, store)
      data._plugins = self.connectors
      return data

   def names(self, request: JsonDict) -> list[str]:
      """!What a reference may name.
      @param request  "kind": such as "species"
      @return the names
      """
      return self._data(request).names(request["kind"])

   def check(self, request: JsonDict) -> list[JsonDict]:
      """!The build's checks of the plugins' data.
      @param request  the question
      @return what is wrong
      """
      return [{"severity": p.severity, "plugin": p.plugin, "message": p.message, "point": p.record[0],
               "name": p.record[1]} for p in self._data(request).check().problems]

   def validate(self, request: JsonDict) -> list[JsonDict]:
      """!The checks plugins add to the world's.
      @param request  "world": world.json
      @return what they found
      """
      project = Project.open(request["world"])
      for path, source in (request.get("sources") or {}).items():
         project.document(path, source["schema"]).data = source
      return [{"severity": d.level, "plugin": d.plugin, "message": d.message, "map": d.map,
               "at": list(d.at) if d.at is not None else None} for d in self.added.validate(project)]

   # -- the bestiary -------------------------------------------------------------------------------------------------

   def _bestiary(self, request: JsonDict) -> Bestiary:
      """!The game's bestiary as it is edited now.
      @param request  the question, with "sources"
      @return the bestiary
      """
      opened = {Path(path).resolve(): Document(source, path, source.get("schema"))
                for path, source in (request.get("sources") or {}).items()}
      project = opened.get(self.project) or Document.open(self.project, "capsule.project/1")
      files = project_core.game_files(project)
      world = Project.open(files["maps"]) if "maps" in files else None
      path = bestiary_path(project)
      if path is None:
         raise plugin_data.PluginDataError("the game names no bestiary")
      if world is None:
         return Bestiary(project, opened.get(path) or Document.open(path, "capsule.bestiary/1"), None)
      if world.world.path in opened:
         world.world.data = opened.pop(world.world.path).data
      world._docs.update(opened)
      return Bestiary.open(self.project, world)

   def check_bestiary(self, request: JsonDict) -> list[JsonDict]:
      """!The checks plugins add to the bestiary's.
      @param request  the question
      @return what they found
      """
      return [{"severity": d.level, "plugin": d.plugin, "message": d.message}
              for d in self.added.validate_bestiary(self._bestiary(request))]

   def import_bestiary(self, request: JsonDict) -> JsonDict:
      """!Runs a plugin's importer on the bestiary.
      @param request  "id" of the importer, "file": what it reads
      @return the manifest after it, and its report
      """
      bestiary = self._bestiary(request)
      importer = self.registry.bestiary_importer(request["id"])
      if importer is None:
         raise plugin_data.PluginDataError(f"no bestiary importer {request['id']!r}")
      report = importer.run(bestiary, bestiary.data, Path(request["file"]), [])
      return {"data": bestiary.data, "report": [str(line) for line in report or []]}

   def preview(self, request: JsonDict) -> str:
      """!A plugin's own text about a record.
      @param request  "id" of the preview, "point", "name", "block"
      @return the text
      """
      preview = self.registry.find("preview", request["id"])
      data = self._data(request)
      block = data.complete(preview.plugin, request["point"], request["block"])
      try:
         return str(preview.render(data, request["point"], request["name"], block))
      except Exception as e:   # a plugin's preview must not stop the others
         return f"the preview failed: {type(e).__name__}: {e}"

   def export(self, request: JsonDict) -> str:
      """!A plugin's data as a file of one of its formats.
      @param request  "id" of the format
      @return the file's text
      """
      return self._data(request).export(self.registry.find("format", request["id"]))

   def read_import(self, request: JsonDict) -> list[Any]:
      """!The changes a file of one of a plugin's formats makes.
      @param request  "id" of the format, "text"
      @return each change as [attach point, name, data or None]
      """
      changes = self._data(request).import_changes(self.registry.find("format", request["id"]), request["text"])
      return [[point, name, block] for point, name, block in changes]

   def rename(self, request: JsonDict) -> JsonDict:
      """!Runs the plugins' own steps after a rename or removal in the battle data. The files they change are answered,
      not written.
      @param request  "kind": the battle data's list, "old", "new" (None: only look), "label", "sources"
      @return "places": where the entry is named, "changed": each changed file as [path, schema, data]
      """
      opened: dict[Path, Document] = {
         Path(path).resolve(): Document(source, path, source.get("schema"))
         for path, source in (request.get("sources") or {}).items()}

      def find(path: str | Path, schema: str) -> Document:
         """!A file of the game as it is edited now."""
         place = Path(path).resolve()
         if place not in opened:
            opened[place] = Document.open(place, schema)
         return opened[place]

      project = SimpleNamespace(rename_hooks=self.added.rename_hooks(), workspace=None, project_path=self.project,
                                game_document=find)
      places = battle.run_rename_hooks(project, request["kind"], request["old"], request.get("new"), request["label"])
      return {"places": places,
              "changed": [[str(d.path), d.data.get("schema"), d.data] for d in opened.values() if d.dirty]}

   def answer(self, request: JsonDict) -> Any:
      """!Answers one question.
      @param request  the question
      @return the answer
      """
      questions: dict[str, Callable[[JsonDict], Any]] = {
         "describe": self.describe, "names": self.names, "check": self.check, "validate": self.validate,
         "bestiary check": self.check_bestiary, "bestiary import": self.import_bestiary,
         "preview": self.preview, "export": self.export, "import": self.read_import, "rename": self.rename}
      return questions[request["do"]](request)


def arguments(command: registry.Command) -> list[JsonDict]:
   """!The arguments of a command, for a form.
   @param command  the command
   @return each argument: its name, its flags (none: it goes by its place), its help, and what it takes
   """
   parser = argparse.ArgumentParser(add_help=False)
   try:
      command.setup(parser)
   except Exception as e:   # a plugin's bug: the command is shown without its arguments
      print(f"{command.group} {command.name}: {type(e).__name__}: {e}", file=sys.stderr)
      return []
   out = []
   for action in parser._actions:
      metavar = action.metavar if isinstance(action.metavar, str) else None
      default = action.default if isinstance(action.default, (str, int, float)) else None
      out.append({"name": metavar or action.dest, "flags": list(action.option_strings), "help": action.help or "",
                  "takes_value": action.nargs != 0,
                  "takes_several": action.nargs in ("*", "+") or isinstance(action.nargs, int) and action.nargs > 1,
                  "repeats": isinstance(action, argparse._AppendAction),
                  "is_required": action.required and action.nargs not in ("*", "?"),
                  "choices": [str(c) for c in action.choices or []],
                  "default": None if default is None or isinstance(default, bool) else str(default)})
   return out


def serve(host: Host, questions: TextIO, answers: TextIO) -> None:
   """!Answers questions until there are no more.
   @param host       the plugins
   @param questions  where they come from
   @param answers    where the answers go
   @return None
   """
   for line in questions:
      try:
         answer = {"ok": host.answer(json.loads(line))}
      except Exception as e:   # everything a plugin raises is an answer, not the end
         plain = isinstance(e, (ValueError, OSError)) or type(e).__module__.startswith("capsule_studio")
         answer = {"error": str(e) if plain else f"{type(e).__name__}: {e}"}
      answers.write(json.dumps(answer) + "\n")
      answers.flush()


def main() -> int:
   """!Runs the program.
   @return exit status
   """
   answers, sys.stdout = sys.stdout, sys.stderr
   sys.stdin.reconfigure(encoding="utf-8")
   serve(Host(Path(sys.argv[1]), sys.argv[2:]), sys.stdin, answers)
   return 0


if __name__ == "__main__":
   sys.exit(main())
