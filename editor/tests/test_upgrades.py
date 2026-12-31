#!/usr/bin/env python3
"""!Tests for upgrading a game made with an older release (D-41): core/upgrades.py over the engine's
tools/migrate_project.py, and the Studio's prompt when it opens such a game (the Qt part is skipped when PySide6
is missing). A step of an invented kind (capsule.widget) is registered with the engine's registry by the tests.
"""
from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import engine, upgrades  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## The invented kind the tests register a step for.
KIND = "capsule.widget"
## The release the test step claims.
RELEASE = "2026.12.01.0600"
## The outdated file the tests add to the game.
WIDGET = "data/widget.json"


def widget_1_to_2(data: dict[str, Any], context: Any) -> dict[str, Any]:
   """!Test step: renames "size" to "width"."""
   data["width"] = data.pop("size")
   data["schema"] = KIND + "/2"
   return data


class UpgradeCase(QtTestCase):
   """!A copy of the map sandbox game with one outdated file, and the test step registered."""

   def setUp(self) -> None:
      self.migrations = engine.tool("migrations")
      self.migrations.load_steps()
      self.saved = dict(self.migrations._steps)
      self.migrations.step(KIND, 1, RELEASE, "size is now width")(widget_1_to_2)
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_upgrades_")), ["sandbox_map"],
                                   ("data", "reference"))
      self.game = self.root / "sandbox_map"
      self.manifest = self.game / "reference" / "project.json"
      (self.game / WIDGET).write_text(json.dumps({"schema": KIND + "/1", "size": 3}), encoding="utf-8")

   def tearDown(self) -> None:
      self.migrations._steps.clear()
      self.migrations._steps.update(self.saved)
      shutil.rmtree(self.root.parent, ignore_errors=True)

   def widget(self) -> dict[str, Any]:
      return json.loads((self.game / WIDGET).read_text(encoding="utf-8"))


class CoreTests(UpgradeCase):

   def test_plan_and_apply(self) -> None:
      found = upgrades.plan(self.manifest)
      self.assertTrue(found.pending)
      self.assertEqual([str(f.path) for f in found.files], [WIDGET])
      self.assertIn("size is now width", upgrades.describe(found))
      folder = upgrades.apply(found)
      self.assertEqual(self.widget(), {"schema": KIND + "/2", "width": 3})
      self.assertTrue((folder / WIDGET).is_file())
      self.assertFalse(upgrades.plan(self.manifest).pending)

   def test_shown_cuts_long_lists(self) -> None:
      lines = [str(i) for i in range(upgrades.MAX_SHOWN_LINES + 2)]
      text = upgrades.shown(lines).splitlines()
      self.assertEqual(len(text), upgrades.MAX_SHOWN_LINES + 1)
      self.assertEqual(text[-1], "... and 2 more")


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class StudioPromptTests(UpgradeCase):

   @classmethod
   def setUpClass(cls) -> None:
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      super().setUp()
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))

   def open_with(self, answer: QtWidgets.QMessageBox.StandardButton) -> tuple[bool, list[str]]:
      from capsule_studio.ui.studio_shell import StudioWindow
      asked: list[str] = []
      original = QtWidgets.QMessageBox.question

      def reply(_parent: object, title: str, *_rest: object, **_k: object) -> QtWidgets.QMessageBox.StandardButton:
         asked.append(title)
         return answer
      QtWidgets.QMessageBox.question = staticmethod(reply)
      try:
         w = StudioWindow(None, "project")
         opened = w.open_game(str(self.manifest))
      finally:
         QtWidgets.QMessageBox.question = original
      w.close()
      return opened, asked

   def test_cancel_leaves_the_game(self) -> None:
      opened, asked = self.open_with(QtWidgets.QMessageBox.StandardButton.Cancel)
      self.assertFalse(opened)
      self.assertEqual(asked, ["Upgrade game"])
      self.assertEqual(self.widget()["schema"], KIND + "/1")

   def test_yes_upgrades_then_opens(self) -> None:
      opened, asked = self.open_with(QtWidgets.QMessageBox.StandardButton.Yes)
      self.assertTrue(opened)
      self.assertEqual(asked, ["Upgrade game"])
      self.assertEqual(self.widget()["schema"], KIND + "/2")


if __name__ == "__main__":
   unittest.main()
