#!/usr/bin/env python3
"""!Tests for several nurseries and for combination inputs from the storage boxes in the studio: adding, removing,
renaming and ordering nurseries, their own experience and fee expressions, the renames that follow into them and into
the game's scripts, the refused removals, a test save's records in more than one, and the commands. No Qt.

Uses the map sandbox as one game (sample_data.make_field_game: the Starter's Grove).
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import engine, inventory  # noqa: E402
from capsule_studio.core.document import DocumentError, group  # noqa: E402
from capsule_studio.core.structure import combination, nursery, species_fields, step_effects  # noqa: E402
from test_nursery import BREEZLE, CHECK, GROVE, SAVE, SPROUTLE, STEPS, NurseryCase, run_cli  # noqa: E402

## The Starter's one nursery once it is in a list, and the one the tests add.
FIRST, FARM = "nursery", "farm"
## The species field the own expressions read.
CYCLES = "hatch_cycles"
## Own expressions: an experience and a fee.
GAIN, FEE = f"held.{CYCLES} * count + slot", "100 * levels_gained + level"
## The combination method of the Starter that runs at once.
ALTAR = "merge_altar"


class NurseriesCase(NurseryCase):
   """!Base: the game with a second nursery."""

   def setUp(self) -> None:
      """!Copies the game and adds the farm.
      @return None
      """
      super().setUp()
      with self.project.structure.edit("add"):
         nursery.add_nursery(self.project.structure, FARM, GROVE, CHECK)

   def set(self, key: str, value: object, name: str | None = FARM) -> None:
      """!Sets a nursery's key in one edit.
      @param key    the key
      @param value  the value
      @param name   the nursery
      @return None
      """
      with self.project.structure.edit(key):
         nursery.set_nursery(self.project.structure, key, value, name)

   def add_script(self, body: str) -> Path:
      """!Appends a script to the game's first script source.
      @param body  its statements
      @return the source
      """
      path = sorted(self.project.scripts_manifest().parent.rglob("sandbox.cscript"))[0]
      path.write_text(path.read_text(encoding="utf-8") + f"\nvar farm_n : u8 0..9;\nscript farmer {{\n{body}\n}}\n",
                      encoding="utf-8")
      return path


class EditTests(NurseriesCase):
   """!The list and its keys."""

   def test_list(self) -> None:
      """!The one nursery becomes the first of the list and keeps its keys; names, order, removal.
      @return None
      """
      doc = self.project.structure
      self.assertNotIn("nursery", doc.data)
      self.assertEqual(nursery.nursery_names(doc), [FIRST, FARM])
      self.assertEqual(nursery.nursery_row(doc)["name"], FIRST)
      self.assertEqual(nursery.nursery_row(doc, FARM)["method"], GROVE)
      self.compiles()
      for bad in ("The Farm", FARM, "", "9lives"):
         with self.assertRaises(DocumentError), doc.edit("bad"):
            nursery.add_nursery(doc, bad, GROVE, CHECK)
      with self.assertRaises(DocumentError), doc.edit("bad"):
         nursery.add_nursery(doc, "attic", ALTAR, CHECK)   # no nursery method
      with doc.edit("move"):
         nursery.move_nursery(doc, FARM, -1)
      self.assertEqual(nursery.nursery_names(doc), [FARM, FIRST])
      with doc.edit("remove"):
         nursery.remove_nursery(doc, FARM)
      self.assertEqual(nursery.nursery_names(doc), [FIRST])
      with self.assertRaises(DocumentError), doc.edit("last"):   # the Grove needs one
         nursery.remove_nursery(doc, FIRST)
      self.compiles()

   def test_most(self) -> None:
      """!No more than every platform holds; new names are free ones.
      @return None
      """
      doc = self.project.structure
      while len(nursery.nurseries(doc)) < nursery.max_nurseries():
         with doc.edit("add"):
            nursery.add_nursery(doc, nursery.new_name(doc), GROVE, CHECK)
      self.assertEqual(len(set(nursery.nursery_names(doc))), nursery.max_nurseries())
      with self.assertRaises(DocumentError), doc.edit("one more"):
         nursery.add_nursery(doc, nursery.new_name(doc), GROVE, CHECK)

   def test_keys(self) -> None:
      """!A key changes one nursery only; own expressions, the pipeline again, off; a bad expression is refused.
      @return None
      """
      doc = self.project.structure
      self.set("slots", 3)
      self.assertEqual((nursery.slot_count(doc), nursery.slot_count(doc, FARM)), (2, 3))
      self.set("gain", GAIN)
      self.set("fee", FEE)
      row = nursery.nursery_row(doc, FARM)
      self.assertEqual((row["gain"], row["gain_value"], row["fee_value"]), (True, GAIN, FEE))
      self.assertFalse(nursery.nursery_row(doc)["fee"])
      self.assertEqual(nursery.fee_table(doc, 2, 7, 1, FARM), 2 * 100 + 7)
      self.assertEqual(nursery.fee_table(doc, 2, 7, 1), 0)
      cycles = next(v["value"] for v in species_fields.values_of(self.project.battle, SPROUTLE) if v["name"] == CYCLES)
      self.assertEqual(nursery.gain_of(doc, 5, 1, FARM, SPROUTLE, 2), cycles * 2 + 1)
      self.assertTrue(any(line.startswith(f"nursery {FARM}: slots 3") and FEE in line for line in nursery.lines(doc)))
      with self.assertRaises(DocumentError):
         self.set("fee", "levels_gained +")
      self.set("fee", "")   # the ruleset's pipeline
      self.assertIs(nursery.nursery(doc, FARM)["fee"], True)
      self.set("fee", False)
      self.assertNotIn("fee", nursery.nursery(doc, FARM))
      self.compiles()


class FollowTests(NurseriesCase):
   """!Renames follow into the nurseries and out of them; removals are refused."""

   def test_what_they_name(self) -> None:
      """!A method's and a step effect's rename reach every nursery; the removals name the place.
      @return None
      """
      doc = self.project.structure
      self.assertEqual(nursery.uses(doc, "step_effect", CHECK), [f"nurseries {FIRST}.check", f"nurseries {FARM}.check"])
      with doc.edit("rename"):
         combination.rename_method(doc, GROVE, "glade")
         step_effects.rename_effect(doc, CHECK, "glade_check")
      self.assertEqual({(n["method"], n["check"]) for n in nursery.nurseries(doc)}, {("glade", "glade_check")})
      self.compiles()

   def test_what_the_expressions_read(self) -> None:
      """!A species field's rename follows into an own expression; its removal is refused while one reads it.
      @return None
      """
      doc = self.project.structure
      self.set("gain", GAIN)
      with doc.edit("rename"):
         species_fields.rename_field(doc, CYCLES, "brood")
      self.assertEqual(nursery.nursery_row(doc, FARM)["gain_value"], GAIN.replace(CYCLES, "brood"))
      self.compiles()
      self.assertIn(f"nurseries {FARM}.gain",
                    combination.follow_species_field({**doc.data, **self.project.battle.data}, "brood", None))

   def test_scripts(self) -> None:
      """!A nursery's rename follows into `in NAME` (not into another word of that name) and is undone with the edit; a
      removal is refused while a script names it.
      @return None
      """
      doc = self.project.structure
      path = self.add_script("   nursery count in farm -> var(farm_n);\n   nursery withdraw 0 in farm -> var(farm_n);\n"
                             "   nursery count -> var(farm_n);   // in farm")
      self.assertEqual(len(nursery.script_users(doc, FARM)), 2)
      with self.assertRaisesRegex(DocumentError, "is used by"), doc.edit("remove"):
         nursery.remove_nursery(doc, FARM)
      with group("rename"), doc.edit("rename"):
         places = nursery.rename_nursery(doc, FARM, "barn")
      self.assertEqual(len(places), 1)
      text = path.read_text(encoding="utf-8")
      self.assertIn("nursery count in barn -> var(farm_n);", text)
      self.assertIn("nursery withdraw 0 in barn -> var(farm_n);", text)
      self.assertIn("// in farm", text)
      self.assertEqual(nursery.nursery_names(doc), [FIRST, "barn"])


class BoxInputTests(NurseryCase):
   """!A combination method's inputs from the boxes."""

   def test_from_boxes(self) -> None:
      """!The flag, its text, the default leaves no key; a nursery's method refuses it.
      @return None
      """
      doc = self.project.structure
      with doc.edit("on"):
         combination.set_from_boxes(doc, ALTAR, True)
      self.assertIs(combination.method(doc, ALTAR)["from_boxes"], True)
      self.assertIn("inputs from the boxes", "\n".join(combination.show_lines(doc, ALTAR)))
      self.compiles()
      with self.assertRaises(DocumentError), doc.edit("nursery"):
         combination.set_from_boxes(doc, GROVE, True)
      with doc.edit("off"):
         combination.set_from_boxes(doc, ALTAR, False)
      self.assertNotIn("from_boxes", combination.method(doc, ALTAR))


