#!/usr/bin/env python3
"""!Tests for the combination methods' ingredients in the studio: item slots with a quantity, one-record and item-only
methods, what happens to each slot's input, held items, item matchers, the preview with items, the messages' {item},
and the renames and removal checks that follow an item, an item slot's role or its method. No Qt.

Uses a copy of the engine's fixture of ingredients (tests/data/combine_ingredients) and, for changing a method that
takes records only, the map sandbox as one game (sample_data.make_field_game).
"""
from __future__ import annotations

import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import battle, engine, logic, messages  # noqa: E402
from capsule_studio.core.battle import BattleProject  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.structure import combination  # noqa: E402
from test_combination import (ALTAR, BREEZLE, FIT_LEVEL, TIDEPUP, CombinationCase, record, run_cli)  # noqa: E402

## The engine's fixture, from its root.
FIXTURE = ("tests", "data", "combine_ingredients", "battle.json")
## The fixture it shares its ruleset and base logic with (`../combine/...`).
SHARED = "combine"
## Its effect source with the ingredients' rules.
LOGIC = "ingredients.ceffect"
## Its methods the tests use: a record with one or two items, two item slots without a record, one record.
BREW, DISTILL, SOLO, TWICE = "brew", "distill", "solo", "twice"
## Brew's slots: the record, the item that is used up, the one that is kept.
BASE, REAGENT, EXTRA = 0, 1, 2
## Items and species of the fixture.
SALVE, ETHER, MOSS, PIXLET, OWLSEER, CUBE = "Salve", "Ether", "Glow Moss", "Pixlet", "Owlseer", "Cube"
## A name an item is given.
TONIC = "Tonic"
## A level at which brew takes one of its item, one at which it takes three.
LOW, HIGH = 5, 10
## The quantity at HIGH.
MANY = 3
## The quantity the altar's test states.
QUANTITY = 4


def item(name: str, held: int | None = None) -> dict[str, object]:
   """!A preview's item input.
   @param name  the item
   @param held  how many the bag holds, or None: enough
   @return the input
   """
   return {"item": name} if held is None else {"item": name, "held": held}


class IngredientCase(unittest.TestCase):
   """!Base: a copy of the fixture per test.

   @var dir
   The copy's folder.
   @var battle_json
   Its battle.json.
   @var project
   The opened BattleProject.
   """

   def setUp(self) -> None:
      """!Copies the fixture and opens it.
      @return None
      """
      self.dir = Path(tempfile.mkdtemp(prefix="capsule_ingredients_"))
      *folders, folder, name = FIXTURE
      for part in (SHARED, folder):
         shutil.copytree(engine.root().joinpath(*folders, part), self.dir / part)
      self.battle_json = self.dir / folder / name
      self.project = BattleProject.open(self.battle_json)

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.dir, ignore_errors=True)

   def method(self, name: str) -> dict[str, object]:
      """!A method.
      @param name  its name
      @return the live dict
      """
      return combination.method(self.project.structure, name)

   def slot(self, name: str, k: int) -> dict[str, object]:
      """!A method's slot.
      @param name  the method
      @param k     slot index
      @return the live dict
      """
      return combination.slots_of(self.method(name))[k]

   def logic_text(self) -> str:
      """!The fixture's effect source as the project holds it.
      @return text
      """
      return next(d.text for rel, d in self.project.effects.items() if rel.endswith(LOGIC))

   def compiles(self) -> None:
      """!Asserts the battle data and its logic compile.
      @return None
      """
      compiled, error = self.project.compile()
      self.assertIsNotNone(compiled, error)


