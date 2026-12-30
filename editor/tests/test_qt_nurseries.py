#!/usr/bin/env python3
"""!Smoke test of the pages with several nurseries: Structure > Nursery (a second nursery, its name, its own fee, the
order, the removal), Structure > Combination (inputs from the boxes) and the Test save page (a record in the second
nursery), all through the widgets. Skipped when PySide6 is missing; uses Qt's offscreen platform. CAPSULE_SHOTS=FOLDER
saves pictures of the pages there.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_qt_nursery as pages  # noqa: E402
from capsule_studio.core import inventory  # noqa: E402
from capsule_studio.core.structure import combination, nursery  # noqa: E402
from test_combination import ALTAR  # noqa: E402
from test_nursery import SAVE, SPROUTLE  # noqa: E402

## The second nursery, and its own fee.
FARM, FEE = "farm", "100 * levels_gained + 50"


@unittest.skipIf(pages.QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class NurseriesPageTests(pages.NurseryPageTests):
   """!The pages with two nurseries (on the page tests' own window)."""

   ## The page tests themselves run in test_qt_nursery.
   test_nursery_page = test_species_and_test_save = None

   def test_two_nurseries(self) -> None:
      """!Adds a farm with its own fee, puts it first, leaves a record there in a test save, removes it.
      @return None
      """
      from capsule_studio.ui.editors.content.test_save import EMPTY_SLOT, TestSavePanel
      from capsule_studio.ui.editors.structure.combination import CombinationPanel
      from capsule_studio.ui.editors.structure.nursery import NurseryPanel
      w, panel = self.window([NurseryPanel, CombinationPanel, TestSavePanel], "nursery")
      p = w.project

      def write(edit: object, text: str) -> None:
         """!Types into a field and leaves it, as the user does.
         @param edit  the line edit
         @param text  the text
         @return None
         """
         edit.setText(text)
         edit.setModified(True)
         edit.editingFinished.emit()
         self.settle()
      self.assertEqual(panel.shown(), "nursery")
      panel.add_button.click()
      self.settle()
      self.assertEqual((panel.shown(), panel.which.count()), ("nursery_2", 2))
      write(panel.name, FARM)
      self.assertEqual((panel.shown(), nursery.nursery_names(p.structure)), (FARM, ["nursery", FARM]))
      fee = panel.values["fee"]
      self.assertFalse(fee.isEnabled())
      panel.fee.click()
      self.settle()
      self.assertTrue(fee.isEnabled())
      write(fee, FEE)
      self.assertEqual(nursery.nursery(p.structure, FARM)["fee"], {"value": FEE})
      self.assertIn("1 levels gained: 150", panel.fee_info.text())
      write(fee, "100 *")   # what the engine refuses leaves the page as the data is
      self.assertEqual(fee.text(), FEE)
      self.shot(w, "studio_nurseries")
      panel.up_button.click()
      self.settle()
      self.assertEqual((panel.shown(), nursery.nursery_names(p.structure)), (FARM, [FARM, "nursery"]))
      self.assertFalse(panel.up_button.isEnabled())
      altar = w.show_panel("combination")
      altar.list.setCurrentRow(altar.names().index(ALTAR))
      self.settle()
      altar.from_boxes.click()
      self.settle()
      self.assertTrue(combination.from_boxes(combination.method(p.structure, ALTAR)))
      self.shot(w, "studio_combination_from_boxes")
      saves = w.show_panel("test_save")
      self.settle()
      self.assertTrue(saves.new_save(SAVE))
      saves.home.setCurrentText("nursery")
      saves.home.activated.emit(1)
      saves.held.selectRow(1)
      saves.held_species.setCurrentText(SPROUTLE)
      self.assertTrue(saves.leave_selected())
      self.assertEqual(saves.held.item(1, 1).text(), SPROUTLE)
      saves.home.setCurrentText(FARM)
      saves.home.activated.emit(0)
      self.assertEqual(saves.held.item(1, 1).text(), EMPTY_SLOT)
      save = inventory.open_testsave(p, SAVE)
      self.assertEqual(len(nursery.held_of(save, p.battle, "nursery")), 1)
      self.shot(w, "studio_test_save_nurseries")
      panel = w.show_panel("nursery")
      self.settle()
      panel.remove_button.click()
      self.settle()
      self.assertEqual((panel.shown(), nursery.nursery_names(p.structure)), ("nursery", ["nursery"]))
      self.assertIsNone(p.error_now())


if __name__ == "__main__":
   unittest.main()