class SaveTests(NurseriesCase):
   """!A test save's records in several nurseries."""

   def test_two_nurseries(self) -> None:
      """!Each nursery's slots and result apart; the image is the engine's own; entries without a name are the first
      nursery's; an unknown nursery is a problem.
      @return None
      """
      doc = self.project.battle
      save = inventory.new_testsave(self.project, SAVE)
      with save.edit("fill"):
         nursery.put_held(save, doc, 0, BREEZLE, 9, 120)
         nursery.put_held(save, doc, 0, SPROUTLE, 5, 0, FARM)
         nursery.set_result(save, doc, SPROUTLE, STEPS, name=FARM)
      self.assertEqual([b["species"] for b in nursery.held_of(save, doc)], [BREEZLE])
      self.assertEqual([b["species"] for b in nursery.held_of(save, doc, FARM)], [SPROUTLE])
      self.assertIsNone(nursery.result_of(save, doc))
      self.assertEqual(nursery.result_of(save, doc, FARM)["hatch"], STEPS)
      self.assertEqual(inventory.check(save, doc), [])
      self.assertIn(f"nursery {FARM} slot 0: {SPROUTLE} level 5, gained 0", nursery.test_lines(save))
      compiled, error = self.project.compile()
      self.assertIsNotNone(compiled, error)
      held, result = nursery.image_parts(save, compiled)
      others = {k: v for k, v in nursery.image_nurseries(save, compiled).items() if k > 0}
      self.assertEqual((sorted(held), result, sorted(others)), ([0], None, [1]))
      payload = engine.tool("save_layout").nursery_payload(compiled, held, result, others)
      self.assertIn(payload, inventory.image_of(save, self.project))
      with save.edit("take"):
         nursery.take_held(save, 0, False, doc, FARM)
         nursery.set_result(save, doc, None, name=FARM)
      self.assertEqual((nursery.held_of(save, doc, FARM), nursery.results_of(save)), ([], []))
      with save.edit("old"):
         save.data["nursery"] = [{"slot": 1, "species": BREEZLE, "level": 9}]
      self.assertEqual(len(nursery.held_of(save, doc, FIRST)), 1)
      self.assertEqual(inventory.check(save, doc), [])
      with save.edit("gone"):
         save.data["nursery"][0]["nursery"] = "attic"
      self.assertTrue(any("no nursery 'attic'" in p for p in inventory.check(save, doc)))