class ReadTests(IngredientCase):
   """!Rows, texts and previews."""

   def test_texts(self) -> None:
      """!A slot, a method and an item matcher as text, and back.
      @return None
      """
      doc = self.project.structure
      lines = combination.show_lines(doc, BREW)
      self.assertIn("  slot 1 reagent takes if(base.level >= 10, 3, 1) of Salve, Ether", lines)
      self.assertIn("  slot 2 extra takes 1 of any, kept", lines)
      self.assertIn("  held items result", lines)
      self.assertEqual(combination.record_roles(self.method(BREW)), ["base"])
      self.assertEqual(combination.parse_items(" Salve , Ether,"), [SALVE, ETHER])
      self.assertEqual((combination.parse_items("any"), combination.parse_items(" ")), ("any", None))
      self.assertEqual(combination.parse_matchers("Pixlet, item=Glow Moss"), [PIXLET, {"item": MOSS}])
      self.assertEqual(combination.item_choices(doc, self.slot(BREW, REAGENT)), [SALVE, ETHER])
      self.assertIn(MOSS, combination.item_choices(doc, self.slot(BREW, EXTRA)))
      self.assertEqual(combination.item_choices(doc, self.slot(BREW, BASE)), [])

   def test_preview(self) -> None:
      """!Items in the preview: the recipe, the quantity by level, too few, the wrong kind of input, no record.
      @return None
      """
      given = [record(PIXLET, LOW), item(ETHER)]
      p = combination.preview(self.project, BREW, given)
      self.assertEqual((p["status"], p["species"]), ("ok", OWLSEER))
      self.assertTrue(combination.preview_text(p, given).startswith(f"{PIXLET} Lv {LOW} + 1 {ETHER} -> {OWLSEER}"))
      given = [record(PIXLET, HIGH), item(ETHER, MANY - 1)]
      p = combination.preview(self.project, BREW, given)
      self.assertEqual((p["status"], p["slot"], p["quantities"]), ("not_enough", REAGENT, [0, MANY]))
      self.assertIn(f"+ {MANY} {ETHER} -> refused: not_enough", combination.preview_text(p, given))
      p = combination.preview(self.project, BREW, [item(ETHER), item(ETHER)])
      self.assertEqual(p["status"], "bad_input")
      p = combination.preview(self.project, DISTILL, [item("Warm Stone"), item(SALVE)])
      self.assertEqual(p["species"], CUBE)
      # two slots share what the bag holds
      p = combination.preview(self.project, TWICE, [record(PIXLET, LOW), item(SALVE, MANY), item(SALVE, MANY)])
      self.assertEqual(p["status"], "not_enough")

   def test_names(self) -> None:
      """!The logic's names: item slots by role and by method; the messages of such a method take {item}.
      @return None
      """
      lists = logic.name_lists(self.project)
      self.assertIn("reagent", lists[logic.COMBINE_ITEMS_LIST])
      self.assertIn(f"{BREW}.reagent", lists[logic.COMBINE_ITEMS_LIST])
      self.assertNotIn("reagent", lists[logic.COMBINE_SLOTS_LIST])
      self.assertEqual([d for d in logic.diagnostics(self.project) if d.severity == "error"], [])
      doc = self.project.battle
      self.assertIn("item", messages.args_of("brew_short", doc))
      self.assertNotIn("item", messages.args_of("brew_short"))
      self.assertIsNone(messages.text_problem(doc, "brew_short", "{user} needs {item}."))
      self.assertIsNotNone(messages.text_problem(doc, "failed", "No {item}."))
      templates = {label: text for _group, label, text in logic.statement_templates(self.project)}
      self.assertTrue(templates["item given"].startswith("if field.combine_item(reagent) == "))


