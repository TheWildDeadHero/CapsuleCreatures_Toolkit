#!/usr/bin/env python3
"""!Smoke tests of the unowned held items' pages: Battle > Species' Held items (unowned) row (set, move, remove,
a refusal) on a copy of the Starter sample laid out as a game, and the Bestiary page's Held items tab (read only;
Add held items function) on a copy of the engine's bestiary sandbox. Skipped when PySide6 is missing; uses Qt's
offscreen platform.
"""
from __future__ import annotations

import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import unowned_items  # noqa: E402
from capsule_studio.core import bestiary as bs  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps, make_game  # noqa: E402

## The Starter's species without unowned held items.
NO_ITEMS = "Emberkit"


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class QtUnownedItemTests(QtTestCase):
   """!The Species row and the Bestiary tab."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!A temporary folder and isolated settings.
      @return None
      """
      ## The temporary folder.
      self.root = Path(tempfile.mkdtemp(prefix="capsule_qt_unowned_"))
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))
      ## The windows to close.
      self.windows = []

   def tearDown(self) -> None:
      """!Closes the windows, removes the copies.
      @return None
      """
      for w in self.windows:
         w._confirm_discard = lambda: True   # unsaved test edits: no question on close
         w.close()
         w.deleteLater()
      self.settle()
      shutil.rmtree(self.root, ignore_errors=True)

   def settle(self) -> None:
      """!Runs pending events (scheduled refreshes).
      @return None
      """
      for _ in range(3):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def test_species_row(self) -> None:
      """!Set two items, move one up, change a chance, remove one; a non-holdable item is refused."""
      from capsule_studio.ui.battle_shell import BattleWindow
      from capsule_studio.ui.editors.content.species import SpeciesPanel
      w = BattleWindow([SpeciesPanel], make_game(self.root))
      self.windows.append(w)
      panel = w.show_panel("species")
      self.settle()
      names = [panel.entry_list.item(i).text() for i in range(panel.entry_list.count())]
      panel.entry_list.setCurrentRow(names.index(NO_ITEMS))
      self.settle()
      self.assertEqual(panel.selected, NO_ITEMS)
      self.assertIn("none", panel.unowned.text())
      self.assertIn("draw of 100", panel.unowned.toolTip())
      doc = w.project.battle
      for item, chance in (("Tonic", "25%"), ("Remedy", "5%")):
         panel.unowned_item.setCurrentText(item)
         panel.unowned_chance.setText(chance)
         self.assertTrue(panel.set_unowned_item())
         self.settle()
      self.assertEqual(panel.unowned.text(), "Tonic 25%, Remedy 5%")
      panel.unowned_item.setCurrentText("Remedy")
      self.assertTrue(panel.move_unowned_item(-1))
      self.settle()
      self.assertEqual(unowned_items.describe(doc, NO_ITEMS), "Remedy 5%, Tonic 25%")
      panel.unowned_item.setCurrentText("Tonic")
      panel.unowned_chance.setText("1/2")
      self.assertTrue(panel.set_unowned_item())
      self.settle()
      self.assertEqual(panel.unowned.text(), "Remedy 5%, Tonic 50%")
      panel.unowned_item.setCurrentText("Remedy")
      self.assertTrue(panel.remove_unowned_item())
      self.settle()
      self.assertEqual(unowned_items.describe(doc, NO_ITEMS), "Tonic 50%")
      panel.unowned_item.setCurrentText("Gate Pass")
      panel.unowned_chance.setText("5%")
      self.assertFalse(panel.set_unowned_item())   # a key item is not holdable: refused, said why
      self.settle()
      self.assertEqual(unowned_items.describe(doc, NO_ITEMS), "Tonic 50%")

   def test_bestiary_tab(self) -> None:
      """!The Held items tab shows an entry's items; without the function it says how to add one, and the button
      adds it."""
      from capsule_studio.ui.world_shell import WorldWindow
      apps = copy_engine_apps(self.root / "apps", ["sandbox_bestiary"], ("data", "reference"))
      world = apps / "sandbox_bestiary" / "data" / "world.json"
      w = WorldWindow([], str(world), "bestiary-editor", "CapsuleCreatures Bestiary Editor")
      self.windows.append(w)
      w.show()
      self.settle()
      p = next(x for x in w.panels if x.panel_id == "bestiary")
      w.tabs.setCurrentWidget(p)
      self.settle()
      self.assertEqual(p.tabs.tabText(p.tabs.indexOf(p.held_tab)), "Held items")
      self.assertFalse(p.held_button.isVisible())
      tab = p.held_tab
      tab.choose("tidepup")
      self.settle()
      self.assertEqual(tab.table.rowCount(), 2)
      self.assertEqual([tab.table.item(0, c).text() for c in range(tab.table.columnCount())],
                       ["Mana Drop", "50%", "50 of 100"])
      tab.choose("duskowl")
      self.settle()
      self.assertEqual(tab.table.rowCount(), 0)
      self.assertIn("lists no unowned held items", tab.note.text())
      self.assertTrue(p.run_change("Remove", lambda b: bs.remove_function(b, "held")))
      self.settle()
      self.assertIn("declares no held items function", tab.note.text())
      self.assertTrue(p.held_button.isVisible())
      self.assertTrue(p.add_held_items())
      self.settle()
      tab.choose("glimmet")
      self.settle()
      self.assertEqual(tab.table.item(0, 0).text(), "Remedy")


if __name__ == "__main__":
   unittest.main()
