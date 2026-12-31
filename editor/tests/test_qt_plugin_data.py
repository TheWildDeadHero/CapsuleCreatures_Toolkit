#!/usr/bin/env python3
"""!Smoke test of the Plugin data panel (plugin API 3) on the Studio's world page: the tab shows for a game with a
connector, the inspector built from the sample connector's schema edits blocks with undo, cells follow the chooser,
the preview and the CSV format work, and the Studio's other pages share their documents.
Skipped when PySide6 is missing; uses Qt's offscreen platform.
"""
from __future__ import annotations

import json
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

from capsule_studio.plugins.registry import STUDIO_HOSTS  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from test_plugin_data import OTHER_PARTY, PARTY, SAMPLE_ID, make_game, read_json  # noqa: E402

## Times pending events are run by settle().
SETTLE_ROUNDS = 3


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class QtPluginDataTests(QtTestCase):
   """!The world page on a copy of the map sandbox listing the sample plugin."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!Copies the game.
      @return None
      """
      ## Temporary root.
      self.root = Path(tempfile.mkdtemp(prefix="capsule_qt_plugin_data_"))
      ## The project manifest.
      self.project = make_game(self.root)
      ## The world.
      self.world = self.project.parent.parent / "data" / "world.json"
      ## The battle manifest.
      self.battle = self.root / "samples" / "starter" / "battle.json"
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))

   def tearDown(self) -> None:
      """!Removes the copy and the plugins' private modules.
      @return None
      """
      shutil.rmtree(self.root, ignore_errors=True)
      for name in [n for n in sys.modules if n.startswith(("capsule_connector_", "_capsule_plugin_sample"))]:
         del sys.modules[name]

   def settle(self) -> None:
      """!Runs pending events (scheduled refreshes).
      @return None
      """
      for _ in range(SETTLE_ROUNDS):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def test_plugin_data_tab(self) -> None:
      """!Records, adding a block, fields as undo steps, cells, problems, the preview, export and import.
      @return None
      """
      from capsule_studio.ui.editors.mapedit import MapPanel
      from capsule_studio.ui.world_shell import WorldWindow
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      w.show()
      self.settle()
      pd = next(p for p in w.panels if p.panel_id == "plugin-data")
      mp = next(p for p in w.panels if isinstance(p, MapPanel))
      w.tabs.setCurrentWidget(pd)
      self.settle()
      self.assertEqual((pd.plugin_box.currentText(), pd.plugin_id()), ("Party moods (sample plugin)", SAMPLE_ID))
      self.assertEqual([pd.point_box.itemText(i) for i in range(pd.point_box.count())], ["party", "map", "cell"])
      self.assertTrue(pd.choose(SAMPLE_ID, "party", PARTY))
      self.assertTrue(pd.add_button.isEnabled())
      self.assertFalse(pd.form_box.isEnabled())
      self.assertEqual(sorted(pd._editors), ["bonus", "mood", "rival"])
      # Add the block, then set fields: each is an undo step on battle.json.
      self.assertTrue(pd.add_block())
      self.settle()
      battle = w.project.document(self.battle, "capsule.battle/1")
      self.assertEqual(battle.data["parties"][0]["ext"], {SAMPLE_ID: {}})
      self.assertIs(pd.current_document(), battle)
      mood = pd._editors["mood"][0]
      mood.setCurrentText("angry")
      mood.activated.emit(mood.currentIndex())
      self.settle()
      bonus = pd._editors["bonus"][0]
      bonus.setValue(6)
      self.settle()
      self.assertEqual(battle.data["parties"][0]["ext"], {SAMPLE_ID: {"mood": "angry", "bonus": 6}})
      self.assertEqual(pd.problems.text(), "No problems")
      self.assertEqual(pd.preview.toPlainText(), f"{PARTY} fights angry.\nThe AI adds 6 to its scores.")
      self.assertTrue(pd.records.currentItem().text().startswith("●"))
      w.undo()
      self.settle()
      self.assertEqual(battle.data["parties"][0]["ext"], {SAMPLE_ID: {"mood": "angry"}})
      # Its own rival: the connector's validate hook, shown under the form.
      rival = pd._editors["rival"][0]
      rival.setCurrentText(PARTY)
      rival.activated.emit(rival.currentIndex())
      self.settle()
      self.assertIn("its own rival", pd.problems.text())
      rival.setCurrentText(OTHER_PARTY)
      rival.activated.emit(rival.currentIndex())
      self.settle()
      self.assertEqual(pd.problems.text(), "No problems")
      # Cells: the chooser follows the Map tab's map; Go shows a cell without a block.
      mp.select_map("cave")
      self.settle()
      pd.point_box.setCurrentText("cell")
      self.settle()
      self.assertEqual(pd.cell_map.currentText(), "cave")
      pd.choose_cell(-3, -4)
      self.assertEqual(pd.record(), "cave@-3,-4")
      self.assertTrue(pd.add_block())
      self.settle()
      self.assertEqual(w.project.map("cave").data["cell_ext"], {SAMPLE_ID: [{"at": [-3, -4], "mood": "calm"}]})
      self.assertEqual([d for d in w.extensions.validate(w.project, "cave") if d.plugin == SAMPLE_ID], [])
      self.assertTrue(pd.remove_block())
      self.settle()
      self.assertNotIn("cell_ext", w.project.map("cave").data)
      # Export and import with the sample's CSV format.
      pd.point_box.setCurrentText("party")
      self.settle()
      sheet = self.root / "moods.csv"
      self.assertEqual(pd.format_box.count(), 1)
      self.assertTrue(pd.export_file(sheet))
      self.assertIn(f"{PARTY},angry,0,{OTHER_PARTY}", sheet.read_text(encoding="utf-8"))
      sheet.write_text(f"party,mood,bonus,rival\n{PARTY},,,\n{OTHER_PARTY},cheerful,2,\n", encoding="utf-8")
      self.assertTrue(pd.import_file(sheet))
      self.settle()
      self.assertNotIn("ext", battle.data["parties"][0])
      self.assertEqual(battle.data["parties"][1]["ext"], {SAMPLE_ID: {"mood": "cheerful", "bonus": 2}})
      self.assertTrue(w.save_all())
      self.assertEqual(read_json(self.battle)["parties"][1]["ext"], {SAMPLE_ID: {"mood": "cheerful", "bonus": 2}})
      w.close()

   def test_decimal_json_and_battle_fields(self) -> None:
      """!A connector's decimal field is a decimal box, its json field a JSON box, and the battle point's one record is
      the battle data itself.
      @return None
      """
      from capsule_studio.ui.world_shell import WorldWindow
      folder = self.project.parent.parent / "plugins" / "probe"
      (folder / "probe").mkdir(parents=True)
      (folder / "probe" / "__init__.py").write_text("", encoding="utf-8")
      (folder / "probe" / "connector.py").write_text(
         "def register(c):\n"
         "   c.attach('battle', c.block(scale=c.integer(1, 100, default=10)))\n"
         "   c.attach('item', c.block(base=c.number(0, 255, default=1), rule=c.json(default=None)))\n",
         encoding="utf-8")
      (folder / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.probe", "version": "2026.12.27.0600", "api": 3,
         "connector": {"module": "probe.connector"}}), encoding="utf-8")
      data = read_json(self.project)
      data["plugins"] = ["plugins/probe"]
      self.project.write_text(json.dumps(data), encoding="utf-8")
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      self.settle()
      pd = next(p for p in w.panels if p.panel_id == "plugin-data")
      item = read_json(self.battle)["items"][0]["name"]
      self.assertTrue(pd.choose("acme.probe", "item", item))
      self.assertTrue(pd.add_block())
      self.settle()
      base = pd._editors["base"][0]
      self.assertIsInstance(base, QtWidgets.QDoubleSpinBox)
      base.setValue(1.5)
      self.settle()
      battle = w.project.document(self.battle, "capsule.battle/1")
      self.assertEqual(battle.data["items"][0]["ext"]["acme.probe"], {"base": 1.5})
      base.setValue(2)
      self.settle()
      self.assertEqual(battle.data["items"][0]["ext"]["acme.probe"]["base"], 2)   # whole stays whole
      self.assertIsInstance(pd._editors["rule"][0].findChild(QtWidgets.QPlainTextEdit), QtWidgets.QPlainTextEdit)
      self.assertTrue(pd.choose("acme.probe", "battle", "battle"))
      self.assertTrue(pd.add_block())
      self.settle()
      self.assertEqual(battle.data["ext"], {"acme.probe": {}})
      w._confirm_discard = lambda: True   # unsaved on purpose: no question
      w.close()

   def test_bestiary_and_area_points(self) -> None:
      """!The bestiary point's one record is the bestiary, the area point's records its areas; a block goes into the
      bestiary file, which still compiles.
      @return None
      """
      from capsule_studio.core import engine
      from capsule_studio.ui.world_shell import WorldWindow
      folder = self.project.parent.parent / "plugins" / "probe"
      (folder / "probe").mkdir(parents=True)
      (folder / "probe" / "__init__.py").write_text("", encoding="utf-8")
      (folder / "probe" / "connector.py").write_text(
         "def register(c):\n"
         "   c.attach('bestiary', c.block(source=c.text(20, default='')))\n"
         "   c.attach('area', c.block(section=c.integer(0, 255, default=0)))\n",
         encoding="utf-8")
      (folder / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.probe", "version": "2026.12.28.1100", "api": 3,
         "connector": {"module": "probe.connector"}}), encoding="utf-8")
      data = read_json(self.project)
      data["plugins"] = ["plugins/probe"]
      self.project.write_text(json.dumps(data), encoding="utf-8")
      bestiary_path = self.project.parent.parent / data["bestiary"]   # relative to the game folder
      area = read_json(bestiary_path)["areas"][0]["name"]
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      self.settle()
      pd = next(p for p in w.panels if p.panel_id == "plugin-data")
      self.assertTrue(pd.choose("acme.probe", "area", area))
      self.assertTrue(pd.add_block())
      self.settle()
      pd._editors["section"][0].setValue(7)
      self.settle()
      self.assertTrue(pd.choose("acme.probe", "bestiary", "bestiary"))
      self.assertTrue(pd.add_block())
      self.settle()
      self.assertTrue(w.save_all())
      saved = read_json(bestiary_path)
      self.assertEqual(saved["areas"][0]["ext"], {"acme.probe": {"section": 7}})
      self.assertEqual(saved["ext"], {"acme.probe": {}})
      engine.tool("bestiary_compiler").load(bestiary_path)   # the blocks are taken off before the key check
      w.close()

   def test_hidden_without_connectors(self) -> None:
      """!A game whose plugins have no connector shows no Plugin data tab.
      @return None
      """
      from capsule_studio.ui.world_shell import WorldWindow
      data = read_json(self.project)
      data["plugins"] = []
      self.project.write_text(json.dumps(data), encoding="utf-8")
      w = WorldWindow(path=str(self.world), host_id=STUDIO_HOSTS)
      self.settle()
      self.assertNotIn("plugin-data", [p.panel_id for p in w.panels])
      w.close()


if __name__ == "__main__":
   unittest.main()
