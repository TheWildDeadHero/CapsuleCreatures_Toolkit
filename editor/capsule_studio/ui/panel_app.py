"""!Starts one plugin panel on its own (the plugin-panel launcher), with only what the panel needs.

    plugin-panel --list [GAME]           the panels the studio and the game's plugins register, and what each needs
    plugin-panel --plugin FOLDER ...     also loads that plugin folder (no game needed to find it; repeatable)
    plugin-panel PANEL_ID [GAME|FILE]    opens one (a file of a suffix the panel opens: opened in it)

GAME is a game folder, its reference/project.json, or any file of the game (its world, its battle data, ...).
What opens depends on the panel's needs (plugins.registry add_panel(needs=)):

  - "world": the map editor's window with only that panel, on the game's world (or the world.json given);
  - "game": a window of its own on the game (ui/panel_window.py): the project manifest open, the game's other files
    shared through its workspace; no Studio and no world;
  - "file" or "nothing": the same window without a game (a game given still loads its plugins); a panel that
    needs "file" (only one of the studio's own extensions can) is handed a FILE of a suffix it registered
    (add_panel(suffixes=), EditorPanel.open_file()).

The Studio still shows the same panels on its pages; this only opens one without the rest of the Studio.
"""
from __future__ import annotations

import argparse
import sys
from pathlib import Path
from typing import TYPE_CHECKING

from . import profiler  # noqa: F401  first: its import time is the start time

from PySide6 import QtCore, QtWidgets

from ..core.document import DocumentError
from ..plugins import loader
from ..plugins import project as plugin_project

if TYPE_CHECKING:
   from ..plugins.registry import PanelSpec

## Exit status for a usage error (argparse's).
EXIT_USAGE = 2
## The project manifest's schema.
PROJECT_SCHEMA = "capsule.project/1"


def game_of(argument: str | None) -> Path | None:
   """!The game a path on the command line belongs to.
   @param argument  a game folder, its reference/project.json, a file of the game, or None
   @return the game's reference/project.json, or None
   """
   if not argument:
      return None
   path = Path(argument).resolve()
   if path.is_dir():
      candidate = path / "reference" / "project.json"
      return candidate if candidate.is_file() else None
   found, _game = plugin_project.find_game(path)
   if found is None:
      found, _game = plugin_project.find_project(path)   # a world.json the project names as "maps"
   return found


def world_of(project_path: Path) -> Path | None:
   """!The world a game names.
   @param project_path  reference/project.json
   @return its world.json, or None
   """
   import json
   try:
      rel = json.loads(project_path.read_text(encoding="utf-8")).get("maps")
   except (OSError, ValueError, AttributeError):
      return None
   return (plugin_project.game_of(project_path) / rel).resolve() if isinstance(rel, str) else None


def hand_file(window: QtWidgets.QWidget, spec: PanelSpec, argument: str | None) -> bool | None:
   """!Hands the panel the file given on the command line when it is of a suffix the panel opens.
   @param window    the panel's window (its panels[0] is the panel)
   @param spec      the panel's registration
   @param argument  the path given, or None
   @return the panel's open_file() answer, or None when no such file was given
   """
   path = Path(argument).resolve() if argument else None
   if path is None or not path.is_file() or path.suffix.lower() not in spec.suffixes:
      return None
   return window.panels[0].open_file(path)


def main(argv: list[str] | None = None) -> int:
   """!Runs the application.
   @param argv  arguments without the program name, or None for sys.argv
   @return exit status
   """
   p = argparse.ArgumentParser(prog="plugin-panel", description="Opens one plugin panel on its own.",
                               epilog="Qt options take the -name=value form, e.g. -style=fusion.")
   p.add_argument("panel", nargs="?", help="the panel's id (--list shows them)")
   p.add_argument("path", nargs="?", help="the game (its folder, reference/project.json or one of its files)")
   p.add_argument("--list", action="store_true", help="list the panels and what each needs")
   p.add_argument("--plugin", action="append", default=[], metavar="FOLDER",
                  help="also load this plugin folder (a panel of a plugin no game lists; repeatable)")
   args, qt_args = p.parse_known_args(sys.argv[1:] if argv is None else argv)
   game_arg = args.panel if args.list and args.path is None else args.path
   project_path = game_of(game_arg)
   reg = loader.builtin_registry().copy()
   if project_path is not None:
      loader.load_game_plugins(reg, None, project_path=project_path)
   if args.plugin:
      loader.load_folders(reg, [Path(f).resolve() for f in args.plugin])
   for where, msg in reg.errors:
      print(f"plugin-panel: warning: {where}: {msg}", file=sys.stderr)
   if args.list or not args.panel:
      for spec in reg._of("panel"):
         opens = f"; opens {', '.join(spec.suffixes)}" if spec.suffixes else ""
         print(f"{spec.panel_id}: {spec.title} ({spec.plugin}; needs {spec.needs}{opens}; "
               f"hosts {', '.join(spec.hosts)})")
      return 0 if args.list else EXIT_USAGE
   spec = reg.panel(args.panel)
   if spec is None:
      print(f"plugin-panel: error: no panel {args.panel!r} (plugin-panel --list GAME shows them)", file=sys.stderr)
      return EXIT_USAGE
   app = QtWidgets.QApplication.instance() or QtWidgets.QApplication(sys.argv[:1] + qt_args)
   app.setApplicationName(spec.title)
   try:
      if spec.needs == "world":
         from .world_shell import WorldWindow
         given = Path(args.path).resolve() if args.path and Path(args.path).suffix == ".json" else None
         world = given if given is not None and given != project_path else \
            (world_of(project_path) if project_path is not None else None)
         if world is None:
            print(f"plugin-panel: error: {spec.panel_id} needs a world: give the game or its world.json",
                  file=sys.stderr)
            return EXIT_USAGE
         window = WorldWindow([], str(world), spec.hosts, spec.title, [spec.panel_id])
      else:
         from .panel_window import PanelWindow
         window = PanelWindow(spec, reg, project_path)
   except DocumentError as e:
      print(f"plugin-panel: error: {e}", file=sys.stderr)
      return EXIT_USAGE
   if hand_file(window, spec, args.path) is False:
      print(f"plugin-panel: warning: {spec.panel_id} did not open {args.path}", file=sys.stderr)
   window.show()
   QtCore.QTimer.singleShot(0, lambda: setattr(window, "startup_ms", profiler.elapsed_ms()))   # for reports
   return app.exec()


if __name__ == "__main__":
   sys.exit(main())
