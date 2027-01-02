#!/usr/bin/env python3
"""!Smoke test of the Studio's Build and Build and Debug buttons (ui/build_bar.py): their drop-downs, the choices
remembered per game, saving every page first, and a build whose steps run through QProcess into the Build log.
The steps are small Python programs (no CMake). Skipped when PySide6 is missing; uses Qt's offscreen platform.
"""
from __future__ import annotations

import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from typing import TYPE_CHECKING
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import game_build, targets  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

if TYPE_CHECKING:
   from capsule_studio.ui.build_bar import BuildBar

## How long wait() lets a test build run before it calls it hung, milliseconds. The steps take a fraction of a second;
## the limit is far beyond what a busy machine makes of that, so only a build that never ends reaches it.
BUILD_HANG_MS = 300000
## Milliseconds in a second.
MS_PER_SECOND = 1000
## Lines of the Build log a hang's report shows.
HANG_LOG_LINES = 20


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class QtBuildTests(QtTestCase):
   """!The Studio on a copy of the map sandbox game."""

   @classmethod
   def setUpClass(cls) -> None:
      """!One QApplication for the tests.
      @return None
      """
      cls.app = QtWidgets.QApplication.instance() or QtWidgets.QApplication([])

   def setUp(self) -> None:
      """!Copies the game; settings go to the temporary folder.
      @return None
      """
      ## Temporary apps folder.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_qt_build_")), ["sandbox_map"],
                                   ("data", "reference"))
      ## The game's project manifest.
      self.manifest = self.root / "sandbox_map" / "reference" / "project.json"
      QtCore.QSettings.setPath(QtCore.QSettings.Format.NativeFormat, QtCore.QSettings.Scope.UserScope,
                               str(self.root / "settings"))

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.root.parent, ignore_errors=True)

   def fake_plans(self, fail: bool = False) -> object:
      """!A stand-in for game_build.plans: one plan whose steps print and whose run step prints.
      @param fail  True to make the build step fail
      @return the function
      """
      out = self.root / "out"
      out.mkdir(exist_ok=True)

      def plans(path: Path, ids: list[str] | None, debug: bool = False, run: bool = False,
                command: list[str] | None = None) -> list[game_build.BuildPlan]:
         """!The fake plans.
         @return plans
         """
         t = game_build.target(ids[0] if ids else "desktop")
         (out / ("capsule_demo" + t.suffixes[0])).write_text("", encoding="utf-8")
         code = "raise SystemExit(2)" if fail else "print('compiled ok')"
         steps = [game_build.Step("Configuring", [sys.executable, "-c", "print('configured', end='')"], out),
                  game_build.Step("Building", [sys.executable, "-c", code], out)]
         plan = game_build.BuildPlan(t, t.preset(debug), Path(path), "demo", out, steps, [])
         if run:
            game_build.set_starter(plan, game_build.starter(t, [sys.executable, "-c", "print('game running')"]))
         return [plan]
      return plans

   def wait(self, bar: BuildBar) -> bool:
      """!Waits until the build finishes; fails the test, saying what the build was doing, when it hangs.
      @param bar  the BuildBar, just after build() or build_and_debug()
      @return whether the build succeeded
      """
      result: list[bool] = []
      loop = QtCore.QEventLoop()
      finished = bar.finished.connect(lambda ok: (result.append(ok), loop.quit()))
      watchdog = QtCore.QTimer()
      watchdog.setSingleShot(True)
      watchdog.timeout.connect(loop.quit)
      watchdog.start(BUILD_HANG_MS)
      if bar.busy():
         loop.exec()
      watchdog.stop()
      bar.finished.disconnect(finished)
      if not result:   # never taken for a build that failed
         report = self.hang_report(bar)
         bar.stop()   # the window goes with the test; its program must not outlive it
         self.fail(report)
      return result[0]

   def hang_report(self, bar: BuildBar) -> str:
      """!What a build that did not finish was doing.
      @param bar  the BuildBar
      @return the running step's program and state, and the end of the Build log
      """
      log = "\n".join(bar.log.lines()[-HANG_LOG_LINES:])   # before the question below, which moves the build on
      proc = bar.process
      if proc is None:
         doing = "no program runs, and the build did not say it finished"
      else:
         command = " ".join([proc.program(), *proc.arguments()])
         doing = f"{command!r} (process {proc.processId()}) is {proc.state().name}"
         # Asks the system, not the event loop: tells a program that hangs from an event loop too busy to see it end.
         if proc.waitForFinished(0):
            doing += f", but had ended with exit status {proc.exitCode()}: the event loop did not handle it in time"
      return f"the build did not finish within {BUILD_HANG_MS // MS_PER_SECOND} s: {doing}. Build log:\n{log}"

   def test_buttons_choices_and_build(self) -> None:
      """!Drop-downs list this computer's targets; choices are remembered per game; a build saves, logs and runs.
      @return None
      """
      from capsule_studio.ui.studio_shell import StudioWindow
      w = StudioWindow()
      bar = w.build_bar
      self.assertFalse(bar.build_action.isEnabled())   # no game yet
      self.assertTrue(w.open_game(self.manifest))
      w.show()
      self.assertTrue(bar.build_action.isEnabled())
      titles = [a.text() for a in bar.build_menu.actions() if a.isCheckable()]
      self.assertEqual(titles[0], game_build.host_target().title)
      self.assertIn("All targets", titles)
      self.assertNotIn("All targets", [a.text() for a in bar.debug_menu.actions()])
      self.assertEqual(bar.build_button.popupMode(), QtWidgets.QToolButton.ToolButtonPopupMode.MenuButtonPopup)
      self.assertIn("&Build", [a.text() for a in w.menuBar().actions()])
      self.assertEqual(w.menuBar().actions()[-1], w.help_action)
      # Choices are the game's.
      bar.build_choices["gba"].trigger()
      bar.debug_choices["gba"].trigger()
      bar.debug_preset_action.setChecked(True)
      bar.choose(game_build.host_target().target_id, True)
      bar.choose("gba", True)
      bar.build_choice = bar.debug_choice = "desktop"
      bar.game_changed()
      self.assertEqual((bar.build_choice, bar.debug_choice, bar.build_debug), ("gba", "gba", True))
      # Every page with changes is saved first; a page that cannot be saved stops the build.
      with mock.patch.object(w, "save_all_pages", return_value=False) as save:
         self.assertFalse(bar.build())
         save.assert_called_once()
      # Build: the steps' output in the log.
      with mock.patch.object(game_build, "plans", self.fake_plans()):
         self.assertTrue(bar.build())
         self.assertFalse(bar.build_action.isEnabled())   # while it builds
         self.assertTrue(self.wait(bar))
      lines = bar.log.lines()
      self.assertIn("configured", lines)
      self.assertIn("compiled ok", lines)
      self.assertEqual(lines[-1], "==== Done")
      self.assertTrue(bar.build_action.isEnabled())
      # Build and Debug: the game runs after the build.
      with mock.patch.object(game_build, "plans", self.fake_plans()):
         self.assertTrue(bar.build_and_debug())
         self.assertTrue(self.wait(bar))
      self.assertIn("game running", bar.log.lines())
      # A failing step stops the build.
      with mock.patch.object(game_build, "plans", self.fake_plans(fail=True)):
         self.assertTrue(bar.build())
         self.assertFalse(self.wait(bar))
      self.assertTrue(bar.log.lines()[-1].startswith("==== Failed"))
      # Emulators chosen in the drop-down are remembered; a Windows program runs in Wine off Windows.
      bar.set_emulator("gba", "/x/NO$GBA.EXE")
      expected = ["/x/NO$GBA.EXE"] if sys.platform == "win32" else ["wine", "/x/NO$GBA.EXE"]
      self.assertEqual(bar.emulator("gba"), expected)
      bar.set_emulator("gba", None)
      self.assertIsNone(bar.emulator("gba"))
      w.close()

   def test_a_target_of_the_game_asks_first(self) -> None:
      """!A game's own package is in the drop-downs while that game is open; its first build asks, once for Yes.
      @return None
      """
      from capsule_studio.ui import build_bar
      from capsule_studio.ui.studio_shell import StudioWindow
      own = {k: v for k, v in targets.installed().game("gba").data.items() if k != "docs"}
      folder = self.root / "sandbox_map" / "my_target"
      folder.mkdir()
      (folder / "target.json").write_text(json.dumps({**own, "id": "mine", "name": "Mine"}), encoding="utf-8")
      project = json.loads(self.manifest.read_text(encoding="utf-8"))
      self.manifest.write_text(json.dumps({**project, "target_packages": ["my_target"]}), encoding="utf-8")
      w = StudioWindow()
      bar = w.build_bar
      self.assertNotIn("mine", bar.build_choices)
      self.assertTrue(w.open_game(self.manifest))
      self.assertIn("mine", bar.build_choices)
      self.assertIn("mine", bar.emulator_actions)
      bar.choose("mine", True)
      yes, no = QtWidgets.QMessageBox.StandardButton.Yes, QtWidgets.QMessageBox.StandardButton.No
      with mock.patch.object(game_build, "plans", side_effect=ValueError("planned")) as plans:
         with mock.patch.object(build_bar, "ask", return_value=no) as ask:
            self.assertFalse(bar.build())
            self.assertIn(str(folder.resolve()), ask.call_args.args[2])
         plans.assert_not_called()
         with mock.patch.object(build_bar, "ask", return_value=yes) as ask:
            bar.build()
            bar.build()
            ask.assert_called_once()
         self.assertEqual(plans.call_count, 2)
      w.close()

   def test_importing_a_target(self) -> None:
      """!The Build menu's import adds a target to the drop-downs at once; its first build asks, and so does the first
      one after it was replaced.
      @return None
      """
      from capsule_studio.ui import build_bar
      from capsule_studio.ui.studio_shell import StudioWindow
      own = {k: v for k, v in targets.installed().game("gba").data.items() if k != "docs"}
      source = self.root / "target.json"
      source.write_text(json.dumps({**own, "id": "mine", "name": "Mine"}), encoding="utf-8")
      yes, no = QtWidgets.QMessageBox.StandardButton.Yes, QtWidgets.QMessageBox.StandardButton.No
      self.addCleanup(targets.refresh)
      with mock.patch.dict(os.environ, {"CAPSULE_TARGETS": str(self.root.parent / "own")}):
         targets.refresh()
         w = StudioWindow()
         bar = w.build_bar
         self.assertTrue(w.open_game(self.manifest))
         self.assertIs(bar.menu.actions()[-1], bar.import_action)
         with mock.patch.object(QtWidgets.QFileDialog, "getOpenFileName", return_value=(str(source), "")):
            bar.import_action.trigger()
         self.assertIn("mine", bar.build_choices)
         bar.choose("mine", True)
         with mock.patch.object(game_build, "plans", side_effect=ValueError("planned")), \
               mock.patch.object(build_bar, "ask", return_value=yes) as ask:
            bar.build()
            bar.build()
            ask.assert_called_once()
            self.assertEqual(ask.call_args.args[1], build_bar.IMPORTED_PACKAGE)
            self.assertTrue(bar.import_target(source))
            bar.build()
            self.assertEqual(ask.call_count, 3)   # replace it? and use it?
         with mock.patch.object(build_bar, "ask", return_value=no):
            self.assertFalse(bar.import_target(source))
         source.write_text("{", encoding="utf-8")
         self.assertFalse(bar.import_target(source))
         w.close()

   def test_missing_toolchain_builds_nothing(self) -> None:
      """!With the toolchain missing, nothing runs and the log says what is missing.
      @return None
      """
      from capsule_studio.ui.studio_shell import StudioWindow
      w = StudioWindow(str(self.manifest))
      bar = w.build_bar
      with mock.patch.object(game_build, "build_problems", return_value=["devkitARM"]):
         bar.choose("gba", True)
         self.assertFalse(bar.build())
      self.assertFalse(bar.busy())
      self.assertTrue(any("missing devkitARM" in line for line in bar.log.lines()))
      w.close()


if __name__ == "__main__":
   unittest.main()
