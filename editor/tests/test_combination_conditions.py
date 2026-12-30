#!/usr/bin/env python3
"""!Tests for the combination methods' conditions in the studio: rules with a chance and recipes with conditions (the
editing calls, their text, the commands), the preview with context values, flags and variables, and the renames and
removal checks that follow a name after a slot role (`first.knows.MOVE`), in a recipe's condition and in a slot's
requirement. No Qt.

Uses the map sandbox as one game (sample_data.make_field_game): the Starter's merge_altar method.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import battle  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.structure import combination, field_expressions, species_fields, stats  # noqa: E402
from test_combination import (ALTAR, BREEZLE, FIT_LEVEL, GLIMMET, SPROUTLE, TIDEPUP,  # noqa: E402
                              CombinationCase, record, run_cli)

## A flag the tests' conditions read.
GATE = "flag.gate_open"
## A chance the tests state, and what it is out of.
CHANCE, OUT_OF = "first.level * 2", 64


class ConditionTests(CombinationCase):
   """!Chances, recipe conditions, the preview's state and what follows a rename."""

   def lead_rule(self, rule: dict[str, object]) -> None:
      """!Puts a rule before the altar's own.
      @param rule  the rule
      @return None
      """
      doc = self.project.structure
      with doc.edit("Rule"):
         combination.add_rule(doc, ALTAR, rule, 0)

   def rule(self) -> dict[str, object]:
      """!The altar's first rule.
      @return the live dict
      """
      return combination.rules_of(combination.method(self.project.structure, ALTAR))[0]

   def test_matcher_text(self) -> None:
      """!Matchers from text: names, any, values, numbers and conditions with commas inside brackets.
      @return None
      """
      got = combination.parse_matchers("Breezle, any, kin=3, type=Wind, when=min(level, 9) == 5 && knows.tap")
      self.assertEqual(got, ["Breezle", "any", {"kin": 3}, {"type": "Wind"},
                             {"when": "min(level, 9) == 5 && knows.tap"}])
      self.assertEqual(combination.parse_matchers(" , "), [])

   def test_state_text(self) -> None:
      """!A preview's state from text; a broken pair is refused.
      @return None
      """
      self.assertEqual(combination.parse_state("moon=full, hour=3, flag.gate_open=1, var.tally=5"),
                       ({"moon": "full", "hour": 3}, {"flag.gate_open": 1, "var.tally": 5}))
      self.assertEqual(combination.parse_state(""), ({}, {}))
      for bad in ("moon", "moon=", "=3", "flag.gate_open=yes"):
         with self.assertRaises(DocumentError):
            combination.parse_state(bad)

   def test_chance(self) -> None:
      """!A chance is stated, shown, previewed and taken back; a broken one is refused.
      @return None
      """
      doc, pair = self.project.structure, [record(BREEZLE, FIT_LEVEL), record(TIDEPUP, FIT_LEVEL)]
      self.lead_rule({"recipe": ["any", "any"], "result": SPROUTLE})
      with doc.edit("Chance"):
         combination.set_chance(doc, ALTAR, 0, CHANCE, OUT_OF)
      self.assertEqual(self.rule()["chance"], {"value": CHANCE, "out_of": OUT_OF})
      self.assertEqual(combination.rule_text(self.rule()),
                       f"recipe any + any -> {SPROUTLE} chance {CHANCE} in {OUT_OF}")
      p = combination.preview(self.project, ALTAR, pair)
      self.assertEqual((p["species"], p["chance"], p["chances"]), (GLIMMET, True, [0]))
      self.assertIn("by chance rule 0 instead", combination.preview_text(p, pair))
      with self.assertRaises(DocumentError), doc.edit("Broken"):
         combination.set_chance(doc, ALTAR, 0, "nothing.here")
      with doc.edit("The engine's default"):
         combination.set_chance(doc, ALTAR, 0, "30", combination.out_of_limits()[0])
      self.assertEqual(self.rule()["chance"], {"value": "30"})
      with doc.edit("Only this rule"):
         combination.remove_rule(doc, ALTAR, 1)
      p = combination.preview(self.project, ALTAR, pair)
      self.assertEqual((p["status"], p["species"], p["rule"]), ("ok", None, None))
      self.assertIn("only by chance", combination.preview_text(p, pair))
      with doc.edit("Always"):
         combination.set_chance(doc, ALTAR, 0, "")
      self.assertNotIn("chance", self.rule())

   def test_preview_state(self) -> None:
      """!A condition over a flag reads the preview's state.
      @return None
      """
      self.lead_rule({"recipe": ["any", {"when": f"{GATE} && has_type.water"}], "result": SPROUTLE})
      pair = [record(BREEZLE, FIT_LEVEL), record(TIDEPUP, FIT_LEVEL)]
      self.assertEqual(combination.preview(self.project, ALTAR, pair)["species"], GLIMMET)
      self.assertEqual(combination.preview(self.project, ALTAR, pair, None, {GATE: 1})["species"], SPROUTLE)

   def test_renames_follow(self) -> None:
      """!Moves, stats, types, species and flags follow after a slot role, in a recipe's condition and in a
      requirement; removals are refused while one reads them.
      @return None
      """
      doc = self.project.structure
      compiled, _error = self.project.compile()
      move, stat = compiled["names"]["moves"][0], compiled["stats"][0]["name"]
      word = engine_word(move)
      self.lead_rule({"recipe": ["any", {"when": f"knows.{word} && has_type.water && species != sp.breezle"}],
                      "result": SPROUTLE,
                      "when": f"first.knows.{word} && second.stat.{stat} > 1 && first.has_type.wind && {GATE}",
                      "chance": {"value": f"first.stat_genes.{stat} + 1"}})
      with doc.edit("Requirement"):
         combination.set_slot(doc, ALTAR, 1, requires=f"level >= 5 && type != type.wind && stat.{stat} > 0")
      d = battle.merged(doc)
      self.assertEqual(len(field_expressions.follow_move(d, move, None)), 2)
      self.assertEqual(len(field_expressions.follow_stat(d, stat, None)), 3)
      with doc.edit("Rename"):
         d = battle.merged(doc)
         field_expressions.follow_move(d, move, "New Move")
         field_expressions.follow_stat(d, stat, "vim")
         field_expressions.follow_game_ref(d, "flag", "gate_open", "gate_shut")
         combination.follow_entry(d, "types", "Wind", "Gale")
         combination.follow_entry(d, "species", BREEZLE, "Zephyr")
      rule = self.rule()
      self.assertEqual(rule["recipe"][1]["when"], "knows.new_move && has_type.water && species != sp.zephyr")
      self.assertEqual(rule["when"], "first.knows.new_move && second.stat.vim > 1 && first.has_type.gale && "
                                     "flag.gate_shut")
      self.assertEqual(rule["chance"]["value"], "first.stat_genes.vim + 1")
      slot = combination.slots_of(combination.method(doc, ALTAR))[1]
      self.assertEqual(slot["requires"], "level >= 5 && type != type.gale && stat.vim > 0")

   def test_whole_renames(self) -> None:
      """!The pages' own renames keep data whose conditions read the renamed names compiling.
      @return None
      """
      doc = self.project.structure
      compiled, _error = self.project.compile()
      stat = compiled["stats"][1]["name"]
      field = species_fields.field_names(doc)[0]
      self.lead_rule({"recipe": ["any", {"when": f"species.{field} >= 0 && stat.{stat} > 0"}], "result": SPROUTLE,
                      "when": f"first.stat.{stat} > 0 && first.{field} >= 0"})
      with doc.edit("Rename stat"):
         stats.rename_stat(doc, stat, "vim")
      with doc.edit("Rename field"):
         species_fields.rename_field(doc, field, "renamed")
      self.compiles()
      self.assertEqual(self.rule()["when"], "first.stat.vim > 0 && first.renamed >= 0")
      self.assertEqual(self.rule()["recipe"][1]["when"], "species.renamed >= 0 && stat.vim > 0")

   def test_list_role_follows(self) -> None:
      """!A list role's elements follow its rename, bare in a condition and after a slot role.
      @return None
      """
      d = {"combine_methods": [{"name": "m", "inputs": {"slots": [{"role": "a", "requires": "marks.0 > 1"}]},
                                "results": [{"when": "a.marks.2 == marksman", "expression": "a.species"}]}]}
      self.assertEqual(len(field_expressions.follow_role(d, "marks", None)), 2)
      field_expressions.follow_role(d, "marks", "badges")
      m = d["combine_methods"][0]
      self.assertEqual(m["inputs"]["slots"][0]["requires"], "badges.0 > 1")
      self.assertEqual(m["results"][0]["when"], "a.badges.2 == marksman")

   def test_commands(self) -> None:
      """!`rule add` with a condition and a chance, `rule chance`, and a preview with a flag.
      @return None
      """
      head = ("battle", str(self.battle_json), "combine")
      code, text = run_cli(*head, "rule", ALTAR, "add", "recipe", "any,when=min(level, 9) >= 6", SPROUTLE,
                           "--chance", CHANCE, "--out-of", str(OUT_OF))
      self.assertEqual(code, 0, text)
      code, text = run_cli(*head, "rule", ALTAR, "move", "1", "up")
      self.assertEqual(code, 0, text)
      _code, text = run_cli(*head, "show", ALTAR)
      self.assertIn(f"rule 0: recipe any + when min(level, 9) >= 6 -> {SPROUTLE} chance {CHANCE} in {OUT_OF}", text)
      code, text = run_cli(*head, "rule", ALTAR, "chance", "0", "")
      self.assertEqual(code, 0, text)
      code, text = run_cli(*head, "preview", ALTAR, f"{BREEZLE}:{FIT_LEVEL}", f"{TIDEPUP}:{FIT_LEVEL}",
                           "--context", f"{GATE}=1")
      self.assertEqual(code, 0, text)
      self.assertIn(f"-> {SPROUTLE}", text)


def engine_word(name: str) -> str:
   """!A name as the expressions write it.
   @param name  a display name
   @return its lower-case identifier
   """
   return str(field_expressions._bc().ident(name)).lower()


if __name__ == "__main__":
   unittest.main()
