"""!Upgrading a game made with an older release (D-41), for the Studio's prompt.

The upgrade itself is the engine's (tools/migrate_project.py over tools/migrations): the Studio, `./migrate` and
the build share one set of steps, so they agree on what is outdated. This module only runs it and words it for a
dialog; the Qt prompt is in ui/studio_shell.py (StudioWindow._offer_upgrade()).
"""
from __future__ import annotations

from pathlib import Path
from types import ModuleType
from typing import Any

from . import engine

## Lines of the upgrade a dialog lists before "... and N more".
MAX_SHOWN_LINES = 12


def tool() -> ModuleType:
   """!The engine's migrate_project module.
   @return the module
   @throws engine.EngineNotFound when no engine checkout is found
   """
   return engine.tool("migrate_project")


def plan(path: str | Path) -> Any:
   """!What upgrading a game would change; nothing is written.
   @param path  the game's reference/project.json (or its folder)
   @return migrate_project.Plan (plan.pending, plan.refused, plan.lines(), plan.notes())
   """
   return tool().plan_project(Path(path))


def apply(found: Any, backup: bool = True) -> Path | None:
   """!Writes an upgrade from plan(): the originals copied to the game's upgrade-backups/ first.
   @param found   the Plan
   @param backup  false: no copies
   @return the backup folder, or None
   @throws migrations.MigrationError (a ValueError) when a file cannot be written
   """
   return tool().apply_plan(found, backup)


def shown(lines: list[str]) -> str:
   """!Lines for a dialog, cut after MAX_SHOWN_LINES.
   @param lines  the lines
   @return the text
   """
   out = lines[:MAX_SHOWN_LINES]
   if len(lines) > MAX_SHOWN_LINES:
      out.append(f"... and {len(lines) - MAX_SHOWN_LINES} more")
   return "\n".join(out)


def describe(found: Any) -> str:
   """!The prompt's text for a pending upgrade.
   @param found  the Plan (pending)
   @return the text
   """
   count = len(found.files)
   head = (f"This game was made with an older release: {count} of its files "
           f"{'is' if count == 1 else 'are'} in an older format.\n\nUpgrade "
           f"{'it' if count == 1 else 'them'} now? The originals are copied to {tool().BACKUP_DIR}/ "
           f"in the game folder first.")
   notes = found.notes()
   return head + "\n\n" + shown(found.lines() + [f"note: {n}" for n in notes])
