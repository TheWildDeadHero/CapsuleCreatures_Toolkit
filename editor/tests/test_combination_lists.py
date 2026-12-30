#!/usr/bin/env python3
"""!Tests for the lists a combination's result inherits besides its moves in the studio: adding, changing, ordering and
removing them, their texts, the preview of what they offer, the renames that follow into them (a slot's role, a record
role), the refused removals, and the commands. No Qt.

Uses a copy of the engine's fixture of lists (tests/data/combine_lists) and, for a method without any, the map sandbox
as one game (sample_data.make_field_game).
"""
from __future__ import annotations

import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import engine  # noqa: E402
from capsule_studio.core.battle import BattleProject  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.structure import combination, record as record_model  # noqa: E402
from test_combination import ALTAR, CombinationCase, record, run_cli  # noqa: E402

## The engine's fixture, from its root.
FIXTURE = ("tests", "data", "combine_lists", "battle.json")
## The fixture it shares its ruleset and base logic with (`../combine/...`).
SHARED = "combine"
## Its methods: the player's lists, the genes of one input, the skills of one input.
BLEND, TRAITS, STUDY = "blend", "traits", "study"
## Its record roles: a list of values, the amounts beside it, counters, and the per-stat one.
SKILL, POINTS, AFFINITY, GENES = "skill", "skill_points", "affinity", "stat_genes"
## Elements of skill, and of a per-stat role in the fixture.
SKILLS, STATS = 3, 5
## The inputs' level.
LEVEL = 10


class ListCase(unittest.TestCase):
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
      self.dir = Path(tempfile.mkdtemp(prefix="capsule_lists_"))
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

   def lists(self, name: str) -> list[dict[str, Any]]:
      """!A method's lists.
      @param name  its name
      @return the live dicts
      """
      return combination.lists_of(combination.method(self.project.structure, name))

   def compiles(self) -> None:
      """!Asserts the battle data and its logic compile.
      @return None
      """
      compiled, error = self.project.compile()
      self.assertIsNotNone(compiled, error)


class ReadTests(ListCase):
   """!Choices, texts and previews."""

   def test_choices(self) -> None:
      """!The roles a list can be, the amounts beside one, the entries' names.
      @return None
      """
      doc = self.project.structure
      roles = combination.list_roles(doc)
      self.assertEqual((roles[SKILL], roles[GENES]), (SKILLS, STATS))
      self.assertNotIn("species", roles)
      self.assertEqual(combination.amount_roles(doc, SKILL), [POINTS])
      self.assertEqual(combination.amount_roles(doc, GENES), [])
      self.assertTrue(combination.is_per_stat(GENES) and not combination.is_per_stat(SKILL))
      self.assertNotIn("texts", combination.list_name_words())
      self.assertIn("best", combination.expression_words()["entry"])

   def test_texts(self) -> None:
      """!A list as a line and the names from text.
      @return None
      """
      text = "\n".join(combination.show_lines(self.project.structure, TRAITS))
      self.assertIn(f"list {GENES}: random picks 2 from b", text)
      self.assertIn(f"list {AFFINITY} (places): ordered picks as many as fit, amount if(entry.count > 1, entry.sum, -1)"
                    ", its own emptied", text)
      self.assertIn(f"list {SKILL} with {POINTS}: player picks 2",
                    "\n".join(combination.show_lines(self.project.structure, BLEND)))
      for given in ("moves", ["Red", "Blue"], ["Red"], None):
         self.assertEqual(combination.parse_names(combination.names_text(given)), given)

   def test_preview(self) -> None:
      """!What the lists offer; a typed species has none of the custom ones.
      @return None
      """
      a = {**record("Pixlet", LEVEL), SKILL: [1, 2, 0], POINTS: [30, 100, 0]}
      b = {**record("Pupkin", LEVEL), SKILL: [2, 9, 0], POINTS: [100, 30, 0]}
      p = combination.preview(self.project, BLEND, [a, b])
      self.assertIn("; skill (player picks 2): Blaze 20, Frost 105, 9 20", combination.preview_text(p, [a, b]))
      a, b = record("Pixlet", LEVEL), record("Pupkin", LEVEL)
      self.assertNotIn(SKILL, combination.preview_text(combination.preview(self.project, BLEND, [a, b]), [a, b]))