class EditTests(IngredientCase):
   """!What follows a rename, and what a removal is refused for."""

   def test_item_rename(self) -> None:
      """!An item's rename follows into slots, matchers, expressions and logic; its removal is refused.
      @return None
      """
      doc = self.project.battle
      with self.assertRaises(DocumentError):
         with doc.edit("Remove"):
            battle.remove_entry(doc, "items", ETHER)
      with doc.edit("Rename"):
         battle.rename_entry(doc, "items", ETHER, TONIC)
      with doc.edit("Rename"):
         battle.rename_entry(doc, "items", SALVE, "Balm")
      self.assertEqual(self.slot(BREW, REAGENT)["item"], ["Balm", TONIC])
      self.assertEqual(self.slot(TWICE, 1)["item"], "Balm")
      rules = combination.rules_of(self.method(BREW))
      self.assertEqual(rules[0]["recipe"], [PIXLET, {"item": TONIC}])
      self.assertIn("reagent.item == item.balm", rules[2]["expression"])
      self.assertIn(f"field.combine_item(reagent) == {TONIC}", self.logic_text())
      self.assertNotIn(ETHER, self.logic_text())
      self.compiles()

   def test_role_and_method_rename(self) -> None:
      """!An item slot's role and its method's name follow into expressions and `field.combine_item(...)`.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Role"):
         combination.set_slot(doc, BREW, REAGENT, role="herb")
      with doc.edit("Role"):
         combination.set_slot(doc, BREW, EXTRA, role="spice")
      self.assertEqual(self.method(BREW)["fee"], {"value": "count * 100 + herb.item"})
      self.assertIn("field.combine_item(herb)", self.logic_text())
      with doc.edit("Name"):
         combination.rename_method(doc, BREW, "steep")
      self.assertIn("steep.spice", self.logic_text())
      self.assertNotIn(BREW, self.logic_text())
      self.compiles()
      with self.assertRaises(DocumentError):
         with doc.edit("Remove"):
            combination.remove_method(doc, "steep")

   def test_role_of_a_quantity(self) -> None:
      """!A record slot's rename follows into another slot's quantity.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Role"):
         combination.set_slot(doc, BREW, BASE, role="brewer")
      self.assertEqual(self.slot(BREW, REAGENT)["quantity"], "if(brewer.level >= 10, 3, 1)")
      self.compiles()

   def test_refusals(self) -> None:
      """!Keys of the other kind, an unknown item, a source reading an item slot, an item in a nursery.
      @return None
      """
      doc = self.project.structure
      for change in (lambda: combination.set_slot_quantity(doc, BREW, BASE, 2),
                     lambda: combination.set_slot_afterwards(doc, BREW, REAGENT, "changed"),
                     lambda: combination.set_slot_afterwards(doc, BREW, BASE, "eaten"),
                     lambda: combination.set_slot_item(doc, BREW, REAGENT, "Dust"),
                     lambda: combination.set_slot_item(doc, BREW, REAGENT, None),
                     lambda: combination.set_slot_item(doc, "nest", 1, SALVE),
                     lambda: combination.set_slot_item(doc, BREW, len("abc"), SALVE),
                     lambda: combination.set_source(doc, BREW, "known", role="reagent"),
                     lambda: combination.set_held_items(doc, BREW, "nowhere")):
         with self.assertRaises(DocumentError):
            with doc.edit("Refused"):
               change()
      self.compiles()


class AltarTests(CombinationCase):
   """!A method that takes records only gains an item slot (the editing calls and the commands)."""

   def test_edit_and_commands(self) -> None:
      """!The altar takes a third input, an item; the slot goes back to a record; a method of one input.
      @return None
      """
      name = str(battle.entries(self.project.battle, "items")[0]["name"])
      base = ("battle", str(self.battle_json), "combine")
      for argv in (("count", ALTAR, "3"),
                   ("slot", ALTAR, "2", "--role", "catalyst", "--item", name, "--quantity", str(QUANTITY),
                    "--afterwards", "consumed"),
                   ("slot", ALTAR, "1", "--afterwards", "changed"),
                   ("set", ALTAR, "held_items", "bag")):
         code, out = run_cli(*base, *argv)
         self.assertEqual(code, 0, out)
      m = combination.method(BattleProject.open(self.battle_json).structure, ALTAR)
      self.assertEqual(combination.slots_of(m)[2], {"role": "catalyst", "item": name, "quantity": QUANTITY,
                                                    "afterwards": "consumed"})
      self.assertEqual((combination.slots_of(m)[1]["afterwards"], m["held_items"]), ("changed", "bag"))
      code, out = run_cli(*base, "show", ALTAR)
      self.assertIn(f"catalyst takes {QUANTITY} of {name}, consumed", out)
      pair = (f"{BREEZLE}:{FIT_LEVEL}", f"{TIDEPUP}:{FIT_LEVEL}")
      code, out = run_cli(*base, "preview", ALTAR, *pair, f"item={name}")
      self.assertEqual(code, 0, out)
      self.assertIn(f"+ {QUANTITY} {name} -> ", out)
      code, out = run_cli(*base, "preview", ALTAR, *pair, f"item={name}:1")
      self.assertIn("refused: not_enough (slot 2)", out)
      # back to a record: the item's keys go, `consumed` stays; the method's own setting again
      code, out = run_cli(*base, "slot", ALTAR, "2", "--record", "--afterwards", "method")
      self.assertEqual(code, 0, out)
      self.assertEqual(json.loads(self.battle_json.with_name("structure.json").read_text(encoding="utf-8"))
                       ["combine_methods"][0]["inputs"]["slots"][2], {"role": "catalyst"})
      code, out = run_cli(*base, "add", "molt", "--count", "1")
      self.assertEqual(code, 0, out)
      code, out = run_cli(*base, "preview", "molt", pair[0])
      self.assertIn(f"-> {BREEZLE}", out)


if __name__ == "__main__":
   unittest.main()
