#!/usr/bin/env python3
"""!Tests for the battle context in the studio (engine D-51): core.structure.battle_context (the structure's
"battle_context" names, the clock's default periods, a world's lists copied and checked), the names effect logic
then compares with (core.logic.name_lists(), a compile), the recruit rate addend (core.structure.recruit), and the
`battle FILE context ...` and `recruit item --rate` commands. No Qt.

Uses a copy of the engine's Starter sample (test_battle.BattleTestCase): it names three battle kinds and takes its
periods from the transformation's time_of_day; the engine's map test world gives the world lists.
"""
from __future__ import annotations

import io
import json
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.cli.main import main as cli  # noqa: E402
from capsule_studio.core import engine, logic  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.structure import battle_context, recruit  # noqa: E402
from test_battle import BattleTestCase  # noqa: E402

## A world manifest's lists (the engine's map test world's shape).
WORLD = {"schema": "capsule.world/1", "encounter_methods": [{"name": "walk"}, {"name": "swim"}],
         "map_kinds": ["square", "grounds"]}


def run_cli(*argv: str) -> tuple[int, str]:
   """!Runs the CLI.
   @param argv  arguments
   @return (exit status, stdout + stderr)
   """
   out, err = io.StringIO(), io.StringIO()
   with redirect_stdout(out), redirect_stderr(err):
      try:
         code = cli(list(argv))
      except SystemExit as e:
         code = int(e.code or 0)
   return code, out.getvalue() + err.getvalue()


