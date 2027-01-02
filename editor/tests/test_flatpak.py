"""The Flatpak manifests of the native Linux editors (packaging/flatpak) agree with the files they stand for."""
from __future__ import annotations

import configparser
import json
import unittest
import xml.etree.ElementTree as ElementTree
from pathlib import Path
from typing import Any

## The toolkit checkout.
ROOT = Path(__file__).resolve().parents[2]
## The manifests' folder.
MANIFESTS = ROOT / "packaging" / "flatpak"
## Each editor's folder with its desktop entry, by its Flatpak ID.
ENTRIES = {"org.capsulecreatures.lapis": ROOT / "lapis" / "app",
           "org.capsulecreatures.carnelian": ROOT / "carnelian"}


def manifest(app_id: str) -> dict[str, Any]:
   """Reads a manifest.
   @param app_id  the editor's Flatpak ID
   @return it
   """
   return json.loads((MANIFESTS / f"{app_id}.json").read_text(encoding="utf-8"))


class Flatpak(unittest.TestCase):
   """The manifests, the desktop entries and the store descriptions."""

   def test_names_agree(self) -> None:
      """The ID is the same everywhere, and the command is what the desktop entry starts."""
      for app_id, folder in ENTRIES.items():
         data = manifest(app_id)
         entry = configparser.ConfigParser(interpolation=None)
         entry.read(folder / f"{app_id}.desktop", encoding="utf-8")
         info = ElementTree.parse(MANIFESTS / f"{app_id}.metainfo.xml").getroot()
         self.assertEqual(data["id"], app_id)
         self.assertEqual(data["command"], entry["Desktop Entry"]["Exec"].split()[0])
         self.assertEqual(info.findtext("id"), app_id)
         self.assertEqual(info.findtext("launchable"), f"{app_id}.desktop")

   def test_python_brings_no_packages(self) -> None:
      """Plugins run with Python's own library alone, so no package comes with Python packages."""
      for app_id in ENTRIES:
         sources = [source for module in manifest(app_id)["modules"] for source in module.get("sources", [])
                    if isinstance(source, dict)]
         self.assertEqual([source for source in sources if source.get("url", "").endswith(".whl")], [])


if __name__ == "__main__":
   unittest.main()
