#!/usr/bin/env python3
"""!Tests for a combination method's several results in the studio: who picks among them, the rules' weights, a pick of
every member, the preview that lists them, and the renames that follow into a weight and into the scripts' statements
about results. No Qt.

Uses a copy of the engine's fixture of results (tests/data/combine_results) and, for changing a method that gives its
first match, the map sandbox as one game (sample_data.make_field_game).
"""
from __future__ import annotations

import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import engine  # noqa: E402
from capsule_studio.core.battle import BattleProject  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.structure import combination, species_fields  # noqa: E402
from test_combination import (ALTAR, BREEZLE, DATA, FIT_LEVEL, SANDBOX_SCRIPTS, TIDEPUP, CombinationCase,  # noqa: E402
                              record, run_cli)

## The engine's fixture, from its root.
FIXTURE = ("tests", "data", "combine_results", "battle.json")
## The fixture it shares its ruleset and base logic with (`../combine/...`).
SHARED = "combine"
## Its methods: the player's, the player's with draws in it, the weighted draw, the highest weight.
LITTER, SURPRISE, LOTS, PRIME = "litter", "surprise", "lots", "prime"
## Its species the tests use.
PIXLET, PUPKIN, OWLSEER, GLIMMERWING, FAELORD, SCALEDRAKE = ("Pixlet", "Pupkin", "Owlseer", "Glimmerwing", "Faelord",
                                                             "Scaledrake")
## Levels: a low one, one at which a third rule of litter counts, one at which prime's rules count, a high one.
LOW, MID, PRIME_LEVEL, HIGH = 6, 20, 15, 40
## The weight the altar's test states.
WEIGHT = 3


class ResultCase(unittest.TestCase):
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
      self.dir = Path(tempfile.mkdtemp(prefix="capsule_results_"))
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

   def shown(self, name: str, a: int, b: int) -> str:
      """!The preview of a method for a Pixlet and a Pupkin.
      @param name  the method
      @param a     the first one's level
      @param b     the second one's
      @return the text
      """
      given = [record(PIXLET, a), record(PUPKIN, b)]
      return combination.preview_text(combination.preview(self.project, name, given), given)

   def compiles(self) -> None:
      """!Asserts the battle data and its logic compile.
      @return None
      """
      compiled, error = self.project.compile()
      self.assertIsNotNone(compiled, error)


class ReadTests(ResultCase):
   """!Lists, texts and previews."""

   def test_lists_and_texts(self) -> None:
      """!The engine's choices; the chooser and a weight in a method's text.
      @return None
      """
      bc = engine.tool("battle_compiler")
      self.assertEqual(combination.result_choosers(), list(bc.COMBINE_RESULT_CHOOSERS))
      self.assertEqual((combination.result_choosers()[combination.RANDOM_CHOOSER],
                        combination.result_choosers()[combination.BEST_CHOOSER]), ("random", "best"))
      self.assertIn("every", combination.pick_choices())
      self.assertNotIn("every", combination.pick_choices(False))
      self.assertEqual(combination.limits()["options"], bc.COMBINE_MAX_OPTIONS)
      text = "\n".join(combination.show_lines(self.project.structure, LITTER))
      self.assertIn("results: every match, picked by player", text)
      self.assertIn("choose every", text)
      self.assertIn("expression a.species weight if(a.level >= 10, 2, 0)", text)
      self.assertEqual([combination.parse_weight(x) for x in (None, " ", "1", "3", "a.level")],
                       [None, None, None, WEIGHT, "a.level"])

   def test_previews(self) -> None:
      """!The results of each kind of chooser: a menu's, with a draw in it, a draw's by weight, the highest weight.
      @return None
      """
      self.assertIn(f"-> not known yet (level {LOW}, odds 1, fee 120); the player picks one of 2: "
                    f"{OWLSEER} (rule 0, fee 100), {GLIMMERWING} (rule 1, fee 120)", self.shown(LITTER, LOW, LOW))
      self.assertIn("the player picks one of 4: ", self.shown(LITTER, MID, MID))
      text = self.shown(SURPRISE, LOW, HIGH)
      self.assertIn(f"{FAELORD} (rule 0, fee 30, by chance), a random member of ", text)
      self.assertNotIn("None", text)
      self.assertIn(f"a draw picks one of 3: {OWLSEER} (rule 0, fee 10, weight 3 of 7)", self.shown(LOTS, LOW, LOW))
      text = self.shown(PRIME, PRIME_LEVEL, HIGH)
      self.assertIn(f"-> {GLIMMERWING} (level {PRIME_LEVEL}, rule 0", text)
      self.assertIn("the highest weight of 3: ", text)
      self.assertIn(f"{SCALEDRAKE} (rule 1, fee 24, weight 24, by chance)", text)
      # only one result, by chance: it is named; one that is sure needs no list
      self.assertIn(f"-> not known yet (level 1, odds 1, fee 24); the highest weight of 1: {SCALEDRAKE} ",
                    self.shown(PRIME, 1, HIGH))
      given = [record(PUPKIN, 3), record(PUPKIN, 3)]
      text = combination.preview_text(combination.preview(self.project, LITTER, given), given)
      self.assertIn(f"-> {SCALEDRAKE} (level 3, rule 1", text)
      self.assertNotIn("picks one", text)


