#!/usr/bin/env python3
"""!D-36 §3.2 F2: core.map_field's map kinds and fade rules on the map sandbox laid out as one game
(sample_data.make_field_game): the world's kinds (added, renamed with the maps and the rules following, a removal
refused while used), a map's kind (refused when the world lacks it), the fade rules (added, set, moved, removed, the
defaults left out of the file), the engine's compile of the result, and the `map-field ... map-kind / rule / map MAP
kind` commands. No Qt. Skipped with an engine before the map kinds (its map compiler has no map_kinds()).
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import engine, map_field  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
import test_field_actions as base  # noqa: E402   (a module, so its tests are not collected here again)

## The kinds the tests declare.
TOWN, CAVERN = "town", "cavern"
## A fade rule's sides and colours (core.map_field.RULE_SIDES, RULE_COLORS).
FROM, TO, OUT, IN = "from", "to", "out", "in"
## The colours (the engine's FADE_COLORS: the default first).
BLACK, WHITE = "black", "white"
## The rule moves.
UP, DOWN = -1, 1


def have_map_kinds() -> str | None:
   """!Why the tests cannot run, or None.
   @return the reason
   """
   try:
      mc = engine.tool("map_compiler")
   except Exception as e:   # EngineNotFound, ImportError
      return str(e)
   if not hasattr(mc, "map_kinds"):
      return "the engine in use has no map kinds (D-36 §3.2 F2a)"
   return None


@unittest.skipIf(have_map_kinds() is not None, f"{have_map_kinds()}")
class MapKindTests(base.FieldGameCase):
   """!The world's map kinds and fade rules; a map's kind."""

   def declare(self, w: object) -> None:
      """!Declares the two kinds and gives the cave the cavern kind.
      @param w  the world's Project
      @return None
      """
      with w.world.edit("kinds"):
         map_field.add_name(w, map_field.MAP_KINDS_KEY, TOWN)
         map_field.add_name(w, map_field.MAP_KINDS_KEY, CAVERN)
      cave = w.map(base.CAVE)
      with cave.edit("kind"):
         map_field.set_map_kind(cave, w.world, CAVERN)

   def test_limits(self) -> None:
      """!The engine's limits and colours.
      @return None
      """
      mc = engine.tool("map_compiler")
      self.assertEqual(map_field.max_map_kinds(), mc.MAX_MAP_KINDS)
      self.assertEqual(map_field.max_fade_rules(), mc.MAX_FADE_RULES)
      self.assertEqual(map_field.fade_colors(), [BLACK, WHITE])
      w = self.world()
      self.assertEqual((map_field.map_kinds(w.world), map_field.fade_rules(w.world)), ([], []))

   def test_kinds_and_map_kind(self) -> None:
      """!Kinds declared, a map's kind set and cleared, a kind the world lacks refused.
      @return None
      """
      w = self.world()
      self.declare(w)
      cave = w.map(base.CAVE)
      self.assertEqual(map_field.map_kinds(w.world), [TOWN, CAVERN])
      self.assertEqual(map_field.map_kind(cave), CAVERN)
      self.assertEqual(map_field.map_kind_users(w, CAVERN), [base.CAVE])
      with self.assertRaises(DocumentError):
         with cave.edit("bad"):
            map_field.set_map_kind(cave, w.world, "nowhere")
      self.assertEqual(map_field.map_kind(cave), CAVERN)   # the refused edit rolled back
      self.assertIsNone(w.validate())
      with cave.edit("none"):
         map_field.set_map_kind(cave, w.world, None)
      self.assertNotIn(map_field.MAP_KIND_KEY, cave.data)

   def test_rules(self) -> None:
      """!Rules added (white both ways), set (a default goes), moved and removed; the engine compiles them.
      @return None
      """
      w = self.world()
      self.declare(w)
      with w.world.edit("rules"):
         self.assertEqual(map_field.add_fade_rule(w.world), 0)
         self.assertEqual(map_field.add_fade_rule(w.world), 1)
      self.assertEqual(map_field.fade_rules(w.world), [{OUT: WHITE, IN: WHITE}] * 2)
      with w.world.edit("set"):
         map_field.set_fade_rule(w.world, 0, FROM, TOWN)
         map_field.set_fade_rule(w.world, 0, TO, CAVERN)
         map_field.set_fade_rule(w.world, 0, IN, BLACK)   # the default: left out
         map_field.set_fade_rule(w.world, 1, TO, TOWN)
      self.assertEqual(map_field.fade_rules(w.world), [{FROM: TOWN, TO: CAVERN, OUT: WHITE},
                                                       {TO: TOWN, OUT: WHITE, IN: WHITE}])
      for bad in (lambda: map_field.set_fade_rule(w.world, 0, FROM, "nowhere"),
                  lambda: map_field.set_fade_rule(w.world, 0, OUT, "grey"),
                  lambda: map_field.set_fade_rule(w.world, 0, "over", WHITE),
                  lambda: map_field.set_fade_rule(w.world, 2, OUT, WHITE)):
         with self.assertRaises(DocumentError):
            with w.world.edit("bad"):
               bad()
      self.assertIsNone(w.validate())
      self.assertEqual(len(engine.tool("map_compiler").fade_rules(w.world.data)), 2)
      with w.world.edit("move"):
         self.assertEqual(map_field.move_fade_rule(w.world, 1, UP), 0)
         self.assertEqual(map_field.move_fade_rule(w.world, 0, UP), 0)   # the first stays first
      self.assertEqual(map_field.fade_rules(w.world)[0][TO], TOWN)
      with w.world.edit("move back"):
         self.assertEqual(map_field.move_fade_rule(w.world, 0, DOWN), 1)
      with w.world.edit("remove"):
         map_field.remove_fade_rule(w.world, 1)
         map_field.remove_fade_rule(w.world, 0)
      self.assertNotIn(map_field.RULES_KEY, w.world.data)   # no rules: the key goes
      self.assertTrue(any("map kinds: town, cavern" in line for line in map_field.lines(w)))

   def test_rename_and_remove(self) -> None:
      """!A rename rewrites the maps and the rules; a removal is refused while a map or a rule names the kind.
      @return None
      """
      w = self.world()
      self.declare(w)
      with w.world.edit("rule"):
         map_field.add_fade_rule(w.world)
         map_field.set_fade_rule(w.world, 0, TO, CAVERN)
      with w.world.edit("rename"):
         followed = map_field.rename_name(w, map_field.MAP_KINDS_KEY, CAVERN, "grotto")
      self.assertEqual(followed, [base.CAVE])
      self.assertEqual(map_field.map_kind(w.map(base.CAVE)), "grotto")
      self.assertEqual(map_field.fade_rules(w.world)[0][TO], "grotto")
      self.assertEqual(map_field.map_kind_users(w, "grotto"), [base.CAVE, "fade rule 1"])
      with self.assertRaises(DocumentError):
         with w.world.edit("remove"):
            map_field.remove_name(w, map_field.MAP_KINDS_KEY, "grotto")
      with w.world.edit("rename town"):   # no rules or maps name it: nothing follows, no rule list written
         self.assertEqual(map_field.rename_name(w, map_field.MAP_KINDS_KEY, TOWN, "village"), [])
      with w.world.edit("remove village"):
         map_field.remove_name(w, map_field.MAP_KINDS_KEY, "village")
      self.assertEqual(map_field.map_kinds(w.world), ["grotto"])
      self.assertIsNone(w.validate())

   def test_cli(self) -> None:
      """!`map-field WORLD map-kind / rule / map MAP kind`.
      @return None
      """
      f = str(self.dir / base.DATA / "world.json")
      for argv in (("map-kind", "add", TOWN), ("map-kind", "add", CAVERN), ("map", base.CAVE, "kind", CAVERN),
                   ("rule", "add"), ("rule", "set", "1", TO, CAVERN), ("rule", "add"),
                   ("rule", "set", "2", IN, BLACK), ("rule", "move", "2", "up")):
         code, out = base.run_cli("map-field", f, *argv)
         self.assertEqual(code, 0, f"{argv}: {out}")
      self.assertNotEqual(base.run_cli("map-field", f, "map", base.CAVE, "kind", "nowhere")[0], 0)
      self.assertNotEqual(base.run_cli("map-field", f, "rule", "set", "1", FROM, "nowhere")[0], 0)
      code, out = base.run_cli("map-field", f, "list")
      self.assertEqual(code, 0)
      self.assertIn("fade rule 1: any -> any, out white, in black", out)
      self.assertIn(f"fade rule 2: any -> {CAVERN}, out white, in white", out)
      self.assertIn(f"kind {CAVERN}", out)
      self.assertEqual(base.run_cli("map-field", f, "rule", "remove", "1")[0], 0)
      w = self.world()
      self.assertEqual(map_field.fade_rules(w.world), [{TO: CAVERN, OUT: WHITE, IN: WHITE}])
      self.assertEqual(map_field.map_kind(w.map(base.CAVE)), CAVERN)


if __name__ == "__main__":
   unittest.main()
