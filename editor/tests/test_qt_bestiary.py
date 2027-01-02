#!/usr/bin/env python3
"""!Smoke test of the Bestiary page's Qt layer: the bestiary editor's window on a copy of the engine's bestiary
sandbox (every tab, the entries table's editors per kind, refusals, Undo; the Habitat tab's tiers, rarity column and
map tint, the Reveal tab's rules and preview; D-52 the Research tab), the Studio's World page tab, the empty
states (no world, a game without a bestiary: New bestiary...), and the sample plugin's tab and importer (plugin API
4). Skipped when PySide6 is missing; uses Qt's offscreen platform, so it needs no display.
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

from capsule_studio.core import bestiary as bs  # noqa: E402
from capsule_studio.plugins.registry import STUDIO_HOSTS  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## The sample plugin of the Bestiary page's points.
SAMPLE_PLUGIN = Path(__file__).resolve().parents[2] / "examples" / "plugins" / "bestiary_sample"


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class QtBestiaryTests(QtTestCase):
   """!Builds the windows on copies of the sandboxes and drives the panel."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!Copies the bestiary sandbox and the map sample (with the Starter they name).
      @return None
      """
      ## Temporary apps folder.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_qt_bestiary_")),
                                   ["sandbox_bestiary", "sandbox_map"], ("data", "reference"))
      ## The bestiary sandbox's game folder.
      self.game = self.root / "sandbox_bestiary"
      ## Its world.
      self.world = self.game / "data" / "world.json"
      ## The windows to close.
      self.windows = []

   def tearDown(self) -> None:
      """!Closes the windows, removes the copy.
      @return None
      """
      for w in self.windows:
         w._confirm_discard = lambda: True   # unsaved test edits: no question on close
         w.close()
         w.deleteLater()
      self.settle()
      shutil.rmtree(self.root.parent, ignore_errors=True)

   def settle(self) -> None:
      """!Runs pending events (scheduled refreshes).
      @return None
      """
      for _ in range(3):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def window(self, world: Path | None = None, host: str | tuple[str, ...] = "bestiary-editor") -> object:
      """!A world window with the Bestiary panel.
      @param world  world.json, or None for none
      @param host   host id(s)
      @return WorldWindow
      """
      from capsule_studio.ui.world_shell import WorldWindow
      w = WorldWindow([] if host == "bestiary-editor" else None, str(world) if world else None, host,
                      "CapsuleCreatures Bestiary Editor")
      self.windows.append(w)
      w.show()
      self.settle()
      return w

   def panel(self, w: object) -> object:
      """!The window's Bestiary panel.
      @param w  WorldWindow
      @return BestiaryPanel
      """
      w.tabs.setCurrentWidget(next(p for p in w.panels if p.panel_id == "bestiary"))
      self.settle()
      return next(p for p in w.panels if p.panel_id == "bestiary")

   def saved(self) -> dict:
      """!The bestiary as saved.
      @return its JSON
      """
      return json.loads((self.game / "data" / "bestiary.json").read_text(encoding="utf-8"))

   def test_standalone_window_and_entries(self) -> None:
      """!The editor shows only its panel; the entries table has a column per parameter and each kind's field;
      an edit goes through Undo; a refused one says why and changes nothing.
      @return None
      """
      w = self.window(self.world)
      self.assertEqual([p.panel_id for p in w.panels], ["bestiary"])
      p = self.panel(w)
      self.assertEqual([p.tabs.tabText(i) for i in range(p.tabs.count())],
                       ["Entries", "Dexes", "Parameters", "Areas", "Habitat", "Reveal", "Held items",
                        "Research"])
      self.assertIn("bestiary.json: 8 entries, 2 dexes, 9 parameters, 4 areas", p.heading.text())
      self.assertEqual(p.problems.text(), "The bestiary compiles.")
      t = p.entries_tab.table
      headers = [t.horizontalHeaderItem(i).text() for i in range(t.columnCount())]
      self.assertEqual(headers[:5], ["#", "Key", "Species", "category (text)", "height (number)"])
      self.assertEqual(t.item(0, 1).text(), "sproutle")
      met = headers.index("met (number)")
      self.assertFalse(t.item(0, met).flags() & QtCore.Qt.ItemFlag.ItemIsEditable)   # a save parameter
      delegate = t.itemDelegate()
      option = QtWidgets.QStyleOptionViewItem()

      def editor(col: int) -> QtWidgets.QWidget:
         """!The field of row 2 (duskowl), column col, filled.
         @param col  column
         @return the editor
         """
         index = t.model().index(2, col)
         e = delegate.createEditor(t.viewport(), option, index)
         delegate.setEditorData(e, index)
         return e

      height = editor(headers.index("height (number)"))
      self.assertIsInstance(height, QtWidgets.QSpinBox)
      self.assertEqual((height.minimum(), height.maximum(), height.value()), (0, 1023, 9))
      category = editor(headers.index("category (text)"))
      self.assertEqual((category.maxLength(), category.text()), (10, "Dusk Owl"))
      color = editor(headers.index("color (choice)"))
      self.assertEqual(([color.itemText(i) for i in range(color.count())][:2], color.currentText()),
                       (["green", "brown"], "brown"))
      marks = editor(headers.index("marks (flags)"))
      self.assertEqual(marks.value(), ["flies"])
      rival = editor(headers.index("rival (species)"))
      self.assertEqual((rival.itemText(0), rival.currentText()), ("-", "Glimmet"))
      home = editor(headers.index("home (area)"))
      self.assertEqual([home.itemText(i) for i in range(home.count())], ["-", "meadow", "pond", "cave", "ridge"])
      sizes = editor(headers.index("sizes (list)"))
      self.assertEqual(sizes.text(), "8, 9, 10, 11")
      species = editor(2)
      self.assertEqual(species.currentText(), "Duskowl")

      # an edit through the field: one undo step
      marks.boxes["glows"].setChecked(True)
      delegate.setModelData(marks, t.model(), t.model().index(2, headers.index("marks (flags)")))
      self.settle()
      self.assertEqual(t.item(2, headers.index("marks (flags)")).text(), "glows, flies")
      self.assertEqual(w.document.undo_label(), "duskowl marks")
      height.setValue(1000)
      delegate.setModelData(height, t.model(), t.model().index(2, headers.index("height (number)")))
      self.settle()
      self.assertEqual(t.item(2, headers.index("height (number)")).text(), "1000")
      w.undo()
      self.settle()
      self.assertEqual(t.item(2, headers.index("height (number)")).text(), "9")

      # a value the compiler refuses: the data stays, the status bar says why
      sizes.setText("1, 2, 3, 4, 5")
      delegate.setModelData(sizes, t.model(), t.model().index(2, headers.index("sizes (list)")))
      self.settle()
      self.assertIn("a list of up to 4 values", w.statusBar().currentMessage())
      self.assertEqual(t.item(2, headers.index("sizes (list)")).text(), "8, 9, 10, 11")

      # the buttons
      t.setCurrentCell(2, headers.index("category (text)"))
      self.assertTrue(p.entries_tab.add_entry("mossle", "Sproutle"))
      self.settle()
      self.assertEqual(t.item(3, 1).text(), "mossle")
      t.setCurrentCell(3, 1)
      self.assertTrue(p.entries_tab.move_entry(-1))
      self.settle()
      self.assertEqual(t.item(2, 1).text(), "mossle")
      t.setCurrentCell(3, headers.index("category (text)"))
      self.assertTrue(p.entries_tab.clear_value())
      self.settle()
      self.assertEqual(t.item(3, headers.index("category (text)")).text(), "")
      w.save_all()
      self.assertIn("mossle", [e["key"] for e in self.saved()["entries"]])
      self.assertNotIn("category", self.saved()["values"]["duskowl"])

   def test_dexes_params_areas_habitat(self) -> None:
      """!The other tabs' actions, each one undo step.
      @return None
      """
      w = self.window(self.world)
      p = self.panel(w)
      b = p.bestiary()

      # dexes: the valley dex's order
      p.tabs.setCurrentWidget(p.dexes_tab)
      d = p.dexes_tab
      d.dex_list.setCurrentRow(1)
      self.settle()
      self.assertFalse(d.all_box.isChecked())
      self.assertEqual(d.entry_list.item(0).text(), "1. tidepup  (Tidepup)")
      d.entry_list.setCurrentRow(0)
      self.assertTrue(d.move_entry(1))
      self.settle()
      self.assertEqual(b.dex_entries("valley")[:2], ["sproutle", "tidepup"])
      self.assertTrue(d.add_entry("starmote"))
      self.settle()
      self.assertIn("starmote", b.dex_entries("valley"))
      self.assertTrue(d.add_dex("ridge"))
      self.settle()
      self.assertEqual(d.dex_list.count(), 3)

      # parameters: a kind change the values do not fit is refused, with Drop it goes through
      p.tabs.setCurrentWidget(p.params_tab)
      pt = p.params_tab
      pt.param_list.setCurrentRow(1)   # height
      self.settle()
      self.assertEqual((pt.kind.currentText(), pt.fields["bits"].text()), ("number", "10"))
      self.assertTrue(pt.fields["bits"].isVisibleTo(pt))
      self.assertFalse(pt.fields["choices"].isVisibleTo(pt))
      pt.kind.setCurrentText("choice")
      self.assertTrue(pt.fields["choices"].isVisibleTo(pt))
      pt.fields["choices"].setText("short, tall")
      self.assertFalse(pt.apply())
      self.assertIn("unknown choice", w.statusBar().currentMessage())
      self.assertEqual(b.param("height")["kind"], "number")
      pt.drop_values.setChecked(True)
      self.assertTrue(pt.apply())
      self.settle()
      self.assertEqual(b.param("height"), {"name": "height", "kind": "choice", "choices": ["short", "tall"]})
      self.assertTrue(pt.add_param("weight", "number"))
      self.settle()
      self.assertIn("weight (number)", [p.entries_tab.table.horizontalHeaderItem(i).text()
                                        for i in range(p.entries_tab.table.columnCount())])

      # areas: a map with encounter tables in no area is flagged
      p.tabs.setCurrentWidget(p.areas_tab)
      a = p.areas_tab
      a.area_list.setCurrentRow(1)   # pond
      self.settle()
      pond = next(a.map_list.item(i) for i in range(a.map_list.count()) if a.map_list.item(i).text() == "pond")
      pond.setCheckState(QtCore.Qt.CheckState.Unchecked)
      self.settle()
      self.assertEqual(b.area("pond")["maps"], [])
      self.assertIn("pond", a.unplaced.text())
      flagged = [a.map_list.item(i).text() for i in range(a.map_list.count())]
      self.assertIn("pond  ! encounter tables, in no area", flagged)
      self.assertIn("warning: bestiary.json: map 'pond' has encounter tables", p.problems.text())
      w.undo()
      self.settle()
      self.assertEqual(b.area("pond")["maps"], ["pond"])

      # habitat: computed, override, result
      p.tabs.setCurrentWidget(p.habitat_tab)
      h = p.habitat_tab
      h.choose("voltmink")
      self.settle()
      rows = {h.table.item(r, 0).text(): r for r in range(h.table.rowCount())}
      self.assertEqual(h.table.item(rows["pond"], 1).text(), "lure; requires rain")
      self.assertEqual(h.table.cellWidget(rows["pond"], 2).currentText(), "take out")
      self.assertEqual(h.table.item(rows["pond"], 3).text(), "")
      self.assertTrue(h.set_override("pond", 0))
      self.settle()
      self.assertIn("pond (lure: rare; requires rain)", h.result.text())
      self.assertTrue(h.set_hidden(True))
      self.settle()
      self.assertTrue(h.hidden.isChecked())
      self.assertIn("Habitat: hidden", h.result.text())
      w.save_all()
      self.assertEqual(self.saved()["values"]["voltmink"]["habitat"], {"hidden": True})

   def test_tiers_map_and_reveal(self) -> None:
      """!The Habitat tab's rarity column, tiers box and map tint; the Reveal tab's rules and preview.
      @return None
      """
      w = self.window(self.world)
      p = self.panel(w)
      b = p.bestiary()
      p.tabs.setCurrentWidget(p.habitat_tab)
      h = p.habitat_tab
      h.choose("duskowl")
      self.settle()
      rows = {h.table.item(r, 0).text(): r for r in range(h.table.rowCount())}
      self.assertEqual(h.table.item(rows["cave"], 4).text(), "walk: uncommon 50%")
      self.assertEqual(h.table.item(rows["meadow"], 4).text(), "walk: common 100%")

      # the map: duskowl's maps tinted by its tiers, the others dimmed; pictures drawn on demand
      h.views.setCurrentIndex(1)
      self.settle()
      m = h.map
      self.assertEqual(m.count(), len(b.map_names()))
      self.assertEqual(m.tint_of("cave"), (True, 1))
      self.assertEqual(m.tint_of("meadow_east"), (True, 0))
      self.assertEqual(m.tint_of("pond"), (False, None))
      m.drain()   # what the view has not drawn yet (its timer may have drawn them all while the test settled)
      self.assertIsNotNone(m.picture("cave"))
      first = m.picture("cave")
      h.choose("glimmet")   # an added area (no maps): nothing tinted
      self.settle()
      m.drain()
      self.assertIs(m.picture("cave"), first)   # kept: its compiled map did not change
      self.assertFalse(any(m.tint_of(n)[0] for n in b.map_names()))
      self.assertIn("uncommon", h.legend.text())
      self.assertTrue(m.verticalScrollBar().isEnabled())   # the map scrolls

      # tiers: edited in place, added, refused when out of order, moved
      h.views.setCurrentIndex(2)
      t = h.tiers
      self.assertEqual(t.table.rowCount(), 3)
      self.assertTrue(t.set_tier("uncommon", minimum="25%"))
      self.settle()
      self.assertEqual(b.tiers()[1], {"name": "uncommon", "min": "25%"})
      self.assertFalse(t.add_tier("mythic", "50%"))   # above the rare tier's min: refused
      self.assertIn("min must be below", w.statusBar().currentMessage())
      self.assertTrue(t.set_tier("rare", minimum="5%"))
      self.assertTrue(t.add_tier("mythic", "0"))
      self.settle()
      self.assertFalse(t.add_tier("never", "0"))
      t.table.setCurrentCell(3, 0)
      self.assertTrue(t.remove_tier())
      self.settle()
      self.assertEqual([x["name"] for x in b.tiers()], ["common", "uncommon", "rare"])
      h.choose("voltmink")
      self.settle()
      self.assertEqual(h.map.tint_of("meadow_west"), (True, 1))   # 2/7 is past 25% now: uncommon
      w.save_all()
      self.assertEqual(self.saved()["functions"][0]["tiers"][1]["min"], "25%")

      # reveal: rules, a rule's subjects and condition, the preview
      p.tabs.setCurrentWidget(p.reveal_tab)
      self.settle()
      r = p.reveal_tab
      self.assertEqual(r.rules.rowCount(), 4)
      self.assertEqual(r.rules.item(2, 2).text(), "caught, met>=2")
      self.assertEqual(r.rules.item(3, 2).text(), "research_level>=1")   # D-52
      self.assertFalse(r.add_fn_button.isVisibleTo(r))
      r.state.setCurrentText("seen")
      self.settle()
      self.assertIn("Shows: category, met, defeated, habitat, research", r.preview.text())
      r.rules.setCurrentCell(0, 0)
      self.settle()
      checked = r.checked()
      self.assertEqual(checked, ["category", "habitat"])
      r.when.setText("caught")
      self.assertTrue(r.apply())
      self.settle()
      self.assertEqual(b.reveal_rules()[0], {"params": ["category", "habitat"], "when": "caught"})
      self.assertIn("Hides: category", r.preview.text())
      r.when.setText("heard")
      self.assertFalse(r.apply())
      self.assertTrue(r.add_rule(["color"], "seen, met>=1"))
      self.settle()
      self.assertEqual(b.reveal_rules()[-1]["when"], ["seen", {"param": "met", "at_least": 1}])
      r.counter_values.setText("met=1")
      r._fill_preview()
      self.assertIn("color", r.preview.text().split("Hides")[0])
      self.assertTrue(r.move_rule(-1))
      self.settle()
      self.assertEqual(r.chosen(), 3)
      self.assertTrue(r.remove_rule())
      self.settle()
      self.assertEqual(len(b.reveal_rules()), 4)
      w.undo()
      self.settle()
      self.assertEqual(len(b.reveal_rules()), 5)
      # D-52: the preview's entry gives the counters a research level (color at level 1)
      r.counter_values.setText("met=2")
      r.preview_entry.setCurrentText("tidepup")
      r._fill_preview()
      self.assertIn("color", r.preview.text().split("Hides")[0])

   def test_research(self) -> None:
      """!D-52: the Research tab: the tasks, a task's form, add / remove / move, the levels, the preview; refusals say
      why and leave the data; Undo.
      @return None
      """
      w = self.window(self.world)
      p = self.panel(w)
      p.tabs.setCurrentWidget(p.research_tab)
      self.settle()
      t = p.research_tab
      b = p.bestiary()
      self.assertEqual(t.tasks.rowCount(), 2)
      self.assertEqual(t.tasks.item(0, 1).text(), "sightings")
      self.assertEqual(t.levels.text(), "20, 40, 60")
      self.assertFalse(t.add_fn_button.isVisibleTo(t))
      self.assertEqual((t.name_box.text(), t.event_box.currentText(), t.counter.currentText(), t.steps.text()),
                       ("sightings", "seen", "met", "1, 2, 5"))
      self.assertIn("Arc Bolt", [t.move_box.itemText(i) for i in range(t.move_box.count())])
      # the preview: Tidepup at met 2 and defeated 1
      t.preview_entry.setCurrentText("tidepup")
      t.counter_values.setText("met=2, defeated=1")
      t._fill_preview()
      self.assertIn("30 points: level 1 of 3", t.preview.text())
      # a task: added (on a counter no task uses), changed through the form (a refused change says why), moved,
      # removed
      self.assertFalse(t.add_task())   # every counter has a task
      self.assertFalse(t.add_task(counter="met"))   # the sightings task's counter: refused
      self.assertTrue(p.run_change("Add counter", lambda b: bs.add_param(b, "foes", "number",
                                                                          {"bits": 8, "storage": "save"})))
      self.settle()
      self.assertTrue(t.add_task())
      self.settle()
      self.assertEqual(b.task_names(), ["sightings", "defeats", "task"])
      self.assertEqual(b.task("task")["counter"], "foes")
      self.assertEqual(t.chosen(), "task")
      t.name_box.setText("foes")
      t.event_box.setCurrentText("defeated")
      t.counter.setCurrentText("met")
      t.steps.setText("2, 4")
      t.points.setText("5, 10")
      t.entries.setText("tidepup")
      self.assertFalse(t.apply())   # met is the sightings task's counter on tidepup too
      self.assertEqual(b.task("task")["steps"], [1])
      t.steps.setText("4, 2")
      self.assertFalse(t.apply())
      t.steps.setText("2, 4")
      t.counter.setCurrentText("defeated")
      t.entries.setText("")
      self.assertFalse(t.apply())   # defeated is the defeats task's
      t.tasks.setCurrentCell(2, 0)
      t.name_box.setText("foes")
      t.event_box.setCurrentText("move_used")
      t.counter.setCurrentText("foes")
      t.steps.setText("2, 4")
      t.points.setText("5, 10")
      t.move_box.setCurrentText("Arc Bolt")
      t.entries.setText("voltmink")
      self.assertTrue(t.apply())
      self.settle()
      self.assertEqual(b.task("foes"), {"name": "foes", "event": "move_used", "counter": "foes", "steps": [2, 4],
                                        "points": [5, 10], "move": "Arc Bolt", "entries": ["voltmink"]})
      self.assertTrue(t.move_task(-1))
      self.settle()
      self.assertEqual(b.task_names(), ["sightings", "foes", "defeats"])
      self.assertFalse(t.set_levels("30, 10"))
      self.assertTrue(t.set_levels("15"))
      self.settle()
      self.assertEqual(b.research_levels(), [15])
      self.assertTrue(t.remove_task())
      self.settle()
      self.assertEqual(b.task_names(), ["sightings", "defeats"])
      w.undo()
      self.settle()
      self.assertIn("foes", b.task_names())
      w.save_all()
      self.assertEqual(self.saved()["functions"][3]["levels"], [15])

   def test_studio_page_and_empty_states(self) -> None:
      """!The Studio's World page has the tab; without a world the panel is greyed and says why; a game without a
      bestiary offers New bestiary....
      @return None
      """
      from capsule_studio.ui.widgets import is_enabled
      w = self.window(self.root / "sandbox_map" / "data" / "world.json", STUDIO_HOSTS)
      titles = [w.tabs.tabText(i) for i in range(w.tabs.count())]
      self.assertIn("Bestiary", titles)
      p = self.panel(w)
      self.assertIn("19 entries", p.heading.text())

      none = self.window(None)
      p = next(x for x in none.panels if x.panel_id == "bestiary")
      self.assertFalse(is_enabled(p.tabs))
      self.assertFalse(p.entries_tab.add_entry("x"))
      self.assertIn("Add entry: no world is open", none.statusBar().currentMessage())

      pj = self.root / "sandbox_map" / "reference" / "project.json"
      data = json.loads(pj.read_text(encoding="utf-8"))
      del data["bestiary"]
      pj.write_text(json.dumps(data), encoding="utf-8")
      (self.root / "sandbox_map" / "data" / "bestiary.json").unlink()
      w2 = self.window(self.root / "sandbox_map" / "data" / "world.json")
      p = self.panel(w2)
      self.assertIsNone(p.bestiary())
      self.assertFalse(is_enabled(p.tabs))
      self.assertTrue(p.new_button.isVisibleTo(p))
      self.assertTrue(is_enabled(p.new_button))
      self.assertFalse(p.areas_tab.add_area("x"))
      self.assertIn("names no bestiary", w2.statusBar().currentMessage())
      self.assertTrue(p.new_bestiary())
      self.settle()
      self.assertTrue(is_enabled(p.tabs))
      self.assertEqual(p.entries_tab.table.rowCount(), 19)
      self.assertIn("warning", p.problems.text())   # no area yet
      w2.undo()
      self.settle()
      self.assertIsNone(p.bestiary())
      w2.redo()
      self.settle()
      self.assertIsNotNone(p.bestiary())
      w2.save_all()
      self.assertEqual(json.loads(pj.read_text(encoding="utf-8"))["bestiary"], "data/bestiary.json")

   def test_plugin_tab_and_importer(self) -> None:
      """!The game's plugin adds a tab and an importer to the page.
      @return None
      """
      shutil.copytree(SAMPLE_PLUGIN, self.game / "plugins" / "bestiary_sample")
      pj = self.game / "reference" / "project.json"
      data = json.loads(pj.read_text(encoding="utf-8"))
      data["plugins"] = ["plugins/bestiary_sample"]
      pj.write_text(json.dumps(data), encoding="utf-8")
      w = self.window(self.world)
      p = self.panel(w)
      self.assertEqual(p.tabs.tabText(p.tabs.count() - 1), "Summary")
      self.assertIn("meadow: 4 entries", p.plugin_tabs["summary"].view.control("summary").widget.text())
      self.assertEqual([a.text() for a in p.import_button.menu().actions()], ["Entry values from CSV..."])
      csv = self.game / "values.csv"
      csv.write_text("key,species,height\nmossle,Sproutle,2\n", encoding="utf-8")
      self.assertTrue(p.run_import("example.bestiary_sample/csv_values", str(csv)))
      self.settle()
      self.assertIn("1 entries added", w.statusBar().currentMessage())
      self.assertIn("meadow: 5 entries", p.plugin_tabs["summary"].view.control("summary").widget.text())
      self.assertIn("mossle", p.bestiary().entry_keys())
      w.undo()
      self.settle()
      self.assertNotIn("mossle", p.bestiary().entry_keys())

   def test_app_opens_a_project(self) -> None:
      """!bestiary-editor takes a world, a project manifest or a game folder.
      @return None
      """
      from capsule_studio.ui import bestiary_app
      pj = self.game / "reference" / "project.json"
      self.assertEqual(bestiary_app.world_of(str(pj)), str(self.world.resolve()))
      self.assertEqual(bestiary_app.world_of(str(self.game)), str(self.world.resolve()))
      self.assertEqual(bestiary_app.world_of(str(self.world)), str(self.world))
      data = json.loads(pj.read_text(encoding="utf-8"))
      del data["maps"]
      pj.write_text(json.dumps(data), encoding="utf-8")
      self.assertIsNone(bestiary_app.world_of(str(pj)))
      self.assertEqual(bestiary_app.main([str(pj)]), bestiary_app.EXIT_USAGE)


if __name__ == "__main__":
   unittest.main()