class EditTests(ListCase):
   """!The helpers and what follows."""

   def test_edit(self) -> None:
      """!Add, change, order, remove; a default leaves its key out; the section goes with its last list.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Lists"):
         combination.remove_list(doc, STUDY, SKILL)
      self.assertNotIn("lists", combination.method(doc, STUDY))
      with doc.edit("Lists"):
         combination.add_list(doc, STUDY, SKILL)
         combination.add_list(doc, STUDY, GENES)
         combination.set_list(doc, STUDY, SKILL, amounts=POINTS, limit=1, chooser="player", fill=False,
                              amount="entry.best / 2", names=["Blaze"], **{"from": "b"})
      self.assertEqual(self.lists(STUDY)[0], {"role": SKILL, "amounts": POINTS, "limit": 1, "chooser": "player",
                                              "fill": False, "amount": "entry.best / 2", "names": ["Blaze"],
                                              "from": "b"})
      with doc.edit("Lists"):
         combination.set_list(doc, STUDY, SKILL, amounts=None, limit=0, chooser="ordered", fill=True, amount="",
                              names=None, **{"from": None})
         combination.move_list(doc, STUDY, GENES, -1)
         combination.move_list(doc, STUDY, GENES, -1)   # the first one already
      self.assertEqual(self.lists(STUDY), [{"role": GENES}, {"role": SKILL}])
      self.compiles()

   def test_refused(self) -> None:
      """!Roles that are no list or used already, too many lists, unknown parts, what the engine refuses.
      @return None
      """
      doc = self.project.structure
      for words, change in (("list", lambda: combination.add_list(doc, STUDY, "species")),
                            ("already", lambda: combination.add_list(doc, BLEND, POINTS)),
                            ("no list", lambda: combination.remove_list(doc, STUDY, GENES)),
                            ("unknown list part", lambda: combination.set_list(doc, STUDY, SKILL, colour=1)),
                            ("another custom role", lambda: combination.set_list(doc, STUDY, SKILL, amounts=AFFINITY)),
                            ("limit", lambda: combination.set_list(doc, STUDY, SKILL, limit=SKILLS + 1)),
                            ("amount", lambda: combination.set_list(doc, STUDY, SKILL, amount="entry.most"))):
         with self.assertRaisesRegex(DocumentError, words):
            with doc.edit("Lists"):
               change()
      self.compiles()

   def test_renames(self) -> None:
      """!A slot's role and a record role are followed; a role a list needs is not removed.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Amount"):
         combination.set_list(doc, STUDY, SKILL, amount="entry.value + b.level")
      with doc.edit("Slot"):
         places = combination.set_slot(doc, STUDY, 1, role="teacher")
      self.assertTrue(any("list skill from" in p for p in places), places)
      self.assertEqual((self.lists(STUDY)[0]["from"], self.lists(STUDY)[0]["amount"]),
                       ("teacher", "entry.value + teacher.level"))
      for role in (SKILL, POINTS):
         with self.assertRaisesRegex(DocumentError, "still used by"):
            with doc.edit("Role"):
               record_model.remove_role(doc, role)
      with doc.edit("Role"):
         record_model.rename_role(doc, SKILL, "art")
         record_model.rename_role(doc, POINTS, "art_points")
      self.assertEqual((self.lists(BLEND)[0]["role"], self.lists(BLEND)[0]["amounts"]), ("art", "art_points"))
      self.compiles()


class CommandTests(CombinationCase):
   """!The commands, on a method that had no list."""

   def test_commands(self) -> None:
      """!The altar's result inherits genes; the wrong forms are refused.
      @return None
      """
      base = ("battle", str(self.battle_json), "combine")
      for argv in (("lists", ALTAR, "add", GENES, "--limit", "2", "--chooser", "player", "--from", "second"),
                   ("lists", ALTAR, "set", GENES, "--amount", "entry.sum / 2", "--fill", "off")):
         code, out = run_cli(*base, *argv)
         self.assertEqual(code, 0, out)
      m = combination.method(BattleProject.open(self.battle_json).structure, ALTAR)
      self.assertEqual(combination.lists_of(m), [{"role": GENES, "limit": 2, "chooser": "player", "from": "second",
                                                  "amount": "entry.sum / 2", "fill": False}])
      self.assertIn(f"list {GENES}: player picks 2 from second", run_cli(*base, "show", ALTAR)[1])
      for argv in (("lists", ALTAR, "move", GENES), ("lists", ALTAR, "remove", GENES, "--limit", "1"),
                   ("lists", ALTAR, "add", GENES), ("lists", ALTAR, "set", GENES, "--from", "nobody")):
         self.assertNotEqual(run_cli(*base, *argv)[0], 0, argv)
      for argv in (("lists", ALTAR, "move", GENES, "up"), ("lists", ALTAR, "remove", GENES)):
         code, out = run_cli(*base, *argv)
         self.assertEqual(code, 0, out)
      self.assertNotIn("lists", combination.method(BattleProject.open(self.battle_json).structure, ALTAR))


if __name__ == "__main__":
   unittest.main()
