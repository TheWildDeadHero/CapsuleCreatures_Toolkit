"""!The sample's logic without Qt: reading a CSV of entry values, checking a bestiary and summing it up."""
from __future__ import annotations

import csv
from pathlib import Path
from typing import TYPE_CHECKING, Any

from capsule_studio.core import bestiary as bs

if TYPE_CHECKING:
   from capsule_studio.core.bestiary import Bestiary
   from capsule_studio.plugins.registry import Diagnostic

## The CSV column naming the entry (the other columns name parameters).
KEY_COLUMN = "key"
## The CSV column naming an entry's species (optional).
SPECIES_COLUMN = "species"


def import_values(b: Bestiary, data: dict[str, Any], source: Path) -> list[str]:
   """!Reads a CSV of entry values into the manifest: a "key" column, an optional "species" column and one column per
   parameter (typed as `capsule-studio bestiary PROJECT value` types them); an entry the bestiary lacks is added.
   @param b       the bestiary (its parameter declarations)
   @param data    the manifest to change
   @param source  the CSV file
   @return report lines
   """
   with open(source, newline="", encoding="utf-8") as f:
      rows = list(csv.DictReader(f))
   params = {p.get("name"): p for p in data.get("parameters", [])}
   keys = [e.get("key") for e in data.setdefault("entries", [])]
   added = values = 0
   for row in rows:
      key = (row.get(KEY_COLUMN) or "").strip()
      if not key:
         continue
      if key not in keys:
         entry = {"key": key}
         if (row.get(SPECIES_COLUMN) or "").strip():
            entry["species"] = row[SPECIES_COLUMN].strip()
         data["entries"].append(entry)
         keys.append(key)
         added += 1
      for name, text in row.items():
         if name in (KEY_COLUMN, SPECIES_COLUMN) or name not in params or text is None or not text.strip():
            continue
         data.setdefault("values", {}).setdefault(key, {})[name] = bs.parse_value(params[name], text)
         values += 1
   return [f"{source.name}: {added} entries added, {values} values set"]


def check(b: Bestiary) -> list[Diagnostic]:
   """!Findings: an entry without a species (it never appears in a habitat).
   @param b  the bestiary
   @return Diagnostics
   """
   from capsule_studio.plugins.registry import Diagnostic
   return [Diagnostic("info", f"entry {e.get('key')} has no species (it is in no habitat)")
           for e in b.entries() if not e.get("species")]


def summary(b: Bestiary) -> list[str]:
   """!How many entries each area's habitat lists.
   @param b  the bestiary
   @return lines
   """
   counts = {a: 0 for a in b.area_names()}
   hidden = 0
   for key in b.entry_keys():
      view = b.habitat(key)
      if view is None:
         continue
      hidden += view.hidden
      for r in view.records:
         counts[r.area] = counts.get(r.area, 0) + 1
   return [f"{a}: {n} entries" for a, n in counts.items()] + [f"hidden: {hidden} entries"]
