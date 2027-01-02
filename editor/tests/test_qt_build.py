#!/usr/bin/env python3
"""!Smoke test of the Studio's build controls (ui/build_bar.py): the build type and target lists, the choices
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
      @param bar  the BuildBar, just after build() or build_and_test()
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

   def titles(self, box: QtWidgets.QComboBox) -> list[str]:
      """!What a list of the toolbar offers.
      @param box  the list
      @return the entries' texts
      """
      return [box.itemText(i) for i in range(box.count())]

   def pick(self, box: QtWidgets.QComboBox, data: str) -> None:
      """!Picks an entry as the user does.
      @param box   the list
      @param data  the entry's data
      @return None
      """
      index = box.findData(data)
      self.assertGreaterEqual(index, 0, data)
      box.setCurrentIndex(index)
      box.activated.emit(index)

   def test_all_targets_only_for_a_release_build(self) -> None:
      """!The target list offers All targets for a release build only, and comes back to it with that type.
      @return None
      """
      from capsule_studio.ui.studio_shell import StudioWindow
      w = StudioWindow(str(self.manifest))
      bar = w.build_bar
      own = game_build.host_target().target_id
      self.assertEqual(self.titles(bar.type_list), ["Build", "Release build", "Build and test"])
      self.assertEqual(self.titles(bar.target_list), [t.title for t in bar.targets])
      self.assertFalse(bar.target_choices["all"].isVisible())
      bar.choose_target("all")   # not for this build type
      self.assertEqual(bar.target_choice(), own)
      self.pick(bar.type_list, "release")
      self.assertEqual(self.titles(bar.target_list)[-1], "All targets")
      self.assertTrue(bar.target_choices["all"].isVisible())
      self.pick(bar.target_list, "all")
      for choice, debug, run, ids in (("release", False, False, None), ("build", True, False, [own]),
                                      ("test", True, True, [own])):
         self.pick(bar.type_list, choice)
         with mock.patch.object(game_build, "plans", side_effect=ValueError("planned")) as plans:
            self.assertFalse(bar.build())
            self.assertEqual(plans.call_args.args[1:], (ids, debug, run))
      self.pick(bar.type_list, "release")
      self.assertEqual(bar.target_list.currentData(), "all")
      w.close()

   def test_choices_and_build(self) -> None:
      """!The lists offer this computer's targets; choices are remembered per game; a build saves, logs and runs.
      @return None
      """
      from capsule_studio.ui.build_bar import BUILD_TYPES
      from capsule_studio.ui.studio_shell import StudioWindow
      w = StudioWindow()
      bar = w.build_bar
      self.assertFalse(bar.build_action.isEnabled())   # no game yet
      self.assertTrue(w.open_game(self.manifest))
      w.show()
      self.assertTrue(bar.build_action.isEnabled())
      self.assertEqual(bar.target_list.currentText(), game_build.host_target().title)
      self.assertIn("&Build", [a.text() for a in w.menuBar().actions()])
      self.assertEqual(w.menuBar().actions()[-1], w.help_action)
      # Choices are the game's; the menu and the lists show the same.
      bar.type_choices["release"].trigger()
      bar.target_choices["gba"].trigger()
      self.assertEqual((bar.type_list.currentData(), bar.target_list.currentData()), ("release", "gba"))
      bar.build_type, bar._picked_target = BUILD_TYPES[0], "desktop"   # as in a new window
      bar.game_changed()
      self.assertEqual((bar.build_type.type_id, bar.target_choice()), ("release", "gba"))
      self.assertTrue(bar.type_choices["release"].isChecked() and bar.target_choices["gba"].isChecked())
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
      # Build and test: the game runs after the build.
      with mock.patch.object(game_build, "plans", self.fake_plans()):
         self.assertTrue(bar.build_and_test())
         self.assertTrue(self.wait(bar))
      self.assertIn("game running", bar.log.lines())
      self.assertEqual(bar.type_list.currentData(), "test")   # the list shows what F5 started
      # A failing step stops the build.
      with mock.patch.object(game_build, "plans", self.fake_plans(fail=True)):
         self.assertTrue(bar.build())
         self.assertFalse(self.wait(bar))
      self.assertTrue(bar.log.lines()[-1].startswith("==== Failed"))
      # Emulators chosen in the menu are remembered; a Windows program runs in Wine off Windows.
      bar.set_emulator("gba", "/x/NO$GBA.EXE")
      expected = ["/x/NO$GBA.EXE"] if sys.platform == "win32" else ["wine", "/x/NO$GBA.EXE"]
      self.assertEqual(bar.emulator("gba"), expected)
      bar.set_emulator("gba", None)
      self.assertIsNone(bar.emulator("gba"))
      w.close()

   def test_a_target_of_the_game_asks_first(self) -> None:
      """!A game's own package is in the lists while that game is open; its first build asks, once for Yes.
      @return None
      """
      from capsule_studio.ui import build_bar
      from capsule_studio.ui.studio_shell import StudioWindow
      own = {k: v for k, v in targets.built_in().game("gba").data.items() if k != "docs"}
      folder = self.root / "sandbox_map" / "my_target"
      folder.mkdir()
      (folder / "target.json").write_text(json.dumps({**own, "id": "mine", "name": "Mine"}), encoding="utf-8")
      project = json.loads(self.manifest.read_text(encoding="utf-8"))
      self.manifest.write_text(json.dumps({**project, "target_packages": ["my_target"]}), encoding="utf-8")
      w = StudioWindow()
      bar = w.build_bar
      self.assertNotIn("mine", bar.target_choices)
      self.assertTrue(w.open_game(self.manifest))
      self.assertIn("mine", bar.target_choices)
      self.assertGreaterEqual(bar.target_list.findData("mine"), 0)
      self.assertIn("mine", bar.emulator_actions)
      bar.choose_target("mine")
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

   def test_missing_toolchain_builds_nothing(self) -> None:
      """!With the toolchain missing, nothing runs and the log says what is missing.
      @return None
      """
      from capsule_studio.ui.studio_shell import StudioWindow
      w = StudioWindow(str(self.manifest))
      bar = w.build_bar
      with mock.patch.object(game_build, "build_problems", return_value=["devkitARM"]):
         bar.choose_target("gba")
         self.assertFalse(bar.build())
      self.assertFalse(bar.busy())
      self.assertTrue(any("missing devkitARM" in line for line in bar.log.lines()))
      w.close()


if __name__ == "__main__":
   unittest.main()
