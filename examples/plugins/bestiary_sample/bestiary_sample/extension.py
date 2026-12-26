"""!Registers the sample's importer, validator, tab and command (plugin API 3)."""
from __future__ import annotations

import argparse
from pathlib import Path
from typing import TYPE_CHECKING, Any

from capsule_studio.core import bestiary as bs
from capsule_studio.plugins.registry import BestiaryImporter

from . import summary

if TYPE_CHECKING:
   from capsule_studio.core.bestiary import Bestiary
   from capsule_studio.plugins.registry import ExtensionContext


class CsvValues(BestiaryImporter):
   """!Entry values from a CSV file (summary.import_values())."""

   ## See BestiaryImporter.id.
   id = "csv_values"
   ## See BestiaryImporter.title.
   title = "Entry values from CSV..."
   ## See BestiaryImporter.description.
   description = "a key column, an optional species column and one column per parameter"
   ## See BestiaryImporter.file_filter.
   file_filter = "CSV files (*.csv);;All files (*)"

   def run(self, bestiary: Bestiary, data: dict[str, Any], source: Path, options: list[str]) -> list[str]:
      """!Imports.
      @param bestiary  the bestiary
      @param data      its manifest
      @param source    the CSV file
      @param options   unused
      @return report lines
      """
      return summary.import_values(bestiary, data, source)


def _tab(page: Any) -> Any:
   """!Builds the Summary tab (Qt is imported here, by the page only).
   @param page  the Bestiary page
   @return SummaryTab
   """
   from .tab import SummaryTab
   return SummaryTab(page)


def _summary(args: argparse.Namespace) -> int:
   """!`capsule-studio example.bestiary_sample summary PROJECT`: what the Summary tab shows.
   @param args  parsed arguments
   @return exit status
   """
   for line in summary.summary(bs.Bestiary.open(args.project)):
      print(line)
   return 0


def register(ctx: ExtensionContext) -> None:
   """!Adds the importer, the validator, the tab and its command.
   @param ctx  ExtensionContext
   @return None
   """
   ctx.add_bestiary_importer(CsvValues())
   ctx.add_bestiary_validator(summary.check)
   ctx.add_bestiary_tab("summary", "Summary", _tab)
   ctx.add_command("summary", "entries per habitat area (the Summary tab)",
                   lambda q: q.add_argument("project", help="the game's reference/project.json"), _summary)
