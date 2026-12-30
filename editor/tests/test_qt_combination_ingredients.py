#!/usr/bin/env python3
"""!Smoke test of the combination page's ingredients: a slot's Items, Quantity and Afterwards columns, the method's held
items, a method of one input and the preview's item input, all through the widgets of Structure > Combination. Skipped
when PySide6 is missing; uses Qt's offscreen platform. CAPSULE_SHOTS=FOLDER saves pictures of the page there.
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

## The altar's inputs in the test, the item slot's index and its quantity (an expression over the first input).
INPUTS, ITEM_SLOT, QUANTITY = 3, 2, "if(first.level > 9, 5, 2)"
## What the quantity is at FIT_LEVEL.
TAKEN = 2


@unittest.skipIf(pages.QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class IngredientPageTests(pages.CombinationPageTests):
   """!The Slots tab's item columns and the preview's item input (on the page tests' own window)."""

   ## The page tests themselves run in test_qt_combination.
   test_combination_page = test_move_source_from = test_species_parts = None

   def test_ingredients_page(self) -> None:
      """!The altar takes an item too; the preview counts it; the slot takes a creature again; one input.
      @return None
      """
      from capsule_studio.ui.editors.structure import combination as page
      w, panel = self.window("combination")
      p = w.project
      item = combination.item_names(p.structure)[0]

      def cell(column: int) -> object:
         """!A cell of the item slot's row.
         @param column  the column
         @return the grid's item
         """
         return panel.slots.item(ITEM_SLOT, column)

      def slot(k: int) -> dict[str, object]:
         """!One of the altar's slots.
         @param k  slot index
         @return the live dict
         """
         return combination.slots_of(combination.method(p.structure, ALTAR))[k]
      panel.count_lo.setValue(INPUTS)
      panel.count_hi.setValue(INPUTS)
      self.assertTrue(panel.apply_count())
      self.settle()
      panel.tabs.setCurrentIndex(pages.TABS.index("Slots"))
      editable = pages.QtCore.Qt.ItemFlag.ItemIsEditable
      self.assertFalse(cell(page.SLOT_QUANTITY_COLUMN).flags() & editable)
      cell(page.SLOT_ITEMS_COLUMN).setText(item)
      self.settle()
      self.assertFalse(cell(page.SLOT_REQUIRES_COLUMN).flags() & editable)
      cell(page.SLOT_QUANTITY_COLUMN).setText(QUANTITY)
      self.settle()
      after = panel.slots.cellWidget(ITEM_SLOT, page.SLOT_AFTERWARDS_COLUMN)
      self.assertEqual([after.itemText(i) for i in range(after.count())], [page.METHOD_AFTERWARDS, "kept", "consumed"])
      self.assertTrue(panel.set_slot_afterwards(ITEM_SLOT, "kept"))
      self.assertTrue(panel.set_slot_afterwards(1, "changed"))
      self.settle()
      self.assertEqual((slot(ITEM_SLOT)["item"], slot(ITEM_SLOT)["quantity"], slot(ITEM_SLOT)["afterwards"]),
                       (item, QUANTITY, "kept"))
      self.assertEqual(slot(1)["afterwards"], "changed")
      # the item slot is not among the move sources' From choices
      role = panel.sources.cellWidget(0, page.SOURCE_FROM_COLUMN)
      self.assertNotIn(slot(ITEM_SLOT)["role"], [role.itemText(i) for i in range(role.count())])
      # the preview: two creatures and the item, then too few of it
      for (species, level), name in zip(panel.inputs, (BREEZLE, TIDEPUP)):
         species.setCurrentText(name)
         level.setValue(FIT_LEVEL)
      choice, held = panel.inputs[ITEM_SLOT]
      choice.setCurrentText(item)
      self.assertEqual(held.value(), page.HELD_START)
      self.assertIn(f"+ {TAKEN} {item} -> ", panel.run_preview())
      self.shot(w, panel, "studio_combination_ingredients")
      held.setValue(TAKEN - 1)
      self.assertIn("refused: not_enough", panel.run_preview())
      # held items; the slot takes a creature again
      panel.held_items.setCurrentText("bag")
      panel.held_items.activated.emit(panel.held_items.currentIndex())
      self.settle()
      self.assertEqual(combination.method(p.structure, ALTAR)["held_items"], "bag")
      self.assertTrue(panel.set_slot_items(ITEM_SLOT, ""))
      self.settle()
      self.assertNotIn("item", slot(ITEM_SLOT))
      self.assertEqual(panel.inputs[ITEM_SLOT][1].minimum(), page.LEVEL_RANGE[0])
      # a method of one input
      self.assertTrue(panel.add_method("molt"))
      self.settle()
      panel.count_lo.setValue(1)
      panel.count_hi.setValue(1)
      self.assertTrue(panel.apply_count())
      self.settle()
      self.assertEqual(panel.slots.rowCount(), 1)
      self.assertIsNone(p.error_now())


if __name__ == "__main__":
   unittest.main()
