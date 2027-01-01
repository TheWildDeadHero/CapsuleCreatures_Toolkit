#!/usr/bin/env python3
"""!D-36 §3.2 F1: the project settings window's Field frame panel (ui/editors/field_frame.py), offscreen, on
test_field_profile's sample project: the engine's default shown read only, "Give the game its own profile", adding a
hook and a stage, a refused profile's check, undo, and saving with the window. F2: the Fade and Warp pages through
their widgets (a stepped fade, a door choice, hook lists, covered frames with a hook, the game's load, a slow
fade-in), a refused edit, undo and save. F3: the Steps page (the step events, the no-step kinds, the scripts'
hooks), F2c's field_runs box. A shot of the window goes to
$CAPSULE_SHOTS when it is set. Skipped when PySide6 is missing or the engine has no field profile."""
from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))   # test_field_profile, a sibling
os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")

try:
   from PySide6 import QtCore, QtWidgets
except ImportError:   # the headless toolkit (core only)
   QtWidgets = None

from capsule_studio.core import field_profile as fp  # noqa: E402
from qt_test_case import QtTestCase  # noqa: E402
import test_field_profile as sample  # noqa: E402   (a module, so its tests are not collected here again)

## Where the screenshots go when CAPSULE_SHOTS names a folder.
SHOTS_ENV = "CAPSULE_SHOTS"
## Times the event loop runs to settle.
SETTLE_ROUNDS = 3
## The window's size.
WINDOW_SIZE = (1000, 720)


