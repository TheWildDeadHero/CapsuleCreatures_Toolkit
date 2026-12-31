#!/usr/bin/env python3
"""!Smoke test of Structure > Contacts: a contact list and two call methods added, named, set and removed through the
widgets, a change edited in the table, an event's script, the preview line, and what the engine refuses. Skipped when
PySide6 is missing; uses Qt's offscreen platform. CAPSULE_SHOTS=FOLDER saves a picture of the page there.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_qt_nursery as pages  # noqa: E402
from capsule_studio.core.structure import calls  # noqa: E402
from test_calls import ASK, BOOK, KNOCK, LISTS, METHODS, ROLE, SCRIPT  # noqa: E402
from test_nursery import CHECK, SPROUTLE  # noqa: E402

## What the methods are set to.
FEE, ODDS, CAPACITY = "callee.level * 10", "callee.level + 40", 12


@unittest.skipIf(pages.QtWidgets is None, "PySide6 is not installed (run in the toolkit environment)")
class CallsPageTests(pages.NurseryPageTests):
   """!The Contacts page (on the page tests' own window)."""

   ## The page tests themselves run in test_qt_nursery.
   test_nursery_page = test_flags_on_their_pages = test_species_and_test_save = None

   def write(self, edit: object, text: str) -> None:
      """!Types into a field and leaves it, as the user does.
      @param edit  the line edit
      @param text  the text
      @return None
      """
      edit.setText(text)
      edit.setModified(True)
      edit.editingFinished.emit()
      self.settle()

   def click(self, widget: object) -> None:
      """!Clicks a button.
      @param widget  it
      @return None
      """
      widget.click()
      self.settle()

   def choose(self, combo: object, text: str) -> None:
      """!Picks a combo's choice, as the user does.
      @param combo  the combo
      @param text   the choice
      @return None
      """
      combo.setCurrentText(text)
      self.assertEqual(combo.currentText(), text)
      combo.activated.emit(combo.currentIndex())
      self.settle()

   def test_page(self) -> None:
      """!Everything the page writes, from a game without contacts.
      @return None
      """
      from capsule_studio.ui.editors.structure.calls import CallsPanel
      from capsule_studio.ui.editors.structure.nursery import NurseryPanel
      w, panel = self.window([CallsPanel, NurseryPanel], "calls")
      doc, values = w.project.structure, panel.values
      self.assertIsNone(panel.lists.shown())
      self.assertFalse(panel.methods.add_button.isEnabled())   # a method needs a list to reach
      self.click(panel.lists.add_button)
      self.write(panel.lists.name, BOOK)
      self.write(panel.label, "Contacts")
      panel.capacity.setValue(CAPACITY)
      panel.capacity.editingFinished.emit()
      self.settle()
      self.write(panel.accepts, "alike < 2")
      self.assertEqual(calls.list_row(doc, BOOK), {"label": "Contacts", "capacity": CAPACITY, "accepts": "alike < 2"})
      self.write(panel.accepts, "alike <")   # what the engine refuses leaves the page as the data is
      self.assertEqual(panel.accepts.text(), "alike < 2")
      self.choose(panel.scripts["ring"], SCRIPT)
      self.assertEqual(calls.script_of(doc, "ring"), SCRIPT)

      self.click(panel.methods.add_button)
      self.write(panel.methods.name, KNOCK)
      self.assertFalse(values["check"].isEnabled())
      self.choose(values["direction"], "incoming")
      self.choose(values["check"], CHECK)
      self.assertEqual(calls.method_row(doc, KNOCK)["check"], CHECK)
      self.assertFalse(values["fee"].isEnabled())
      self.click(panel.methods.add_button)
      self.assertEqual(panel.methods.which.count(), 2)
      panel.methods.which.setCurrentIndex(1)
      panel.refresh()
      self.write(panel.methods.name, ASK)
      self.write(values["fee"], FEE)
      self.assertFalse(values["out_of"].isEnabled())
      self.write(values["odds"], ODDS)
      self.assertTrue(values["out_of"].isEnabled())
      self.assertFalse(values["after"].isEnabled())
      self.click(values["arrives"])
      self.write(values["after"], "200")
      for moment, value in (("answered", f"callee.{ROLE} + 1"), ("lost", "0")):
         panel.moment.setCurrentText(moment)
         panel.role.setCurrentText(ROLE)
         panel.new_value.setText(value)
         self.click(panel.add_change_button)
      panel.changes.item(1, 2).setText("5")
      self.settle()
      self.assertEqual(calls.changes(doc, ASK), [("answered", ROLE, f"callee.{ROLE} + 1"), ("lost", ROLE, "5")])
      panel.species.setCurrentText(SPROUTLE)
      panel.level.setValue(7)
      self.settle()
      self.assertIn("odds 47 in 100; fee 70", panel.preview.text())
      self.assertIn("arrives after 200 steps", panel.preview.text())
      self.shot(w, "studio_calls")

      panel.changes.setCurrentCell(0, 0)
      self.click(panel.remove_change_button)
      self.assertEqual(calls.changes(doc, ASK), [("lost", ROLE, "5")])
      self.click(panel.methods.up_button)
      self.assertEqual(calls.names(doc, METHODS), [ASK, KNOCK])
      self.assertEqual(panel.methods.shown(), ASK)
      self.click(panel.lists.remove_button)   # refused: the methods reach it
      self.assertEqual(calls.names(doc, LISTS), [BOOK])
      for _k in range(2):
         self.click(panel.methods.remove_button)
      self.click(panel.lists.remove_button)
      self.assertNotIn(calls.CALLS_KEY, doc.data)


if __name__ == "__main__":
   unittest.main()
