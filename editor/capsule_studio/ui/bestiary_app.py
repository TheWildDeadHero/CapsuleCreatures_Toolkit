"""!Starts the bestiary editor: the Bestiary panel of the bestiary extension
(capsule_studio/extensions/bestiary) on its own, in the window the map editor
uses. It opens a world (the bestiary belongs to the game the world is in) or
a game's reference/project.json (its world opens). The Studio shows the panel
as a tab of its World page."""
from __future__ import annotations

import sys
from pathlib import Path

from . import profiler  # noqa: F401  first: its import time is the start time

from . import world_app

## The project manifest's schema (core.project.SCHEMA).
PROJECT_SCHEMA = "capsule.project/1"
## The window's one option with a separate value (world_app's --panel).
OPTION_WITH_VALUE = "--panel"
## Exit status when the project names no world (argparse's usage status).
EXIT_USAGE = 2


def world_of(argument: str) -> str | None:
   """!The world to open for a path given on the command line: a project manifest opens its world.
   @param argument  world.json, a project.json or a game folder
   @return the world's path, or the argument as it is (None: a project without a world)
   """
   import json
   path = Path(argument)
   manifest = path / "reference" / "project.json" if path.is_dir() else path
   try:
      data = json.loads(manifest.read_text(encoding="utf-8"))
   except (OSError, ValueError):
      return argument
   if not isinstance(data, dict) or data.get("schema") != PROJECT_SCHEMA:
      return argument
   rel = data.get("maps")
   return str((manifest.parent.parent / rel).resolve()) if isinstance(rel, str) else None


def main(argv: list[str] | None = None) -> int:
   """!Runs the application.
   @param argv  arguments without the program name, or None for sys.argv
   @return exit status
   """
   args = list(sys.argv[1:] if argv is None else argv)
   for i, a in enumerate(args):
      if not a.startswith("-") and (i == 0 or args[i - 1] != OPTION_WITH_VALUE):
         world = world_of(a)
         if world is None:
            print(f"bestiary-editor: error: {a} names no world (\"maps\"); the bestiary reads its maps and "
                  "encounter tables", file=sys.stderr)
            return EXIT_USAGE
         args[i] = world
         break
   return world_app.main(args, host_id="bestiary-editor", title="CapsuleCreatures Bestiary Editor",
                         builtin_panels=[])


if __name__ == "__main__":
   sys.exit(main())