class CliTests(NurseryCase):
   """!The commands."""

   def test_commands(self) -> None:
      """!add, set --in, fee --in, rename, move, remove; a method's from_boxes; a test save's slot --in.
      @return None
      """
      b = ["battle", str(self.battle_json)]
      for argv in (("nursery", "add", FARM, GROVE, CHECK), ("nursery", "set", "fee", FEE, "--in", FARM),
                   ("nursery", "set", "gain", "on", "--in", FARM), ("nursery", "rename", FARM, "barn"),
                   ("nursery", "move", "barn", "up"), ("combine", "set", ALTAR, "from_boxes", "on")):
         code, out = run_cli(*b, *argv)
         self.assertEqual(code, 0, (argv, out))
      code, out = run_cli(*b, "nursery", "show")
      self.assertLess(out.index("nursery barn: "), out.index(f"nursery {FIRST}: "))
      code, out = run_cli(*b, "nursery", "fee", "2", "7", "1", "--in", "barn")
      self.assertEqual((code, out.strip()), (0, "fee 207 (2 levels gained, level 7, 1 held)"))
      self.assertNotEqual(run_cli(*b, "nursery", "fee", "2", "7", "1", "--in", "attic")[0], 0)
      self.assertEqual(run_cli(*b, "testsave", "new", SAVE)[0], 0)
      code, out = run_cli(*b, "testsave", "nursery", SAVE, "1", BREEZLE, "--in", FIRST)
      self.assertIn(f"nursery {FIRST} slot 1: {BREEZLE}", out)
      code, out = run_cli(*b, "testsave", "nursery", SAVE, "1", "--clear", "--in", "barn")
      self.assertNotEqual(code, 0)   # that one is empty
      code, out = run_cli(*b, "testsave", "nursery", SAVE, "1", "--clear", "--in", FIRST)
      self.assertEqual(code, 0, out)
      self.assertEqual(run_cli(*b, "nursery", "remove", "barn")[0], 0)


if __name__ == "__main__":
   unittest.main()
