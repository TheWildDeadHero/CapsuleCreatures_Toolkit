#!/usr/bin/env python3
"""!A species' unowned held items (core.unowned_items, `capsule-studio battle FILE unowned-items | unowned-roll`) on
a copy of the Starter sample (Tidepup lists Mana Drop 50% and Focus Lens 5%, Glimmet Remedy, under the structure's
draw of 100 with nothing first); and the bestiary's held_items function (core.bestiary, `capsule-studio bestiary
PROJECT held`) on a copy of the engine's bestiary sandbox. No Qt.
"""
from __future__ import annotations

import io
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from test_battle import BattleTestCase  # noqa: E402

from capsule_studio.cli.main import main as cli  # noqa: E402
from capsule_studio.core import battle, unowned_items  # noqa: E402
from capsule_studio.core import bestiary as bs  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## The Starter's species with two unowned held items.
TWO_ITEMS = "Tidepup"
## A species without any.
NO_ITEMS = "Emberkit"


class UnownedItemTests(BattleTestCase):
   """!core.unowned_items and the battle commands."""

   def run_cli(self, *args: str) -> tuple[int, str]:
      """!Runs one command on the copy.
      @param args  arguments after `battle FILE`
      @return (exit status, output)
      """
      out, err = io.StringIO(), io.StringIO()
      with redirect_stdout(out), redirect_stderr(err):
         code = cli(["battle", str(self.dir / "battle.json"), *args])
      return code, out.getvalue() + err.getvalue()

   def test_reads(self) -> None:
      """!The Starter's lists, their text and the draw."""
      doc = self.project.battle
      self.assertEqual(unowned_items.describe(doc, TWO_ITEMS), "Mana Drop 50%, Focus Lens 5%")
      self.assertEqual(unowned_items.items_of(doc, NO_ITEMS), [])
      self.assertEqual(unowned_items.roll(doc), {"out_of": 100, "empty": "first"})
      self.assertEqual(unowned_items.draw_text(doc), "a draw of 100, nothing first")
      self.assertEqual(unowned_items.chance_text("1/8"), "12.5%")
      self.assertEqual(unowned_items.chance_text([1, 3]), "1/3")
      self.assertEqual(unowned_items.max_items(), 4)
      self.assertEqual(unowned_items.empty_places(), ["last", "first"])
      # the effective draw, explained (the Unowned held items page): the empty share first, then the items in order
      lines = unowned_items.draw_lines(doc)
      self.assertIn("0 to 99 (100 outcomes, given)", lines[0])
      self.assertIn("Tidepup: 0-44 nothing, 45-94 Mana Drop (50%), 95-99 Focus Lens (5%)", lines)
      self.assertIn("Glimmet: holds Remedy without a draw (its whole share)", lines)
      self.assertEqual(unowned_items.max_out_of(), 0xFFFF)

   def test_edits(self) -> None:
      """!Set (new, then a changed chance), move, remove; an empty list goes; Undo takes a change back."""
      doc = self.project.battle
      with doc.edit("Set"):
         self.assertTrue(unowned_items.set_item(doc, NO_ITEMS, "Tonic", "1/4"))
      with doc.edit("Set"):
         self.assertTrue(unowned_items.set_item(doc, NO_ITEMS, "Remedy", "5%"))
      with doc.edit("Same"):
         self.assertFalse(unowned_items.set_item(doc, NO_ITEMS, "Remedy", "5%"))
      with doc.edit("Chance"):
         self.assertTrue(unowned_items.set_item(doc, NO_ITEMS, "Tonic", "20%"))
      self.assertEqual(unowned_items.describe(doc, NO_ITEMS), "Tonic 20%, Remedy 5%")
      with doc.edit("Move"):
         self.assertTrue(unowned_items.move_item(doc, NO_ITEMS, "Remedy", -1))
      self.assertFalse(unowned_items.move_item(doc, NO_ITEMS, "Remedy", -1))   # already first
      self.assertEqual(unowned_items.describe(doc, NO_ITEMS), "Remedy 5%, Tonic 20%")
      doc.undo()
      self.assertEqual(unowned_items.describe(doc, NO_ITEMS), "Tonic 20%, Remedy 5%")
      for item in ("Tonic", "Remedy"):
         with doc.edit("Remove"):
            self.assertTrue(unowned_items.remove_item(doc, NO_ITEMS, item))
      self.assertNotIn(battle.UNOWNED_ITEMS_KEY, battle.entry(doc, "species", NO_ITEMS))
      self.assertFalse(unowned_items.remove_item(doc, NO_ITEMS, "Tonic"))
      self.assertIsNone(self.project.error_now())

   def test_refusals(self) -> None:
      """!An unknown item, a chance that does not read or is 0, a non-holdable item, chances above 1, no whole share
      of the draw, a full list: refused, nothing changed."""
      doc = self.project.battle
      cases = [("Nothing", "5%", "no item"), ("Tonic", "lots", "fraction"), ("Tonic", "0%", "above 0"),
               ("Gate Pass", "5%", "not holdable"), ("Tonic", "1/3", "whole share")]
      for item, chance, message in cases:
         with self.subTest(item=item, chance=chance), self.assertRaisesRegex(DocumentError, message):
            with doc.edit("Refused"):
               unowned_items.set_item(doc, TWO_ITEMS, item, chance)
      with self.assertRaisesRegex(DocumentError, "more than 1"):
         with doc.edit("Refused"):
            unowned_items.set_item(doc, TWO_ITEMS, "Tonic", "50%")
      self.assertEqual(unowned_items.describe(doc, TWO_ITEMS), "Mana Drop 50%, Focus Lens 5%")
      for item in ("Tonic", "Remedy"):
         with doc.edit("Fill"):
            unowned_items.set_item(doc, TWO_ITEMS, item, "1%")
      with self.assertRaisesRegex(DocumentError, "the most"):
         unowned_items.set_item(doc, TWO_ITEMS, "Orb", "1%")

   def test_roll(self) -> None:
      """!The draw's layout: back to the defaults (the section goes), refused places and shares."""
      doc = self.project.battle
      with doc.edit("Roll"):
         self.assertTrue(unowned_items.set_roll(doc, None, "last"))
      self.assertNotIn(unowned_items.ROLL_KEY, self.project.structure.data)
      self.assertEqual(unowned_items.draw_text(doc), "a draw of 20, nothing last")
      with self.assertRaisesRegex(DocumentError, "empty"):
         unowned_items.set_roll(doc, None, "middle")
      with self.assertRaisesRegex(DocumentError, "whole share"):
         with doc.edit("Roll"):
            unowned_items.set_roll(doc, 30)
      with doc.edit("Roll"):
         self.assertTrue(unowned_items.set_roll(doc, 200, "first"))
      self.assertEqual(self.project.structure.data[unowned_items.ROLL_KEY], {"out_of": 200, "empty": "first"})

   def test_item_rename_follows_and_removal_is_refused(self) -> None:
      """!An item rename follows into the lists; an item a list names is still used."""
      doc = self.project.battle
      with doc.edit("Rename"):
         battle.rename_entry(doc, "items", "Focus Lens", "Lens")
      self.assertEqual(unowned_items.describe(doc, TWO_ITEMS), "Mana Drop 50%, Lens 5%")
      self.assertIn(f"species {TWO_ITEMS} {battle.UNOWNED_ITEMS_KEY}", battle.references(doc, "items", "Lens"))

   def test_commands(self) -> None:
      """!unowned-items and unowned-roll: show, set, up, down, remove; a refused change exits 1 unsaved."""
      code, out = self.run_cli("unowned-items", TWO_ITEMS)
      self.assertEqual(code, 0)
      self.assertIn("Mana Drop 50%, Focus Lens 5%", out)
      self.assertIn("a draw of 100, nothing first", out)
      for args in (("set", "Tonic", "1/4"), ("set", "Remedy", "5%"), ("up", "Remedy"), ("down", "Remedy"),
                   ("remove", "Tonic")):
         self.assertEqual(self.run_cli("unowned-items", NO_ITEMS, *args)[0], 0, args)
      reopened = battle.BattleProject.open(self.dir / "battle.json")
      self.assertEqual(unowned_items.describe(reopened.battle, NO_ITEMS), "Remedy 5%")
      code, out = self.run_cli("unowned-items", NO_ITEMS, "set", "Gate Pass", "5%")
      self.assertNotEqual(code, 0)
      self.assertIn("not holdable", out)
      self.assertNotEqual(self.run_cli("unowned-items", NO_ITEMS, "set", "Tonic")[0], 0)   # no chance
      self.assertEqual(self.run_cli("unowned-roll", "--out-of", "default", "--empty", "last")[0], 0)
      code, out = self.run_cli("unowned-roll")
      self.assertEqual((code, out.splitlines()[0]), (0, "out_of default, empty last"))
      self.assertNotEqual(self.run_cli("unowned-roll", "--out-of", "many")[0], 0)
      code, out = self.run_cli("unowned-roll", "--explain")
      self.assertEqual(code, 0, out)
      self.assertIn("(20 outcomes, the least common multiple of the chances)", out)
      self.assertIn("Glimmet: holds Remedy without a draw", out)


