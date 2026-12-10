#!/usr/bin/env python3
"""!D-36 §3.2 F1: the project settings window's Field frame panel (ui/editors/field_frame.py), offscreen, on
test_field_profile's sample project: the engine's default shown read only, "Give the game its own profile", adding a
hook and a stage, a refused profile's check, undo, and saving with the window. A shot of the window goes to
$CAPSULE_SHOTS when it is set. Skipped when PySide6 is missing or the engine has no field profile."""
from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))   # test_field_profile, a sibling
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import field_profile as fp  # noqa: E402
import test_field_profile as sample  # noqa: E402   (a module, so its tests are not collected here again)

## Where the screenshots go when CAPSULE_SHOTS names a folder.
SHOTS_ENV = "CAPSULE_SHOTS"
## Times the event loop runs to settle.
SETTLE_ROUNDS = 3
## The window's size.
WINDOW_SIZE = (1000, 720)


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
@unittest.skipIf(sample.have_compiler() is not None, f"{sample.have_compiler()}")
class FieldFramePanelTests(unittest.TestCase):
   """!The panel in one project settings window."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!test_field_profile's project; settings in a folder of their own.
      @return None
      """
      ## The sample (its setUp makes the project).
      self.sample = sample.FieldProfileTests()
      self.sample.setUp()
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(Path(tempfile.mkdtemp(prefix="capsule_qt_field_settings_"))))

   def tearDown(self) -> None:
      """!Removes the sample.
      @return None
      """
      self.sample.tearDown()

   def settle(self) -> None:
      """!Runs pending events.
      @return None
      """
      for _ in range(SETTLE_ROUNDS):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def select(self, panel: object, path: tuple[int, ...]) -> None:
      """!Selects a node of the tree by its path.
      @param panel  the panel
      @param path   the node's path
      @return None
      """
      it = QtWidgets.QTreeWidgetItemIterator(panel.tree)
      while it.value() is not None:
         if tuple(it.value().data(0, QtCore.Qt.ItemDataRole.UserRole)) == path:
            panel.tree.setCurrentItem(it.value())
            return
         it += 1
      self.fail(f"no node at {path}")

   def test_panel(self) -> None:
      """!The default, the game's own profile, edits, a refusal, undo and save.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.sample.project_file))
      w.resize(*WINDOW_SIZE)
      w.show()
      self.settle()
      panel = {p.panel_id: p for p in w.panels}["field_frame"]
      w.tabs.setCurrentWidget(panel)
      self.assertIsNone(panel.profile_doc)
      self.assertIn("engine's default", panel.header.text())
      self.assertFalse(panel.stage_choice.isEnabled())   # the default is read only (its tree still scrolls)
      self.assertEqual(panel.tree.topLevelItem(0).text(0), "script_frame")
      self.assertIn("accepts", panel.check_label.text())
      self.assertTrue(panel.add_hook() is False)   # nothing to edit yet

      self.assertTrue(panel.create())
      self.assertIsNotNone(panel.profile_doc)
      self.assertEqual(w.document.data[fp.PROJECT_KEY], fp.DEFAULT_FILE)
      self.assertTrue(panel.stage_choice.isEnabled())
      self.select(panel, (1,))   # timer
      panel.hook_name.setText("music")
      self.assertTrue(panel.add_hook())
      self.assertEqual(panel.profile_doc.data["frame"][2], "hook:music")
      self.assertEqual(panel.selected_path(), (2,))
      panel.stage_choice.setCurrentText("banner")
      self.assertTrue(panel.add_item("end"))   # an end in the middle: the build refuses it
      self.assertIn("refuses", panel.check_label.text())
      w.undo_action.trigger()   # Undo acts on the tab in front's document: the profile
      self.settle()
      self.assertNotIn("end", panel.profile_doc.data["frame"][:4])
      self.assertIn("accepts", panel.check_label.text())

      folder = os.environ.get(SHOTS_ENV)
      if folder:
         w.grab().save(str(Path(folder) / "field_frame.png"))
      w.save()
      saved = json.loads((self.sample.project_file.parent / "field.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["frame"][2], "hook:music")
      self.assertIsNone(fp.check(saved))
      w.close()


if __name__ == "__main__":
   unittest.main()