class EditTests(ResultCase):
   """!Changing the chooser and the weights, and what follows a rename."""

   def test_chooser_and_weight(self) -> None:
      """!Setting and clearing them; the first match is refused while a rule needs an offer.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Chooser"):
         combination.set_result_chooser(doc, LITTER, "best")
      with doc.edit("Weight"):
         combination.set_weight(doc, LITTER, 0, str(WEIGHT))
      rules = combination.rules_of(self.method(LITTER))
      self.assertEqual((self.method(LITTER)["result_chooser"], rules[0]["weight"]), ("best", WEIGHT))
      with doc.edit("Weight"):
         combination.set_weight(doc, LITTER, 0, "")
      self.assertNotIn("weight", rules[0])
      for change in (lambda: combination.set_result_chooser(doc, LITTER, "first"),
                     lambda: combination.set_result_chooser(doc, LITTER, "nobody"),
                     lambda: combination.set_weight(doc, LITTER, 0, "no_such_name"),
                     lambda: combination.set_weight(doc, LITTER, 0, str(combination.limits()["weight"] + 1)),
                     lambda: combination.set_weight(doc, LITTER, len(rules), "2")):
         with self.assertRaises(DocumentError):
            with doc.edit("Refused"):
               change()
      self.compiles()

   def test_renames_follow_into_a_weight(self) -> None:
      """!A slot's role and a species field in a weight follow their renames.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Role"):
         combination.set_slot(doc, LOTS, 0, role="lead")
      with doc.edit("Field"):
         species_fields.rename_field(doc, "base_level", "origin")
      self.assertEqual(combination.rules_of(self.method(LOTS))[2]["weight"], "lead.level - result.origin")
      self.compiles()


class AltarTests(CombinationCase):
   """!A method that gives its first match offers its results (the commands), and the scripts' statements about them."""

   def test_commands(self) -> None:
      """!The altar offers its table's result and a second one by weight, and gives its first match again.
      @return None
      """
      base = ("battle", str(self.battle_json), "combine")
      for argv in (("set", ALTAR, "result_chooser", "random"),
                   ("rule", ALTAR, "add", "expression", "first.species", "--weight", str(WEIGHT)),
                   ("rule", ALTAR, "weight", "0", "result.level"),
                   ("rule", ALTAR, "pick", "0", "--choose", "every")):
         code, out = run_cli(*base, *argv)
         self.assertEqual(code, 0, out)
      m = combination.method(BattleProject.open(self.battle_json).structure, ALTAR)
      rules = combination.rules_of(m)
      self.assertEqual((m["result_chooser"], rules[0]["weight"], rules[0]["pick"], rules[1]["weight"]),
                       ("random", "result.level", {"choose": "every"}, WEIGHT))
      code, out = run_cli(*base, "preview", ALTAR, f"{BREEZLE}:{FIT_LEVEL}", f"{TIDEPUP}:{FIT_LEVEL}")
      self.assertEqual(code, 0, out)
      self.assertIn("a draw picks one of ", out)
      self.assertIn(f"{BREEZLE} (rule 1", out)
      # the first match again: refused until the weights and the pick of every member are gone
      self.assertNotEqual(run_cli(*base, "set", ALTAR, "result_chooser", "first")[0], 0)
      for argv in (("rule", ALTAR, "remove", "1"), ("rule", ALTAR, "weight", "0", ""), ("rule", ALTAR, "pick", "0"),
                   ("set", ALTAR, "result_chooser", "first")):
         code, out = run_cli(*base, *argv)
         self.assertEqual(code, 0, out)
      m = combination.method(BattleProject.open(self.battle_json).structure, ALTAR)
      self.assertNotIn("result_chooser", m)

   def test_script_statements(self) -> None:
      """!`combine options` and `combine option` name a method too: found, and followed on its rename.
      @return None
      """
      path = self.dir.joinpath(DATA, *SANDBOX_SCRIPTS)
      text = path.read_text(encoding="utf-8")
      for word in ("open", "preview", "run"):
         text = text.replace(f"combine {word} {ALTAR}", f"combine options {ALTAR}")
      path.write_text(text + f"\ncombine option {ALTAR}\n", encoding="utf-8")
      doc = self.project.structure
      self.assertGreaterEqual(len(combination.script_users(doc, ALTAR)), 2)
      with doc.edit("Rename"):
         combination.rename_method(doc, ALTAR, "union")
      self.assertIn("combine options union", self.scripts_text())
      self.assertIn("combine option union", self.scripts_text())


if __name__ == "__main__":
   unittest.main()
