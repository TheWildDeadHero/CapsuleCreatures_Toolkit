#!/usr/bin/env python3
"""!Native panels drawn by this editor (ui/native_form.py, ui/native_panel.py): every control reports what the user
does and is updated in place; the sample examples/plugins/opponents_sample on the Battle page edits, undoes and saves
the game's battle data; a panel of its own file, on its own in a window and with errors. Skipped when PySide6 is
missing; uses Qt's offscreen platform.
"""
from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtGui, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import project as project_core  # noqa: E402
from capsule_studio.core.battle import BATTLE_SCHEMA  # noqa: E402
from capsule_studio.plugins import loader, registry  # noqa: E402
from capsule_studio.plugins import native as n  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402
from test_plugin_data import PARTY, SAMPLE_ID, make_game  # noqa: E402
from test_native_panels import SAMPLE_PLUGIN, every_control  # noqa: E402

## Times pending events are run by settle().
SETTLE_ROUNDS = 3
## The columns of the sample's table that can be changed.
REWARD_COLUMN, ESCAPE_COLUMN = 3, 4
## A plugin with one native panel on the Project page: it edits a file of its own, and fails on request.
NOTES_EXTENSION = '''
   from pathlib import Path
   from capsule_studio.plugins import native as n
   from capsule_studio.plugins import registry

   class Notes(n.NativePanel):
       broken = False

       def notes(self):
           return self.host.document(self.host.project_path().parent.parent / "notes.json", "capsule.project/1")

       def form(self):
           if self.broken:
               raise RuntimeError("no form today")
           return n.line("name", "Name", self.notes().data["name"])

       def handle(self, event):
           doc = self.notes()
           if event.value == "crash":
               raise RuntimeError("no such name")
           def rename():
               doc.data["name"] = event.value
               if event.value == "bad":
                   raise AttributeError("refused")
           self.host.edit("Rename notes", doc, rename)

   def register(ctx):
       ctx.add_native_panel("notes", "Notes", Notes, hosts=(registry.PROJECT_SETTINGS,))
   '''


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class NativeFormTests(QtTestCase):
   """!FormView on forms of its own."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!An empty form view that collects events.
      @return None
      """
      from capsule_studio.ui.native_form import FormView
      ## What the controls reported.
      self.events = []
      ## The view.
      self.view = FormView(self.events.append)

   def show(self, form: n.Node) -> None:
      """!Shows a form as the panel does.
      @param form  the form
      @return None
      """
      n.check_form(form)
      self.view.show_form(form)

   def widget(self, ident: str) -> QtWidgets.QWidget:
      """!A control's widget.
      @param ident  its id
      @return QWidget
      """
      return self.view.control(ident).widget

   def test_draws_every_control(self) -> None:
      """!Every control is drawn with its values, and showing the same form again changes and reports nothing.
      @return None
      """
      form = every_control()
      self.show(form)
      widgets = {i: self.widget(i) for i in ("button", "check", "choice", "number", "line", "table", "lines")}
      self.assertEqual(widgets["button"].text(), "Press")
      self.assertEqual(widgets["choice"].currentText(), "The b")
      self.assertEqual(widgets["number"].text(), "3 x")
      self.assertEqual(widgets["lines"].toPlainText(), "one\ntwo")
      tree = widgets["table"]
      self.assertEqual(tree.topLevelItemCount(), 1)
      child = tree.topLevelItem(0).child(0)
      self.assertEqual([child.text(c) for c in range(tree.columnCount())], ["B", "2", "", "y"])
      self.assertEqual(tree.topLevelItem(0).text(3), "The x")
      self.assertEqual(self.view.control("line").label.text(), "Name")
      self.show(every_control())
      self.assertEqual({i: self.widget(i) for i in widgets}, widgets)
      self.assertEqual(self.events, [])

   def test_reports_what_the_user_does(self) -> None:
      """!Each control's event.
      @return None
      """
      self.show(every_control())
      self.widget("button").click()
      self.widget("menu").menu().actions()[1].trigger()
      self.widget("check").click()
      self.widget("choice").activated.emit(0)
      self.widget("choice").activated.emit(1)   # the option it has: nothing new
      self.widget("number").setValue(5)
      self.view.control("slider").slider.setValue(4)
      self.widget("line").setText("Bo")
      self.widget("line").editingFinished.emit()
      self.widget("line").editingFinished.emit()   # left again without a change
      self.widget("lines").setPlainText("three")
      self.view.commit()
      with mock.patch.object(QtWidgets.QColorDialog, "getColor", return_value=QtGui.QColor("#ff0000")):
         self.widget("color").click()
      self.assertEqual([(e.id, e.do, e.value) for e in self.events], [
         ("button", "press", None), ("menu", "value", "b"), ("check", "value", False), ("choice", "value", "a"),
         ("number", "value", 5), ("slider", "value", 4), ("line", "value", "Bo"), ("lines", "value", "three"),
         ("color", "value", "#ff0000")])

   def test_table_reports(self) -> None:
      """!Choosing, double-clicking, typing, checking and picking in a table.
      @return None
      """
      self.show(every_control())
      tree = self.widget("table")
      delegate = self.view.control("table").delegate
      child = tree.topLevelItem(0).child(0)
      tree.setCurrentItem(child)
      tree.itemDoubleClicked.emit(child, 0)
      tree.itemDoubleClicked.emit(child, 1)   # a cell that can be changed
      child.setCheckState(2, QtCore.Qt.CheckState.Checked)
      tree.editItem(child, 0)
      self.assertIsNone(delegate.editor)   # the name cannot be changed
      tree.editItem(child, 1)
      delegate.editor.setText("7")
      self.view.commit()
      self.assertIsNone(delegate.editor)
      tree.editItem(child, 3)
      self.assertEqual(delegate.editor.currentText(), "y")
      delegate.editor.setCurrentIndex(0)
      delegate.editor.activated.emit(0)
      self.assertEqual([(e.do, e.value, e.row, e.column) for e in self.events], [
         ("value", "a/b", "", 0), ("activate", "a/b", "", 0), ("edit", "true", "a/b", 2), ("edit", "7", "a/b", 1),
         ("edit", "x", "a/b", 3)])
      self.show(every_control())   # the form did not take them: the table shows what the form says
      self.assertEqual(tree.topLevelItem(0).child(0).checkState(2), QtCore.Qt.CheckState.Unchecked)
      self.assertIs(tree.currentItem(), tree.topLevelItem(0))

   def test_typing_survives_a_redraw(self) -> None:
      """!Text being typed stays when something else changed, and gives way when its own value changed or the panel
      refused it.
      @return None
      """
      def form(value: str, other: str) -> n.Node:
         """!A form with a field.
         @param value  the field's text
         @param other  another control's
         @return Node
         """
         return n.column("page", [n.line("line", "", value), n.number("number", "", 1), n.text("other", other)])

      self.show(form("Ann", "1"))
      self.widget("line").setText("Bo")
      self.widget("number").lineEdit().setText("12")
      self.show(form("Ann", "2"))
      self.assertEqual((self.widget("line").text(), self.widget("number").text()), ("Bo", "12"))
      self.assertEqual(self.widget("other").text(), "2")
      self.view.commit()
      self.assertEqual([(e.id, e.value) for e in self.events], [("line", "Bo"), ("number", 12)])
      self.show(form("Ann", "3"))   # refused
      self.assertEqual((self.widget("line").text(), self.widget("number").value()), ("Ann", 1))
      self.widget("line").setText("Cy")
      self.show(form("Dee", "3"))
      self.assertEqual(self.widget("line").text(), "Dee")

   def test_controls_come_and_go(self) -> None:
      """!New controls appear in their place, others keep their widgets, gone ones are deleted.
      @return None
      """
      self.show(n.column("page", [n.text("a", "a"), n.line("b", "B", "b")]))
      a, b = self.widget("a"), self.widget("b")
      self.show(n.column("page", [n.line("b", "B", "b"), n.button("c", "c", enabled=False), n.text("a", "A")]))
      self.assertIs(self.widget("a"), a)
      self.assertIs(self.widget("b"), b)
      self.assertFalse(self.widget("c").isEnabled())
      grid = self.view.control("page").grid
      rows = {w: grid.getItemPosition(grid.indexOf(self.widget(w)))[0] for w in "abc"}
      self.assertEqual(rows, {"b": 0, "c": 1, "a": 2})
      self.show(n.column("page", [n.line("b", "", "b")], enabled=False))
      self.assertIsNone(self.view.control("a"))
      self.assertIsNone(self.view.control("b").label)
      self.assertFalse(self.widget("b").isEnabled())
      self.show(n.row("page", [n.line("b", "", "b")]))   # another kind of outermost control
      self.assertTrue(self.widget("b").isEnabled())

   def test_table_keeps_its_place(self) -> None:
      """!Rows that come leave the chosen row chosen and folded rows folded.
      @return None
      """
      def form(*keys: str) -> n.Node:
         """!A tree of two levels; the panel does not say which row is chosen.
         @param keys  the top rows
         @return Node
         """
         return n.table("t", [""], [r for k in keys for r in (n.table_row(k, [k]),
                                                              n.table_row(f"{k}/1", ["1"], depth=1))])

      self.show(form("a", "b"))
      tree = self.widget("t")
      self.assertTrue(tree.isHeaderHidden())
      tree.topLevelItem(0).setExpanded(False)
      tree.setCurrentItem(tree.topLevelItem(1))
      self.show(form("new", "a", "b"))
      self.assertEqual(tree.currentItem().text(0), "b")
      self.assertEqual([tree.topLevelItem(i).isExpanded() for i in range(3)], [True, False, True])
      self.assertEqual([(e.do, e.value) for e in self.events], [("value", "b")])


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class NativePanelTests(QtTestCase):
   """!Native panels on the editor's pages, on a copy of the map sandbox game."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!Copies the game, with the sample and the notes plugin.
      @return None
      """
      ## Temporary root.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_qt_native_panels_")), ["sandbox_map"],
                                   ("data", "reference"))
      self.addCleanup(shutil.rmtree, self.root.parent, True)
      ## The game folder.
      self.game = self.root / "sandbox_map"
      ## The project manifest.
      self.manifest = self.game / "reference" / "project.json"
      shutil.copytree(SAMPLE_PLUGIN, self.game / "plugins" / "opponents_sample")
      notes = self.game / "plugins" / "notes"
      (notes / "notes").mkdir(parents=True)
      (notes / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.notes", "version": "2027.01.01.0000", "api": 4,
         "extension": {"module": "notes.extension"}}), encoding="utf-8")
      (notes / "notes" / "__init__.py").write_text("", encoding="utf-8")
      (notes / "notes" / "extension.py").write_text(textwrap.dedent(NOTES_EXTENSION), encoding="utf-8")
      ## The notes plugin's file.
      self.notes = self.game / "notes.json"
      self.notes.write_text(json.dumps({"schema": "capsule.project/1", "name": "old"}), encoding="utf-8")
      data = json.loads(self.manifest.read_text(encoding="utf-8"))
      data["plugins"] = ["plugins/opponents_sample", "plugins/notes"]
      self.manifest.write_text(json.dumps(data, indent=1), encoding="utf-8")
      ## The battle data the game names.
      self.battle = project_core.game_files(project_core.open_project(self.manifest))["battle"]
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))
      # A dialog would wait for an answer offscreen: any warning fails the test instead.
      patcher = mock.patch.object(QtWidgets.QMessageBox, "warning",
                                  side_effect=lambda *a, **k: self.fail(f"a warning opened: {a[1:3]}"))
      patcher.start()
      self.addCleanup(patcher.stop)

   def settle(self) -> None:
      """!Runs pending events.
      @return None
      """
      for _ in range(SETTLE_ROUNDS):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def saved_reward(self, name: str) -> int:
      """!A party's reward in the saved file.
      @param name  the party
      @return reward
      """
      parties = json.loads(self.battle.read_text(encoding="utf-8"))["parties"]
      return next(p["reward"] for p in parties if p["name"] == name)

   def use_sample(self, panel: QtWidgets.QWidget) -> None:
      """!Uses the sample's panel: a choice, a typed reward, a refused one, a check box and the raise.
      @param panel  its NativeEditorPanel
      @return None
      """
      tree = panel.view.control("parties").widget
      self.assertEqual([tree.topLevelItem(i).text(0) for i in range(tree.topLevelItemCount())],
                       ["Novice Kit", "Scholar Wen", "Duo Ash & Bly"])
      wen = tree.topLevelItem(1)
      tree.setCurrentItem(wen)
      self.settle()
      self.assertEqual(panel.view.control("details").widget.title(), "Scholar Wen")
      self.assertEqual(panel.view.control("members").widget.topLevelItemCount(), 3)
      for text, expected in (("45", "45"), ("many", "45")):
         tree.editItem(wen, REWARD_COLUMN)
         panel.view.control("parties").delegate.editor.setText(text)
         panel.commit()
         self.settle()
         self.assertEqual(wen.text(REWARD_COLUMN), expected)
      wen.setCheckState(ESCAPE_COLUMN, QtCore.Qt.CheckState.Checked)
      panel.view.control("percent").widget.setValue(100)
      panel.view.control("raise").widget.click()
      self.settle()
      self.assertEqual([tree.topLevelItem(i).text(REWARD_COLUMN) for i in range(3)], ["40", "90", "50"])
      self.assertIs(tree.topLevelItem(1), wen)   # updated, not made again

   def test_sample_in_the_studio(self) -> None:
      """!On the Battle page the sample edits the page's own battle data; Undo and Save are the page's.
      @return None
      """
      from capsule_studio.ui.studio_shell import StudioWindow
      w = StudioWindow(str(self.manifest), "battle")
      self.settle()
      page = w.window_of("battle")
      panel = page.plugin_tabs.panels["opponents"]
      page.show_panel(panel)
      self.use_sample(panel)
      doc = w.workspace.find(self.battle)
      self.assertIs(panel.current_document(), doc)
      self.assertEqual(doc.undo_label(), "Raise rewards by 100 %")
      self.assertTrue(page.unsaved())
      doc.undo()
      page.changed()
      self.settle()
      tree = panel.view.control("parties").widget
      self.assertEqual(tree.topLevelItem(1).text(REWARD_COLUMN), "45")
      self.assertTrue(page.save_all())
      self.assertEqual(self.saved_reward("Scholar Wen"), 45)
      self.assertNotIn("escape", doc.data["parties"][1])
      for window in w.windows.values():
         window._confirm_discard = lambda: True
      w._confirm_all = lambda: True
      w.close()

   def test_sample_standalone(self) -> None:
      """!The battle editor alone shares its own Document with the panel; so does a window with the panel alone.
      @return None
      """
      from capsule_studio.ui.battle_shell import BattleWindow
      from capsule_studio.ui.panel_window import PanelWindow
      w = BattleWindow(None, self.battle)
      self.settle()
      self.assertIsNone(w.workspace)
      w.plugin_tabs.load_for(self.manifest)   # the battle data is outside the game's folder
      w.show_panel(w.plugin_tabs.panels["opponents"])
      self.use_sample(w.plugin_tabs.panels["opponents"])
      self.assertTrue(w.project.battle.dirty)
      w._confirm_discard = lambda: True
      w.close()
      reg = registry.Registry()
      loader.load_folders(reg, [self.game / "plugins" / "opponents_sample"])
      alone = PanelWindow(reg.panel("opponents"), reg, self.manifest)
      self.use_sample(alone.panels[0])
      self.assertTrue(alone.save())
      self.assertEqual(self.saved_reward("Scholar Wen"), 90)
      alone.close()

   def test_own_file_and_errors(self) -> None:
      """!On the Project page a panel edits its own file: Undo acts on it and the page saves it. An edit that raises
      is undone and told, and so is a form that fails, without stopping the page.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.manifest))
      self.settle()
      panel = w.plugin_tabs.panels["notes"]
      w.tabs.setCurrentWidget(panel)
      self.assertIs(panel.current_document(), w.document)
      line = panel.view.control("name").widget

      def type_name(text: str) -> None:
         """!Types a name.
         @param text  the name
         @return None
         """
         line.setText(text)
         line.editingFinished.emit()
         self.settle()

      type_name("new")
      doc = panel.native.notes()
      self.assertEqual(doc.data["name"], "new")
      self.assertIs(w.active_document(), doc)
      with mock.patch.object(QtWidgets.QMessageBox, "warning") as told:   # the Project page's way
         type_name("bad")
      self.assertIn("AttributeError: refused", told.call_args[0][2])
      self.assertEqual((doc.data["name"], line.text()), ("new", "new"))
      type_name("crash")
      self.assertEqual(line.text(), "new")
      self.assertIn("no such name", w.statusBar().currentMessage())
      line.setText("typed")   # not left yet: saving takes it over
      self.assertTrue(w.save())
      self.assertEqual(json.loads(self.notes.read_text(encoding="utf-8"))["name"], "typed")
      panel.native.broken = True
      panel.refresh()
      self.settle()
      self.assertIn("no form today", panel.view.control("failure").widget.text())
      panel.native.broken = False
      panel.refresh()
      self.settle()
      self.assertEqual(panel.view.control("name").widget.text(), "typed")
      w._confirm_discard = lambda: True
      w.close()

   def test_connector_data(self) -> None:
      """!A panel reads a connector's blocks and changes several, in two files, as one undo step; a wrong record
      changes nothing and is told; a game without a connector has no data.
      @return None
      """
      from capsule_studio.plugins.registry import PanelSpec
      from capsule_studio.ui.native_panel import NativeEditorPanel
      from capsule_studio.ui.panel_window import PanelWindow

      class Moods(n.NativePanel):
         """!Shows nothing; the test uses its host."""

         def form(self) -> n.Node:
            """!See NativePanel.form().
            @return a text
            """
            return n.text("text", "")

      spec = PanelSpec("acme.moods", "moods", "Moods", lambda host: NativeEditorPanel(host, Moods), (), None, "game")
      plain = PanelWindow(spec, registry.Registry(), self.manifest)
      self.assertIsNone(plain.panels[0].native.host.data())
      self.assertFalse(plain.panels[0].native.host.set_data(SAMPLE_ID, [("party", PARTY, {})], "Moods"))
      plain.close()
      root = Path(tempfile.mkdtemp(prefix="capsule_qt_native_data_"))
      self.addCleanup(shutil.rmtree, root, True)
      w = PanelWindow(spec, registry.Registry(), make_game(root))
      host = w.panels[0].native.host
      place = host.data().targets("map")[0].name
      changes = [("party", PARTY, {"mood": "angry"}), ("map", place, {})]
      self.assertTrue(host.set_data(SAMPLE_ID, changes, "Set moods"))
      self.assertEqual(host.data().get(SAMPLE_ID, "party", PARTY), {"mood": "angry"})
      self.assertEqual(host.data().get(SAMPLE_ID, "map", place), {})
      doc = w.panels[0].current_document()
      self.assertEqual(doc.undo_label(), "Set moods")
      self.assertEqual(len([d for d in w.documents() if d.dirty]), 2)
      self.assertFalse(host.set_data(SAMPLE_ID, [("party", PARTY, None), ("party", "nobody", {})], "Wrong"))
      self.assertEqual(host.data().get(SAMPLE_ID, "party", PARTY), {"mood": "angry"})
      doc.undo()
      self.assertEqual([host.data().get(SAMPLE_ID, a, r) for a, r in (("party", PARTY), ("map", place))], [None, None])
      w._confirm_discard = lambda: True
      w.close()


if __name__ == "__main__":
   unittest.main()
