#!/usr/bin/env python3
"""!Smoke test of the combination page's other lists: adding one, its parts, the order and the removal, all through the
widgets of Structure > Combination, Moves, Other lists. Skipped when PySide6 is missing; uses Qt's offscreen platform.
CAPSULE_SHOTS=FOLDER saves a picture of the page there.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_qt_combination as pages  # noqa: E402
from capsule_studio.core.structure import combination  # noqa: E402
from test_combination import ALTAR, BREEZLE, FIT_LEVEL, TIDEPUP  # noqa: E402

## The per-stat roles the altar's result inherits, and how many entries of the first.
GENES, TRAINING, LIMIT = "stat_genes", "stat_training", 3


@unittest.skipIf(pages.QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class ListPageTests(pages.CombinationPageTests):
   """!The Moves tab's other lists (on the page tests' own window)."""

   ## The page tests themselves run in test_qt_combination.
   test_combination_page = test_move_source_from = test_species_parts = None

   def test_lists_page(self) -> None:
      """!The altar's result inherits genes the player picks from the second input, then training.
      @return None
      """
      w, panel = self.window("combination")
      p = w.project

      def lists() -> list[dict[str, object]]:
         """!The altar's lists.
         @return the live dicts
         """
         return combination.lists_of(combination.method(p.structure, ALTAR))

      def choose(box: object, text: str) -> None:
         """!Picks a choice as the user does.
         @param box   the combo box
         @param text  the choice
         @return None
         """
         box.setCurrentText(text)
         box.activated.emit(box.currentIndex())
         self.settle()
      panel.tabs.setCurrentIndex(pages.TABS.index("Moves"))
      panel.inherited.setCurrentIndex(1)
      self.assertFalse(panel.list_chooser.isEnabled())
      self.assertTrue(panel.add_list(GENES))
      self.settle()
      self.assertFalse(panel.list_amounts.isEnabled())   # its places are the amounts
      choose(panel.list_chooser, "player")
      choose(panel.list_from, "second")
      panel.list_limit.setValue(LIMIT)
      panel.list_limit.editingFinished.emit()
      panel.list_amount.setText("(entry.best + entry.own) / 2")
      panel.list_amount.setModified(True)
      panel.list_amount.editingFinished.emit()
      self.settle()
      self.assertEqual(lists(), [{"role": GENES, "chooser": "player", "from": "second", "limit": LIMIT,
                                  "amount": "(entry.best + entry.own) / 2"}])
      self.assertTrue(panel.add_list(TRAINING))
      self.settle()
      self.assertEqual(panel.lists.currentRow(), 1)
      panel.list_fill.click()
      self.settle()
      self.assertEqual(lists()[1], {"role": TRAINING, "fill": False})
      self.assertTrue(panel.move_list(-1))
      self.settle()
      self.assertEqual([x["role"] for x in lists()], [TRAINING, GENES])
      panel.lists.setCurrentRow(1)
      self.assertEqual(panel.list_chooser.currentText(), "player")
      for (species, level), name in zip(panel.inputs, (BREEZLE, TIDEPUP)):
         species.setCurrentText(name)
         level.setValue(FIT_LEVEL)
      self.assertIn(f"{GENES} (player picks {LIMIT}): ", panel.run_preview())
      self.shot(w, panel, "studio_combination_lists")
      # what the engine refuses leaves the page as the data is
      panel.list_amount.setText("entry.most")
      panel.list_amount.setModified(True)
      panel.list_amount.editingFinished.emit()
      self.settle()
      self.assertEqual(panel.list_amount.text(), "(entry.best + entry.own) / 2")
      self.assertTrue(panel.remove_list())
      self.settle()
      self.assertTrue(panel.remove_list())
      self.settle()
      self.assertNotIn("lists", combination.method(p.structure, ALTAR))
      self.assertIsNone(p.error_now())


if __name__ == "__main__":
   unittest.main()
