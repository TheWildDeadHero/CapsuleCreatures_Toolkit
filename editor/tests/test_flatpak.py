"""The Flatpak manifests of the native Linux editors (packaging/flatpak) agree with the files they stand for."""
from __future__ import annotations

import configparser
import json
import re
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
## A Python package's file name: its name and version.
WHEEL = re.compile(r".*/([A-Za-z0-9_]+)-([0-9.]+)-[^/]*\.whl")
## The processor types built.
ARCHES = {"x86_64", "aarch64"}


def manifest(app_id: str) -> dict[str, Any]:
   """Reads a manifest.
   @param app_id  the editor's Flatpak ID
   @return it
   """
   return json.loads((MANIFESTS / f"{app_id}.json").read_text(encoding="utf-8"))


class Flatpak(unittest.TestCase):
   """The manifests, the desktop entries, the store descriptions and the pinned packages."""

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

   def test_python_packages_are_the_pinned_ones(self) -> None:
      """Every processor type gets the versions of toolkit/requirements/ui.txt."""
      text = (ROOT / "toolkit" / "requirements" / "ui.txt").read_text(encoding="utf-8")
      pins = {name.lower().replace("-", "_"): version
              for name, version in re.findall(r"^([\w-]+)==([\d.]+)$", text, re.M)}
      modules = {module["name"]: module for module in manifest("org.capsulecreatures.carnelian")["modules"]}
      found: dict[str, dict[str, str]] = {arch: {} for arch in ARCHES}
      for source in modules["python-packages"]["sources"]:
         name, version = WHEEL.fullmatch(source["url"]).groups()
         found[source["only-arches"][0]][name] = version
      self.assertEqual(found, {arch: pins for arch in ARCHES})


if __name__ == "__main__":
   unittest.main()