@unittest.skipIf(QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
@unittest.skipIf(sample.have_compiler() is not None, f"{sample.have_compiler()}")
class FieldFramePanelTests(QtTestCase):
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

   @unittest.skipIf(sample.have_fade() is not None, f"{sample.have_fade()}")
   def test_fade_and_warp_pages(self) -> None:
      """!D-36 §3.2 F2: the Fade and Warp pages edit the game's profile through their widgets; undo; save.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.sample.project_file))
      w.resize(*WINDOW_SIZE)
      w.show()
      self.settle()
      panel = {p.panel_id: p for p in w.panels}["field_frame"]
      w.tabs.setCurrentWidget(panel)
      self.assertFalse(panel.fade_style.isEnabled())   # the default is read only
      self.assertTrue(panel.create())
      panel.pages.setCurrentIndex(1)   # Fade
      self.settle()

      # the fade: stepped, its step and a switch through the widgets
      stepped = panel.fade_style.findData("stepped")
      panel.fade_style.setCurrentIndex(stepped)
      panel.fade_style.activated.emit(stepped)
      self.settle()
      self.assertEqual(fp.fade(panel.profile_doc.data), {"style": "stepped", "delta": fp.NEW_STEP_DELTA})
      self.assertFalse(panel.fade_frames.isEnabled())   # a linear fade's
      self.assertTrue(panel.fade_delta.isEnabled())
      panel.fade_delta.setValue(4)
      panel.fade_delta.editingFinished.emit()
      panel.fade_flags["alternate"].click()
      self.settle()
      self.assertEqual(fp.fade(panel.profile_doc.data), {"style": "stepped", "delta": 4, "alternate": True})
      self.assertIn("accepts", panel.check_label.text())

      # the warp: a choice, a hook list, covered frames with a hook, the game's load, a slow fade-in
      panel.pages.setCurrentIndex(2)   # Warp
      self.settle()
      walk_up = panel.warp_choices["door_enter"].findData("walk_up")
      panel.warp_choices["door_enter"].setCurrentIndex(walk_up)
      panel.warp_choices["door_enter"].activated.emit(walk_up)
      panel.warp_lists["leave"].setText("stop_music, save_position")
      panel.warp_lists["leave"].editingFinished.emit()
      panel.load_frames.setValue(2)
      panel.load_frames.editingFinished.emit()
      self.settle()
      self.assertEqual(panel.frame_hooks.rowCount(), 2)
      panel.frame_hooks.item(1, 0).setText("load_music")   # cellChanged: frame 2
      panel.warp_hooks["arrive_with"].setText("load_destination")
      panel.warp_hooks["arrive_with"].editingFinished.emit()
      panel.fade_in_when.setText("in_weather")
      panel.fade_in_step.setValue(3)
      panel.fade_in_when.editingFinished.emit()
      self.settle()
      self.assertEqual(fp.warp(panel.profile_doc.data), {
         "door_enter": "walk_up", "leave": ["hook:stop_music", "hook:save_position"], "load_frames": 2,
         "on_load_frame": {"2": "hook:load_music"}, "arrive_with": "hook:load_destination",
         "fade_in": {"when": "hook_if:in_weather", "step": 3}})
      self.assertEqual(panel.warp_lists["leave"].text(), "stop_music, save_position")
      self.assertIn("accepts", panel.check_label.text())

      # a refused edit (fewer covered frames than the hook's) changes nothing; undo takes the last edit back
      with mock.patch.object(QtWidgets.QMessageBox, "warning") as warning:   # the window's refusal message
         panel.load_frames.setValue(1)
         panel.load_frames.editingFinished.emit()
         self.settle()
      self.assertIn("has a hook", str(warning.call_args))
      self.assertEqual(panel.load_frames.value(), 2)
      w.undo_action.trigger()
      self.settle()
      self.assertNotIn("fade_in", fp.warp(panel.profile_doc.data))
      self.assertEqual(panel.fade_in_when.text(), "")

      folder = os.environ.get(SHOTS_ENV)
      if folder:
         w.grab().save(str(Path(folder) / "field_frame_warp.png"))
      w.save()
      saved = json.loads((self.sample.project_file.parent / "field.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["fade"], {"style": "stepped", "delta": 4, "alternate": True})
      self.assertEqual(saved["warp"]["on_load_frame"], {"2": "hook:load_music"})
      self.assertIsNone(fp.check(saved))
      w.close()

   @unittest.skipIf(sample.have_steps() is not None, f"{sample.have_steps()}")
   def test_steps_page(self) -> None:
      """!D-36 §3.2 F3: the Steps page edits the step events and the scripts' hooks through its widgets; F2c's
      field_runs box on the Warp page; undo; save.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.sample.project_file))
      w.resize(*WINDOW_SIZE)
      w.show()
      self.settle()
      panel = {p.panel_id: p for p in w.panels}["field_frame"]
      w.tabs.setCurrentWidget(panel)
      self.assertTrue(panel.create())
      panel.pages.setCurrentIndex(3)   # Steps
      self.settle()
      self.assertEqual(panel.step_list.count(), 3)   # the default: event, expiry, trigger

      # an on_step item with its hook, the event the game's, a move, the no-step kinds
      panel.step_choice.setCurrentIndex(panel.step_choice.findData("on_step"))
      panel.step_hook.setText("took_step")
      self.assertTrue(panel.add_step())
      self.assertTrue(panel.add_step("event", "request"))
      self.assertTrue(panel.add_step("spotter"))
      self.settle()
      self.assertEqual(panel.step_list.currentRow(), 4)
      self.assertTrue(panel.move_step(-1))
      self.assertTrue(panel.move_step(-1))
      self.settle()
      self.assertEqual([panel.step_list.item(i).text() for i in range(panel.step_list.count())],
                       ["event: request", "expiry", "spotter", "trigger", "on_step: took_step"])
      panel.no_step_boxes["slide"].click()
      panel.no_step_boxes["push"].click()
      self.settle()
      self.assertEqual(fp.no_step_on(panel.profile_doc.data), ["slide", "push"])

      # the scripts' hooks and the spotters' sight
      panel.script_hooks["start"].setText("script_start")
      panel.script_hooks["start"].editingFinished.emit()
      panel.spotters_stop.click()
      self.settle()
      self.assertEqual(fp.scripts(panel.profile_doc.data),
                       {"start": "script_start", "end": None, "stop": None, "release": None,
                        "spotters_stop": True})
      self.assertIn("accepts", panel.check_label.text())

      # the field's event cannot be removed (it is taken once): refused, nothing changes
      panel.step_list.setCurrentRow(0)
      with mock.patch.object(QtWidgets.QMessageBox, "warning") as warning:
         self.assertFalse(panel.remove_step())
         self.settle()
      self.assertIn("exactly once", str(warning.call_args))

      # F2c: the field runs under the warp
      if sample.engine_has_field_runs():
         panel.pages.setCurrentIndex(2)
         self.settle()
         panel.field_runs.click()
         self.settle()
         self.assertTrue(fp.warp(panel.profile_doc.data).get("field_runs"))
         w.undo_action.trigger()
         self.settle()
         self.assertNotIn("field_runs", fp.warp(panel.profile_doc.data))
      folder = os.environ.get(SHOTS_ENV)
      panel.pages.setCurrentIndex(3)
      self.settle()
      if folder:
         w.grab().save(str(Path(folder) / "field_frame_steps.png"))
      w.save()
      saved = json.loads((self.sample.project_file.parent / "field.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["step_events"]["order"][0], {"event": "hook_event:request"})
      self.assertIsNone(fp.check(saved))
      w.close()

   @unittest.skipIf(sample.have_parts() is not None, f"{sample.have_parts()}")
   def test_parts_and_intent(self) -> None:
      """!D-36 §3.2 F4a: a part made, edited and run from the frame through the Frame page's widgets; the intent
      hook; the scripts' stop condition on the Steps page; undo; a refused removal; save.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.sample.project_file))
      w.resize(*WINDOW_SIZE)
      w.show()
      self.settle()
      panel = {p.panel_id: p for p in w.panels}["field_frame"]
      w.tabs.setCurrentWidget(panel)
      self.assertTrue(panel.create())
      self.settle()

      # a part: made, chosen, filled with a stage and a hook
      panel.part_name.setText("walk")
      self.assertTrue(panel.add_part())
      self.settle()
      self.assertEqual(panel.editing_part(), "walk")
      self.assertEqual(panel.tree.headerItem().text(0), "Part walk")
      panel.stage_choice.setCurrentText("field")
      self.assertTrue(panel.add_item(panel.stage_choice.currentText()))
      panel.hook_name.setText("tick")
      self.assertTrue(panel.add_hook())
      self.settle()
      self.assertEqual(panel.profile_doc.data["parts"]["walk"], ["field", "hook:tick"])
      self.assertTrue(panel.move(fp.UP))
      self.settle()
      self.assertEqual(panel.profile_doc.data["parts"]["walk"], ["hook:tick", "field"])

      # the frame runs it; the part cannot go while it does
      panel.list_choice.setCurrentIndex(0)
      self.settle()
      self.assertIsNone(panel.editing_part())
      panel.part_choice.setCurrentText("walk")
      self.assertTrue(panel.add_part_item())
      self.settle()
      self.assertEqual(panel.profile_doc.data["frame"][-1], "part:walk")
      panel.list_choice.setCurrentIndex(panel.list_choice.findData("walk"))
      self.settle()
      with mock.patch.object(QtWidgets.QMessageBox, "warning") as warning:
         self.assertFalse(panel.remove_part())
         self.settle()
      self.assertIn("runs the part", str(warning.call_args))

      # the intent hook and the scripts' stop
      panel.intent_line.setText("read_keys")
      panel.intent_line.editingFinished.emit()
      panel.pages.setCurrentIndex(3)
      self.settle()
      panel.script_hooks["stop"].setText("native_stop")
      panel.script_hooks["stop"].editingFinished.emit()
      self.settle()
      self.assertEqual(fp.intent(panel.profile_doc.data), "read_keys")
      self.assertEqual(fp.scripts(panel.profile_doc.data)["stop"], "native_stop")
      self.assertIn("accepts", panel.check_label.text())
      w.undo_action.trigger()
      self.settle()
      self.assertIsNone(fp.scripts(panel.profile_doc.data)["stop"])
      folder = os.environ.get(SHOTS_ENV)
      panel.pages.setCurrentIndex(0)
      self.settle()
      if folder:
         w.grab().save(str(Path(folder) / "field_frame_parts.png"))
      w.save()
      saved = json.loads((self.sample.project_file.parent / "field.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["parts"], {"walk": ["hook:tick", "field"]})
      self.assertEqual(saved["intent"], "hook_intent:read_keys")
      self.assertIsNone(fp.check(saved))
      w.close()


   @unittest.skipIf(sample.have_warp_starting() is not None, f"{sample.have_warp_starting()}")
   def test_warp_starting(self) -> None:
      """!D-36 §3.2 F4b: the Warp page's starting hook line; undo; save.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.sample.project_file))
      w.resize(*WINDOW_SIZE)
      w.show()
      self.settle()
      panel = {p.panel_id: p for p in w.panels}["field_frame"]
      w.tabs.setCurrentWidget(panel)
      self.assertFalse(panel.warp_starting.isEnabled())   # the engine's default: read only
      self.assertTrue(panel.create())
      panel.pages.setCurrentIndex(2)   # Warp
      self.settle()
      self.assertTrue(panel.warp_starting.isEnabled())
      panel.warp_starting.setText("warp_starting")
      panel.warp_starting.editingFinished.emit()
      self.settle()
      self.assertEqual(fp.warp_starting(panel.profile_doc.data), "warp_starting")
      self.assertIn("accepts", panel.check_label.text())
      w.undo_action.trigger()
      self.settle()
      self.assertIsNone(fp.warp_starting(panel.profile_doc.data))
      self.assertEqual(panel.warp_starting.text(), "")
      w.redo_action.trigger()
      self.settle()
      folder = os.environ.get(SHOTS_ENV)
      if folder:
         w.grab().save(str(Path(folder) / "field_frame_warp_starting.png"))
      w.save()
      saved = json.loads((self.sample.project_file.parent / "field.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["warp"], {"starting": "hook_warp:warp_starting"})
      w.close()


   @unittest.skipIf(sample.have_cell_hooks() is not None, f"{sample.have_cell_hooks()}")
   def test_cell_hooks(self) -> None:
      """!D-36 §3.2 F4c: the Steps page's release and map edits' hook lines; undo; save.
      @return None
      """
      from capsule_studio.ui.project_shell import ProjectWindow
      w = ProjectWindow(str(self.sample.project_file))
      w.resize(*WINDOW_SIZE)
      w.show()
      self.settle()
      panel = {p.panel_id: p for p in w.panels}["field_frame"]
      w.tabs.setCurrentWidget(panel)
      self.assertTrue(panel.create())
      panel.pages.setCurrentIndex(3)   # Steps
      self.settle()
      panel.script_hooks[fp.SCRIPT_RELEASE].setText("close_box")
      panel.script_hooks[fp.SCRIPT_RELEASE].editingFinished.emit()
      panel.cell_hooks[fp.CELL_METATILE].setText("game_tile")
      panel.cell_hooks[fp.CELL_METATILE].editingFinished.emit()
      panel.cell_hooks[fp.CELL_MOVEMENT].setText("game_move")
      panel.cell_hooks[fp.CELL_MOVEMENT].editingFinished.emit()
      self.settle()
      self.assertEqual(fp.scripts(panel.profile_doc.data)[fp.SCRIPT_RELEASE], "close_box")
      self.assertEqual(fp.cell_hooks(panel.profile_doc.data), {"metatile": "game_tile", "movement": "game_move"})
      self.assertIn("accepts", panel.check_label.text())
      w.undo_action.trigger()
      self.settle()
      self.assertIsNone(fp.cell_hooks(panel.profile_doc.data)[fp.CELL_MOVEMENT])
      self.assertEqual(panel.cell_hooks[fp.CELL_MOVEMENT].text(), "")
      folder = os.environ.get(SHOTS_ENV)
      if folder:
         w.grab().save(str(Path(folder) / "field_frame_cell_hooks.png"))
      w.save()
      saved = json.loads((self.sample.project_file.parent / "field.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["field_cells"], {"metatile": "hook_metatile:game_tile"})
      self.assertEqual(saved["scripts"]["release"], "hook:close_box")
      w.close()


if __name__ == "__main__":
   unittest.main()
