#!/usr/bin/env python3
"""!Smoke test of the combination page's several results: the Results chooser, a rule's Weight, the pick of every
member and the preview that lists the results, all through the widgets of Structure > Combination. Skipped when PySide6
is missing; uses Qt's offscreen platform. CAPSULE_SHOTS=FOLDER saves pictures of the page there.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_qt_combination as pages  # noqa: E402
from capsule_studio.core.structure import combination  # noqa: E402
from test_combination import ALTAR, BREEZLE, FIT_LEVEL, GLIMMET, TIDEPUP  # noqa: E402

## The weight stated for the altar's second rule.
WEIGHT = 3


@unittest.skipIf(pages.QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class ResultPageTests(pages.CombinationPageTests):
   """!The Rules tab's chooser and weight and the preview's list (on the page tests' own window)."""

   ## The page tests themselves run in test_qt_combination.
   test_combination_page = test_move_source_from = test_species_parts = None

   def test_results_page(self) -> None:
      """!The altar offers its matches to the player, then to a draw by weight; the first match is refused meanwhile.
      @return None
      """
      w, panel = self.window("combination")
      p = w.project

      def choose(box: object, text: str) -> None:
         """!Picks a choice as the user does.
         @param box   the combo box
         @param text  the choice
         @return None
         """
         box.setCurrentText(text)
         box.activated.emit(box.currentIndex())
         self.settle()

      def altar() -> dict[str, object]:
         """!The altar.
         @return the live dict
         """
         return combination.method(p.structure, ALTAR)

      def choices(box: object) -> list[str]:
         """!A combo box's choices.
         @param box  the combo box
         @return texts
         """
         return [box.itemText(i) for i in range(box.count())]
      panel.tabs.setCurrentIndex(pages.TABS.index("Rules"))
      self.assertEqual(choices(panel.result_chooser), combination.result_choosers())
      self.assertFalse(panel.rule_weight.isEnabled())
      self.assertNotIn("every", choices(panel.pick_choose))
      choose(panel.result_chooser, "player")
      self.assertEqual(altar()["result_chooser"], "player")
      self.assertTrue(panel.rule_weight.isEnabled())
      choose(panel.pick_choose, "every")
      self.assertEqual(combination.rules_of(altar())[0]["pick"]["choose"], "every")
      self.assertTrue(panel.add_expression("first.species"))
      self.settle()
      for (species, level), name in zip(panel.inputs, (BREEZLE, TIDEPUP)):
         species.setCurrentText(name)
         level.setValue(FIT_LEVEL)
      text = panel.run_preview()
      self.assertIn("the player picks one of ", text)
      self.assertIn(f"{GLIMMET} (rule 0", text)
      self.assertIn(f"{BREEZLE} (rule 1", text)
      # a draw by weight
      choose(panel.result_chooser, "random")
      panel.rules.setCurrentRow(1)
      self.assertTrue(panel.apply_weight(str(WEIGHT)))
      self.settle()
      self.assertEqual(combination.rules_of(altar())[1]["weight"], WEIGHT)
      self.assertEqual(panel.rule_weight.text(), str(WEIGHT))
      self.assertIn(f"{BREEZLE} (rule 1, weight {WEIGHT} of ", panel.run_preview())
      self.shot(w, panel, "studio_combination_results")
      # the first match is refused while a rule has a weight: the page shows what the data says
      choose(panel.result_chooser, "first")
      self.assertEqual(panel.result_chooser.currentText(), "random")
      self.assertIsNone(p.error_now())


if __name__ == "__main__":
   unittest.main()
