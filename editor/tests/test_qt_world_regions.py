#!/usr/bin/env python3
"""!Smoke tests of the World page's Regions panel (ui/editors/world_regions.py) and the map list by the worlds tree
(ui/editors/maptree.py) on a copy of the map sandbox (one world of two regions): the tree shown, a level's rules
with their sources, a map's resolved values, a rule set and cleared, a level added and renamed, a map moved, the
refusals, Undo, the panel's split, and the Bestiary page's By level tab on the bestiary sandbox. Edits go through the
widgets, one undo step each. Skipped when PySide6 is missing; uses Qt's offscreen platform.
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

from capsule_studio.core import world_regions as wr  # noqa: E402
from capsule_studio.plugins.registry import STUDIO_HOSTS  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class QtRegionsTests(QtTestCase):
   """!The Regions panel and the map list."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!Copies the sandboxes.
      @return None
      """
      ## Temporary root.
      self.root = Path(tempfile.mkdtemp(prefix="capsule_qt_regions_"))
      apps = copy_engine_apps(self.root, ["sandbox_map", "sandbox_bestiary"], ("data", "reference"))
      ## The map sandbox's world.
      self.world = apps / "sandbox_map" / "data" / "world.json"
      ## The bestiary sandbox's project.
      self.bestiary_project = apps / "sandbox_bestiary" / "reference" / "project.json"
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.root, ignore_errors=True)

   def settle(self) -> None:
      """!Runs pending events.
      @return None
      """
      for _ in range(3):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def rows(self, panel: QtWidgets.QWidget) -> dict[str, tuple[str, str]]:
      """!The rules table as {rule: (value, source)}.
      @param panel  the Regions panel
      @return its rows
      """
      t = panel.table
      return {t.item(r, 1).text(): (t.item(r, 2).text(), t.item(r, 3).text()) for r in range(t.rowCount())}

   def test_regions_panel(self) -> None:
      """!Rules and sources, edits, refusals, Undo."""
      from capsule_studio.ui.editors.world_regions import RegionsPanel
      from capsule_studio.ui.panes import holds_panel
      from capsule_studio.ui.world_shell import WorldWindow
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      w.show()
      self.settle()
      panel = next(p for p in w.panels if isinstance(p, RegionsPanel))
      w.tabs.setCurrentWidget(panel)
      self.settle()
      self.assertTrue(holds_panel(panel.tree.parentWidget()) or panel.findChild(QtWidgets.QSplitter) is not None)
      self.assertTrue(panel.choose("subregion", "echo_cave"))
      self.settle()
      self.assertEqual(self.rows(panel)["darkness"], ("3", "region 'underground'"))
      self.assertTrue(panel.choose("map", "cave"))
      self.settle()
      self.assertEqual(self.rows(panel)["location"], ('"cave"', "map"))   # its own wins over the region's
      self.assertFalse(panel.value.isEnabled())   # a map's values are set on its own tab
      # a rule set at the subregion wins over the region's
      panel.choose("subregion", "echo_cave")
      self.settle()
      panel.table.setCurrentCell(list(self.rows(panel)).index("darkness"), 0)
      self.assertTrue(panel.set_rule("1"))
      self.settle()
      self.assertEqual(self.rows(panel)["darkness"], ("1", "here"))
      self.assertFalse(panel.set_rule("99"))   # past the darkest level: the engine refuses, nothing changes
      self.settle()
      w.undo()
      self.settle()
      self.assertNotIn("rules", wr.find(w.project.world.data, "subregion", "echo_cave"))
      # a level added under the chosen region, a map moved into it, the old one removed, renamed
      panel.choose("region", "underground")
      self.assertTrue(panel.add_level("subregion", "grotto"))
      self.settle()
      self.assertTrue(panel.choose("map", "cave"))
      self.assertTrue(panel.move_map("grotto"))
      self.settle()
      self.assertEqual(wr.subregion_of(w.project.world.data, "cave"), "grotto")
      panel.choose("region", "underground")
      self.assertFalse(panel.remove_level())   # it holds the cave
      panel.choose("subregion", "echo_cave")
      self.assertTrue(panel.remove_level())
      panel.choose("subregion", "grotto")
      self.assertTrue(panel.rename_level("deep"))
      self.settle()
      self.assertEqual(wr.chain(w.project.world.data, "cave"), ("sandbox", "underground", "deep"))

   def test_advanced_configuration(self) -> None:
      """!The collapsed Advanced configuration section: the repeated-names switch, a chosen map's own advanced rules
      (kept out of its main table) set and cleared; a level's shown name."""
      from capsule_studio.ui.editors.world_regions import RegionsPanel
      from capsule_studio.ui.world_shell import WorldWindow
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      w.show()
      self.settle()
      panel = next(p for p in w.panels if isinstance(p, RegionsPanel))
      w.tabs.setCurrentWidget(panel)
      self.settle()
      self.assertFalse(panel.advanced.expanded())   # collapsed by default
      self.assertTrue(panel.advanced.body.isHidden())
      panel.advanced.set_expanded(True)
      self.assertFalse(panel.advanced.body.isHidden())
      # a level's shown name; a repeat refused until the switch allows it
      panel.choose("region", "surface")
      self.settle()
      self.assertTrue(panel.set_label("Up Top"))
      self.assertEqual(wr.label_of(wr.find(w.project.world.data, "region", "surface")), "Up Top")
      panel.choose("region", "underground")
      self.settle()
      self.assertFalse(panel.set_label("Up Top"))
      panel.duplicates.setChecked(True)
      self.settle()
      self.assertTrue(wr.duplicates_allowed(w.project.world.data))
      self.assertTrue(panel.set_label("Up Top"))
      # a chosen map: its advanced rules only in the section
      self.assertTrue(panel.choose("map", "cave"))
      self.settle()
      self.assertNotIn("flight_menu", self.rows(panel))
      t = panel.map_table
      keys = [t.item(r, 0).text() for r in range(t.rowCount())]
      self.assertEqual(keys, wr.advanced_map_rules())
      t.setCurrentCell(keys.index("flight_menu"), 0)
      self.assertTrue(panel.map_value.isEnabled())
      self.assertTrue(panel.set_map_rule('"subregion"'))
      self.settle()
      self.assertEqual(wr.map_rule_of(w.project.map("cave").data, "flight_menu"), "subregion")
      shown = {t.item(r, 0).text(): (t.item(r, 1).text(), t.item(r, 2).text()) for r in range(t.rowCount())}
      self.assertEqual(shown["flight_menu"], ('"subregion"', "map"))
      self.assertFalse(panel.set_map_rule("galaxy"))   # the engine refuses it; nothing changes
      self.assertTrue(panel.clear_map_rule())
      self.assertIsNone(wr.map_rule_of(w.project.map("cave").data, "flight_menu"))
      # a level chosen: the map table is off, the level's own table lists every rule
      panel.choose("subregion", "echo_cave")
      self.settle()
      self.assertIn("flight_menu", self.rows(panel))
      from capsule_studio.ui.widgets import is_enabled
      self.assertFalse(is_enabled(panel.map_table))

   def test_map_list_by_tree(self) -> None:
      """!The Map tab's list shows the levels; a map moves into a subregion."""
      from capsule_studio.ui.editors.mapedit import MapPanel
      from capsule_studio.ui.world_shell import WorldWindow
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      w.show()
      self.settle()
      maps = next(p for p in w.panels if isinstance(p, MapPanel))
      top = maps.map_list.topLevelItem(0)
      self.assertEqual(maps.map_list.node(top), ("level", ("world", "sandbox")))
      self.assertEqual(top.child(0).text(0), "surface (region)")
      self.assertTrue(maps.move_to_subregion("hut", "park"))
      self.settle()
      self.assertEqual(wr.subregion_of(w.project.world.data, "hut"), "park")

   def test_bestiary_by_level(self) -> None:
      """!The Bestiary page's By level tab rolls the chosen entry's habitat up the tree."""
      from capsule_studio.ui.bestiary_app import world_of
      from capsule_studio.ui.world_shell import WorldWindow
      w = WorldWindow([], world_of(str(self.bestiary_project)), "bestiary-editor", "CapsuleCreatures Bestiary Editor")
      w.show()
      self.settle()
      page = next(p for p in w.panels if p.panel_id == "bestiary")
      w.tabs.setCurrentWidget(page)
      page.refresh()
      self.settle()
      tab = page.habitat_tab
      tab.choose("duskowl")
      self.settle()
      cells = {(tab.levels.item(r, 0).text(), tab.levels.item(r, 1).text()): tab.levels.item(r, 2).text()
               for r in range(tab.levels.rowCount())}
      self.assertEqual(cells[("region", "highlands")], "yes")


if __name__ == "__main__":
   unittest.main()