class BattleContextTests(BattleTestCase):
   """!The structure's battle_context section."""

   def test_lists_and_defaults(self) -> None:
      """!The engine's lists; the sample's battle kinds; the periods default to the transformation's.
      @return None
      """
      doc = self.project.structure
      self.assertEqual(battle_context.lists(), list(engine.tool("battle_compiler").BATTLE_CONTEXT_LISTS))
      self.assertEqual(battle_context.names(doc, "battle_kinds"), ["unowned", "rival", "exhibition"])
      self.assertEqual(battle_context.names(doc, "times_of_day"), battle_context.clock_periods(doc))
      self.assertFalse(battle_context.is_given(doc, "times_of_day"))
      self.assertEqual(battle_context.names(doc, "map_kinds"), [])
      self.assertIn("(the transformation's)", "\n".join(battle_context.lines(doc)))
      with self.assertRaises(DocumentError):
         battle_context.names(doc, "nope")

   def test_edits_reach_the_logic(self) -> None:
      """!A list set is one undo step, its names reach the effect catalog; a bad one is refused; clear takes it out.
      @return None
      """
      doc, p = self.project.structure, self.project
      with doc.edit("Battle context map_kinds"):
         battle_context.set_names(doc, "map_kinds", ["meadow", "deep"])
      self.assertEqual(doc.data["battle_context"]["map_kinds"], ["meadow", "deep"])
      self.assertEqual(logic.name_lists(p)["map_kinds"], ["meadow", "deep"])
      self.assertIn("deep", logic.catalog(p).ids["map_kinds"])
      doc.undo()
      self.assertNotIn("map_kinds", doc.data["battle_context"])
      with self.assertRaises(DocumentError):
         with doc.edit("Battle context battle_kinds"):
            battle_context.set_names(doc, "battle_kinds", ["a", "a"])
      self.assertEqual(battle_context.names(doc, "battle_kinds"), ["unowned", "rival", "exhibition"])
      # the Dusk Orb's logic names evening and night: a list without them is refused, one with them goes through
      with self.assertRaises(DocumentError):
         with doc.edit("Battle context times_of_day"):
            battle_context.set_names(doc, "times_of_day", ["light", "dark"])
      periods = battle_context.clock_periods(doc) + ["midnight"]
      with doc.edit("Battle context times_of_day"):
         battle_context.set_names(doc, "times_of_day", periods)
      self.assertEqual(logic.name_lists(p)["times_of_day"], periods)
      with doc.edit("Clear battle context times_of_day"):
         battle_context.set_names(doc, "times_of_day", None)
      self.assertEqual(battle_context.names(doc, "times_of_day"), battle_context.clock_periods(doc))
      self.assertIsNone(p.error_now())

   def test_renames_follow_into_the_logic(self) -> None:
      """!A name renamed in its place rewrites the logic naming it and the plugins' data (their rename hooks see the
      list's key), all one undo step; a used name cannot be taken out; uses() says where.
      @return None
      """
      doc, p = self.project.structure, self.project
      self.assertTrue(any("Dusk Orb" in w for w in battle_context.uses(doc, "battle_kinds", "unowned")))
      self.assertEqual(battle_context.uses(doc, "battle_kinds", "rival"), [])
      seen = []

      def hook(change: object) -> list[str]:
         """!Records the change, names the place."""
         seen.append((change.kind, change.old, change.new))
         return ["notes: kind"] if change.old in ("unowned", "wild") else []

      p.rename_hooks = [("acme.notes", hook)]
      with doc.edit("Battle context battle_kinds"):
         followed = battle_context.set_names(doc, "battle_kinds", ["wild", "rival", "exhibition"])
      self.assertIn(("battle_kinds", "unowned", "wild"), seen)
      self.assertIn("acme.notes: notes: kind", followed)
      text = p.effect_source("effects/items.ceffect").text
      self.assertIn("field.battle_kind == wild", text)
      self.assertNotIn("field.battle_kind == unowned", text)
      self.assertIsNone(p.error_now())
      doc.undo()
      self.assertEqual(battle_context.names(doc, "battle_kinds"), ["unowned", "rival", "exhibition"])
      self.assertIn("field.battle_kind == unowned", p.effect_source("effects/items.ceffect").text)
      # taking a used name out is refused, naming the user; an unused one goes
      with self.assertRaises(DocumentError) as ctx:
         with doc.edit("Battle context battle_kinds"):
            battle_context.set_names(doc, "battle_kinds", ["rival", "exhibition"])
      self.assertIn("'unowned' is still used by", str(ctx.exception))
      self.assertIn("Dusk Orb", str(ctx.exception))
      with self.assertRaises(DocumentError):   # the hook's place counts too
         with doc.edit("Clear battle context battle_kinds"):
            battle_context.set_names(doc, "battle_kinds", None)
      with doc.edit("Battle context battle_kinds"):
         battle_context.set_names(doc, "battle_kinds", ["unowned", "exhibition"])
      p.rename_hooks = []
      # the periods' default: a rename writes the list, and the logic follows
      with doc.edit("Rename times_of_day evening"):
         battle_context.rename(doc, "times_of_day", "evening", "dusk")
      self.assertEqual(doc.data["battle_context"]["times_of_day"], ["morning", "day", "dusk", "night"])
      self.assertIn("field.time_of_day == dusk", p.effect_source("effects/items.ceffect").text)
      self.assertIsNone(p.error_now())
      for bad in (("nope", "x"), ("dusk", ""), ("dusk", "night")):
         with self.assertRaises(DocumentError):
            with doc.edit("Rename"):
               battle_context.rename(doc, "times_of_day", *bad)
      self.assertEqual(battle_context.renamed_pair(["a", "b"], ["a", "c"]), ("b", "c"))
      self.assertIsNone(battle_context.renamed_pair(["a", "b"], ["b", "a"]))
      self.assertIsNone(battle_context.renamed_pair(["a", "b"], ["a"]))

   def test_world(self) -> None:
      """!from_world() copies the world's lists in its order; check_world() names a difference.
      @return None
      """
      doc = self.project.structure
      with doc.edit("Battle context from the world"):
         self.assertEqual(battle_context.from_world(doc, WORLD), ["encounter_methods", "map_kinds"])
      self.assertEqual(battle_context.names(doc, "encounter_methods"), ["walk", "swim"])
      self.assertEqual(battle_context.check_world(doc, WORLD), [])
      other = {**WORLD, "map_kinds": ["grounds", "square"]}
      self.assertEqual(len(battle_context.check_world(doc, other)), 1)
      with doc.edit("Battle context from the world"):
         self.assertEqual(battle_context.from_world(doc, WORLD), [])

   def test_recruit_rate(self) -> None:
      """!`recruit holder BONUS rate N;` written and read back; the preview's rate_bonus input moves the odds.
      @return None
      """
      p = self.project
      with p.battle.edit("Recruit logic"):
         recruit.set_recruit_logic(p, "Orb", 6, rate=20)
      self.assertEqual((recruit.recruit_bonus(p, "Orb"), recruit.recruit_rate(p, "Orb")), ("6", "20"))
      with p.battle.edit("Recruit logic"):
         recruit.set_recruit_logic(p, "Orb", 6)
      self.assertIsNone(recruit.recruit_rate(p, "Orb"))
      lo, hi = recruit.rate_bonus_range()
      with self.assertRaises(DocumentError):
         with p.battle.edit("Recruit logic"):
            recruit.set_recruit_logic(p, "Orb", 6, rate=hi + 1)
      self.assertEqual(recruit.PREVIEW_DEFAULTS[recruit.RATE_BONUS_INPUT], 0)
      base = {"recruit_rate": 40, "bonus": 5, "target_hp": 20, "target_max_hp": 40}
      plain = recruit.odds(p, base)["chance"]
      heavier = recruit.odds(p, {**base, recruit.RATE_BONUS_INPUT: hi})["chance"]
      self.assertGreater(heavier, plain)
      # the rate at 0: the bonus alone
      self.assertEqual(recruit.odds(p, {**base, recruit.RATE_BONUS_INPUT: lo})["chance"], 5)


