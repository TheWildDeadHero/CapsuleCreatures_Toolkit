#!/usr/bin/env python3
"""!Smoke test of the combination page's conditions: a rule's Chance and Out of fields, a recipe with `any` and a
condition, and the preview's state line (a flag), all through the widgets of Structure > Combination. Skipped when
PySide6 is missing; uses Qt's offscreen platform. CAPSULE_SHOTS=FOLDER saves a picture of the page there.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_qt_combination as pages  # noqa: E402
from capsule_studio.core.structure import combination  # noqa: E402
from test_combination import ALTAR, BREEZLE, FIT_LEVEL, GLIMMET, SPROUTLE, TIDEPUP  # noqa: E402

## A flag the test's recipe reads.
GATE = "flag.gate_open"
## A chance the test states, and what it is out of.
CHANCE, OUT_OF = "first.level", 64


@unittest.skipIf(pages.QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class ConditionPageTests(pages.CombinationPageTests):
   """!The Rules tab's chance, a recipe's condition and the preview's state (on the page tests' own window)."""

   ## The page tests themselves run in test_qt_combination.
   test_combination_page = test_move_source_from = test_species_parts = None

   def test_conditions_page(self) -> None:
      """!A conditional recipe before the altar's rule: the preview follows the state line, then the chance.
      @return None
      """
      w, panel = self.window("combination")
      p = w.project
      for (species, level), name in zip(panel.inputs, (BREEZLE, TIDEPUP)):
         species.setCurrentText(name)
         level.setValue(FIT_LEVEL)
      panel.tabs.setCurrentIndex(pages.TABS.index("Rules"))
      self.assertTrue(panel.add_recipe(["any", {"when": f"{GATE} && has_type.water"}], SPROUTLE))
      self.settle()
      panel.rules.setCurrentRow(1)
      self.assertTrue(panel.move_rule(-1))
      self.settle()
      panel.rules.setCurrentRow(0)
      self.settle()
      self.assertIn("any + when", panel.rules.item(0).text())
      # the state line: the flag clear, then set
      self.assertIn(f"-> {GLIMMET}", panel.run_preview())
      panel.state.setText(f"{GATE}=1")
      self.assertIn(f"-> {SPROUTLE}", panel.run_preview())
      panel.state.setText("no value")
      self.assertIn("no preview", panel.run_preview())
      panel.state.setText(f"{GATE}=1")
      # the chance: stated, scaled, taken back
      self.assertFalse(panel.rule_out_of.isEnabled())
      panel.rule_chance.setText(CHANCE)
      self.assertTrue(panel.apply_chance())
      self.settle()
      self.assertTrue(panel.rule_out_of.isEnabled())
      panel.rule_out_of.setValue(OUT_OF)
      self.assertTrue(panel.apply_chance())
      self.settle()
      rules = combination.rules_of(combination.method(p.structure, ALTAR))
      self.assertEqual(rules[0]["chance"], {"value": CHANCE, "out_of": OUT_OF})
      self.assertIn("by chance rule 0 instead", panel.run_preview())
      self.assertIsNone(p.error_now())
      self.shot(w, panel, "studio_combination_conditions")
      panel.rule_chance.setText("")
      self.assertTrue(panel.apply_chance())
      self.settle()
      self.assertNotIn("chance", combination.rules_of(combination.method(p.structure, ALTAR))[0])


if __name__ == "__main__":
   unittest.main()