class HeldItemsFunctionTests(unittest.TestCase):
   """!The bestiary's held_items function on a copy of the bestiary sandbox (it declares one, `held`)."""

   def setUp(self) -> None:
      """!Copies the sandbox (with the Starter it names).
      @return None
      """
      ## Temporary apps folder.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_held_")), ["sandbox_bestiary"],
                                   ("data", "reference"))
      ## The game's project manifest.
      self.project = self.root / "sandbox_bestiary" / "reference" / "project.json"

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.root.parent, ignore_errors=True)

   def run_cli(self, *args: object) -> tuple[int, str]:
      """!Runs capsule-studio.
      @param args  arguments
      @return (status, stdout and stderr)
      """
      out, err = io.StringIO(), io.StringIO()
      with redirect_stdout(out), redirect_stderr(err):
         status = cli([str(a) for a in args])
      return status, out.getvalue() + err.getvalue()

   def test_core(self) -> None:
      """!An entry's items with names, chances and shares; none without the function; it is added again."""
      b = bs.Bestiary.open(self.project)
      self.assertEqual(b.held_items_name(), "held")
      tide = b.held_items("tidepup")
      self.assertEqual([(h.item, h.chance, h.share, h.out_of) for h in tide],
                       [("Mana Drop", "50%", 50, 100), ("Focus Lens", "5%", 5, 100)])
      self.assertEqual(b.held_items("duskowl"), [])
      with self.assertRaises(DocumentError):
         b.held_items("nobody")
      bs.remove_function(b, "held")
      self.assertIsNone(b.held_items("tidepup"))
      bs.add_function(b, bs.DEFAULT_HELD_ITEMS_NAME, bs.HELD_ITEMS_KIND)
      self.assertEqual(len(b.held_items("tidepup")), 2)
      with self.assertRaisesRegex(DocumentError, "at most one held_items"):
         bs.add_function(b, "more", bs.HELD_ITEMS_KIND)

   def test_commands(self) -> None:
      """!held [ENTRY], show's held lines, function add --kind held_items."""
      code, out = self.run_cli("bestiary", self.project, "held", "tidepup")
      self.assertEqual((code, out.strip()), (0, "tidepup holds: Mana Drop 50%, Focus Lens 5%"))
      code, out = self.run_cli("bestiary", self.project, "show")
      self.assertEqual(code, 0)
      self.assertIn("glimmet holds: Remedy 100%", out)
      self.assertEqual(self.run_cli("bestiary", self.project, "function", "remove", "held")[0], 0)
      code, out = self.run_cli("bestiary", self.project, "held")
      self.assertEqual(code, 1)
      self.assertIn("function add held_items --kind held_items", out)
      self.assertEqual(self.run_cli("bestiary", self.project, "function", "add", "held_items", "--kind",
                                    "held_items")[0], 0)
      code, out = self.run_cli("bestiary", self.project, "held")
      self.assertEqual(code, 0)
      self.assertIn("duskowl holds: nothing", out)


if __name__ == "__main__":
   unittest.main()
