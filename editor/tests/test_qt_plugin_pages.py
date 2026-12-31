#!/usr/bin/env python3
"""!Plugin panels on every page of the Studio, and the documents pages share (ui/plugin_tabs.py, core.workspace):
a plugin's panels show on the Assets, Battle (its Plugins group), Project and World pages; the Battle page and the
World page edit one Document of battle.json; a plugin panel's own file counts as unsaved on its page and is saved
with it. Skipped when PySide6 is missing; uses Qt's offscreen platform.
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
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import project as project_core  # noqa: E402
from capsule_studio.core.battle import BATTLE_SCHEMA  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## Times pending events are run by settle().
SETTLE_ROUNDS = 3
## The plugin's folder in the game.
PLUGIN_FOLDER = "plugins/pages"
## The notes file the plugin's panels edit beside each page's own.
NOTES_FILE = "notes.json"
## The plugin: one panel per host; each edits notes.json (its extra document) and remembers its host.
EXTENSION = '''
   from capsule_studio.plugins import registry

   HOSTS = {"studio": registry.STUDIO, "assets": registry.SCENE_EDITOR, "battle": registry.BATTLE_EDITOR,
            "project": registry.PROJECT_SETTINGS, "audio": registry.AUDIO_EDITOR}

   def make(host):
       from pathlib import Path
       from capsule_studio.core.document import Document
       from capsule_studio.ui.panel import EditorPanel

       class Notes(EditorPanel):
           panel_id = "notes"
           title = "Notes"

           def __init__(self, host):
               super().__init__(host)
               self.notes = None

           def document_replaced(self):
               path = host.project_path()
               if path is not None:
                   self.notes = Document.open(Path(path).parent.parent / "notes.json", "capsule.project/1")

           def extra_documents(self):
               return [self.notes] if self.notes is not None else []

       return Notes(host)

   def register(ctx):
       for key, host_id in HOSTS.items():
           ctx.add_panel(f"notes-{key}", f"Notes ({key})", make, hosts=(host_id,))
   '''


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class QtPluginPagesTests(QtTestCase):
   """!The Studio on a copy of the map sandbox game, listing the plugin."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!Copies the game and writes the plugin into it.
      @return None
      """
      ## Temporary root.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_qt_plugin_pages_")), ["sandbox_map"],
                                   ("data", "reference"))
      ## The game folder.
      self.game = self.root / "sandbox_map"
      ## The project manifest.
      self.manifest = self.game / "reference" / "project.json"
      folder = self.game / PLUGIN_FOLDER
      (folder / "pages").mkdir(parents=True)
      (folder / "plugin.json").write_text(json.dumps({
         "schema": "capsule.plugin/1", "id": "acme.pages", "version": "2026.12.27.0600", "api": 3,
         "extension": {"module": "pages.extension"}}), encoding="utf-8")
      (folder / "pages" / "__init__.py").write_text("", encoding="utf-8")
      (folder / "pages" / "extension.py").write_text(textwrap.dedent(EXTENSION), encoding="utf-8")
      data = json.loads(self.manifest.read_text(encoding="utf-8"))
      data["plugins"] = [PLUGIN_FOLDER]
      self.manifest.write_text(json.dumps(data, indent=1), encoding="utf-8")
      ## The file the plugin's panels edit.
      self.notes = self.game / NOTES_FILE
      self.notes.write_text(json.dumps({"schema": "capsule.project/1", "name": "notes"}), encoding="utf-8")
      ## The battle data the game names.
      self.battle = project_core.game_files(project_core.open_project(self.manifest))["battle"]
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))
      # A dialog would wait for an answer offscreen: any warning fails the test instead.
      patcher = mock.patch.object(QtWidgets.QMessageBox, "warning",
                                  side_effect=lambda *a, **k: self.fail(f"a warning opened: {a[1:3]}"))
      patcher.start()
      self.addCleanup(patcher.stop)

   def tearDown(self) -> None:
      """!Removes the copy and the plugin's private modules.
      @return None
      """
      shutil.rmtree(self.root.parent, ignore_errors=True)
      for name in [n for n in sys.modules if "acme_pages" in n or n.startswith("_capsule_plugin_acme")]:
         del sys.modules[name]

   def settle(self) -> None:
      """!Runs pending events.
      @return None
      """
      for _ in range(SETTLE_ROUNDS):
         self.app.processEvents()
         QtCore.QCoreApplication.sendPostedEvents()

   def test_pages_host_plugin_panels_and_share_documents(self) -> None:
      """!Each page shows its plugin panel; pages share battle.json; a panel's own file is saved with its page.
      @return None
      """
      from capsule_studio.ui.studio_shell import StudioWindow
      s = StudioWindow(str(self.manifest))
      self.settle()
      assets = s.window_of("assets")
      self.assertIn("Notes (assets)", [assets.tabs.tabText(i) for i in range(assets.tabs.count())])
      project_page = s.window_of("project")
      self.assertIn("Notes (project)", [project_page.tabs.tabText(i) for i in range(project_page.tabs.count())])
      battle = s.window_of("battle")
      group = battle.group_items["plugins"]
      self.assertEqual([group.child(i).text(0) for i in range(group.childCount())], ["Notes (battle)"])
      panel = battle.panels[group.child(0).data(0, QtCore.Qt.ItemDataRole.UserRole)]
      self.assertIs(panel, battle.plugin_tabs.panels["notes-battle"])
      self.assertEqual(Path(panel.host.project_path()), self.manifest.resolve())
      world = s.window_of("world")
      self.assertIn("Notes (studio)", [world.tabs.tabText(i) for i in range(world.tabs.count())])

      # One Document of battle.json for the World page and the Battle page.
      from_world = world.project.document(self.battle, BATTLE_SCHEMA)
      self.assertIs(from_world, battle.project.battle)
      self.assertIs(s.workspace.find(self.battle), from_world)
      with from_world.edit("Rename the battle"):
         from_world.data["id"] = "renamed"
      battle._update_title()
      self.assertTrue(battle.windowTitle().split(" - ")[0].endswith(" *"))

      # A plugin panel's own file: unsaved on its page, saved with it.
      notes = panel.extra_documents()[0]
      with notes.edit("Note"):
         notes.data["name"] = "noted"
      self.assertTrue(battle.unsaved())
      self.assertTrue(battle.save_all())
      self.assertEqual(json.loads(self.notes.read_text(encoding="utf-8"))["name"], "noted")
      self.assertEqual(json.loads(self.battle.read_text(encoding="utf-8"))["id"], "renamed")
      self.assertFalse(battle.unsaved())

      # The World page counts and saves its plugin panels' files too.
      world_notes = world._ext_panels["notes-studio"].extra_documents()[0]
      with world_notes.edit("Note"):
         world_notes.data["name"] = "noted on the World page"
      self.assertTrue(world.unsaved())
      self.assertTrue(world.save_all())
      self.assertEqual(json.loads(self.notes.read_text(encoding="utf-8"))["name"], "noted on the World page")
      for w in s.windows.values():
         w._confirm_discard = lambda: True
      s._confirm_all = lambda: True
      s.close()

   def test_plugin_panel_launcher(self) -> None:
      """!A panel declares what it needs; plugin-panel --list shows it; a panel that needs a game opens in a window of
      its own (no Studio, no world) and saves its files; one that needs nothing opens without a game.
      @return None
      """
      import contextlib
      import io

      from capsule_studio.plugins import loader, registry
      from capsule_studio.ui import panel_app
      from capsule_studio.ui.panel_window import PanelWindow
      reg = loader.builtin_registry().copy()
      loader.load_game_plugins(reg, None, project_path=self.manifest)
      self.assertEqual(reg.panel("notes-project").needs, "game")   # a non-World host: the game by default
      self.assertEqual(reg.panel("notes-studio").needs, "world")
      out = io.StringIO()
      with contextlib.redirect_stdout(out):
         self.assertEqual(panel_app.main(["--list", str(self.game)]), 0)
      self.assertIn("notes-project: Notes (project) (acme.pages; needs game", out.getvalue())
      self.assertEqual(panel_app.game_of(str(self.game / "data" / "world.json")), self.manifest.resolve())

      w = PanelWindow(reg.panel("notes-project"), reg, self.manifest)
      self.settle()
      self.assertEqual(Path(w.project_path()), self.manifest.resolve())
      self.assertIs(w.document, w.workspace.find(self.manifest))
      notes = w.panels[0].extra_documents()[0]
      with notes.edit("Note"):
         notes.data["name"] = "noted alone"
      self.assertTrue(w.unsaved())
      self.assertTrue(w.save())
      self.assertEqual(json.loads(self.notes.read_text(encoding="utf-8"))["name"], "noted alone")
      w.close()
      with self.assertRaises(Exception):   # needs a game: refused without one
         PanelWindow(reg.panel("notes-project"), reg, None)
      spec = registry.PanelSpec("acme.pages", "free", "Free", lambda host: __import__(
         "capsule_studio.ui.panel", fromlist=["EditorPanel"]).EditorPanel(host), ("audio-editor",), None, "nothing")
      alone = PanelWindow(spec, reg)
      self.assertIsNone(alone.project_path())
      self.assertIsNone(alone.document)
      alone.close()

   def test_file_panel_opens_its_file(self) -> None:
      """!A panel that needs "file" names the suffixes it opens; the launcher hands it such a file and no other;
      suffixes are refused on other panels and when malformed.
      @return None
      """
      from capsule_studio.plugins import loader, registry
      from capsule_studio.ui import panel_app
      from capsule_studio.ui.panel_window import PanelWindow
      source = (
         "from capsule_studio.plugins import registry\n"
         "SUFFIXES = {SUFFIXES}\n"
         "NEEDS = {NEEDS!r}\n"
         "def make(host):\n"
         "   from capsule_studio.ui.panel import EditorPanel\n"
         "   class Records(EditorPanel):\n"
         "      def open_file(self, path):\n"
         "         self.opened = path\n"
         "         return True\n"
         "   return Records(host)\n"
         "def register(ctx):\n"
         "   ctx.add_panel('records', 'Records', make, hosts=(registry.AUDIO_EDITOR,), needs=NEEDS,\n"
         "                 suffixes=SUFFIXES)\n")

      def plugin(name: str, suffixes: tuple[str, ...], needs: str) -> Path:
         """!A plugin registering the panel.
         @param name      its folder and id suffix
         @param suffixes  what the panel opens
         @param needs     what it needs
         @return its folder
         """
         folder = self.root / "file_plugins" / name
         (folder / name).mkdir(parents=True)
         (folder / name / "__init__.py").write_text("", encoding="utf-8")
         (folder / name / "extension.py").write_text(source.format(SUFFIXES=suffixes, NEEDS=needs),
                                                     encoding="utf-8")
         (folder / "plugin.json").write_text(json.dumps({
            "schema": "capsule.plugin/1", "id": f"acme.{name}", "version": "2026.12.28.1100", "api": 3,
            "extension": {"module": f"{name}.extension"}}), encoding="utf-8")
         return folder

      import contextlib
      import io
      folder = plugin("records", (".REC",), "file")
      out = io.StringIO()
      with contextlib.redirect_stdout(out):   # --plugin: a plugin no game lists
         self.assertEqual(panel_app.main(["--list", "--plugin", str(folder)]), 0)
      self.assertIn("records: Records (acme.records; needs file; opens .rec", out.getvalue())
      reg = registry.Registry()
      self.assertEqual(loader.load_folders(reg, [folder]), ["acme.records"], reg.errors)
      spec = reg.panel("records")
      self.assertEqual(spec.suffixes, (".rec",))
      for name, suffixes, needs in (("other", (".x",), "nothing"), ("bad", ("rec",), "file")):
         refused = registry.Registry()
         self.assertEqual(loader.load_folders(refused, [plugin(name, suffixes, needs)]), [])
         self.assertIn("suffix", refused.errors[0][1])
      record = self.root / "one.rec"
      record.write_bytes(b"\0")
      w = PanelWindow(spec, reg)
      self.assertIsNone(panel_app.hand_file(w, spec, str(self.notes)))   # not its suffix
      self.assertIsNone(panel_app.hand_file(w, spec, None))
      self.assertTrue(panel_app.hand_file(w, spec, str(record)))
      self.assertEqual(w.panels[0].opened, record.resolve())
      # the panel's current document (the file it opened itself) is one the window saves
      from capsule_studio.core.document import Document
      own = Document({"schema": "capsule.bestiary/1", "entries": []}, self.root / "own.json", "capsule.bestiary/1")
      # past EditorPanel's attribute guard (a test stand-in for the panel's own method)
      QtWidgets.QWidget.__setattr__(w.panels[0], "current_document", lambda: own)
      self.assertIn(own, w.documents())
      w.close()

   def test_standalone_page_finds_its_game(self) -> None:
      """!A standalone tool (no Studio, no workspace) finds the game its file belongs to and shows its plugins.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.manifest))
      self.settle()
      self.assertIsNone(w.workspace)
      self.assertIn("Notes (project)", [w.tabs.tabText(i) for i in range(w.tabs.count())])
      w._confirm_discard = lambda: True
      w.close()


if __name__ == "__main__":
   unittest.main()