class BattleContextCommandTests(BattleTestCase):
   """!`battle FILE context ...` and `recruit item --rate`."""

   def test_commands(self) -> None:
      """!show, set, clear, from-world, check; recruit item with a rate.
      @return None
      """
      b = str(self.dir / "battle.json")
      code, out = run_cli("battle", b, "context", "show")
      self.assertEqual(code, 0, out)
      self.assertIn("battle_kinds (field.battle_kind): unowned, rival, exhibition", out)
      self.assertEqual(run_cli("battle", b, "context", "set", "battle_kinds", "unowned", "rival", "exhibition",
                               "roaming")[0], 0)
      self.assertIn("roaming", json.loads((self.dir / "structure.json").read_text(encoding="utf-8"))
                    ["battle_context"]["battle_kinds"])
      with tempfile.TemporaryDirectory() as tmp:
         world = Path(tmp) / "world.json"
         world.write_text(json.dumps(WORLD), encoding="utf-8")
         code, out = run_cli("battle", b, "context", "from-world", str(world))
         self.assertEqual(code, 0, out)
         self.assertIn("encounter_methods", out)
         self.assertEqual(run_cli("battle", b, "context", "check", str(world))[0], 0)
         self.assertEqual(run_cli("battle", b, "context", "set", "map_kinds", "grounds")[0], 0)
         code, out = run_cli("battle", b, "context", "check", str(world))
         self.assertEqual(code, 1, out)
      self.assertEqual(run_cli("battle", b, "context", "clear", "map_kinds")[0], 0)
      code, out = run_cli("battle", b, "context", "show")
      self.assertIn("map_kinds (field.map_kind): none", out)
      self.assertEqual(run_cli("battle", b, "context", "set", "battle_kinds", "x", "x")[0], 1)   # refused
      # renames follow into the logic; uses says where; a used name cannot go
      code, out = run_cli("battle", b, "context", "uses", "battle_kinds", "unowned")
      self.assertEqual(code, 0, out)
      self.assertIn("Dusk Orb", out)
      code, out = run_cli("battle", b, "context", "rename", "battle_kinds", "unowned", "wild")
      self.assertEqual(code, 0, out)
      self.assertIn("1 place(s) followed", out)
      self.assertIn("field.battle_kind == wild", (self.dir / "effects" / "items.ceffect").read_text(encoding="utf-8"))
      code, out = run_cli("battle", b, "context", "set", "battle_kinds", "rival")
      self.assertEqual(code, 1, out)
      self.assertIn("'wild' is still used by", out)
      code, out = run_cli("battle", b, "context", "uses", "battle_kinds", "rival")
      self.assertIn("nothing uses", out)
      code, out = run_cli("battle", b, "recruit", "item", "Orb", "5", "--rate", "15")
      self.assertEqual(code, 0, out)
      code, out = run_cli("battle", b, "recruit", "show")
      self.assertIn("Orb (bonus 5, rate 15)", out)


if __name__ == "__main__":
   unittest.main()
