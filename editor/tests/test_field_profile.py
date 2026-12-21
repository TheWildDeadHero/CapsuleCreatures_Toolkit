#!/usr/bin/env python3
"""!D-36 §3.2 F1: core/field_profile.py on a sample project: the engine's default and its rows, creating the game's
own profile (written and named in the project), the tree's edits by path (items, choices, branches, conditions,
moves, removal) and the build's check of the result. F2: the fade's style, numbers and switches, and every warp
field (set to the engine's own warp test profile's, then cleared). Skipped with an engine before the field profile
(F2's tests: before its fade and warp)."""
from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from capsule_studio.core import engine, field_profile as fp, project  # noqa: E402
from capsule_studio.core.document import Document  # noqa: E402

## The sample game's name.
GAME = "demo"


def have_compiler() -> str | None:
   """!Why the tests cannot run, or None.
   @return the reason
   """
   try:
      fp.compiler()
   except (fp.FieldProfileError, Exception) as e:   # EngineNotFound too
      return str(e)
   return None


@unittest.skipIf(have_compiler() is not None, f"{have_compiler()}")
class FieldProfileTests(unittest.TestCase):
   """!The core on one sample project."""

   def setUp(self) -> None:
      """!A project naming no profile.
      @return None
      """
      self.tmp = tempfile.TemporaryDirectory()
      self.project_file = Path(self.tmp.name).resolve() / "game" / "reference" / "project.json"
      self.project_file.parent.mkdir(parents=True)
      self.project_file.write_text(json.dumps({"schema": project.SCHEMA, "name": GAME}), encoding="utf-8")
      self.doc = Document.open(self.project_file, project.SCHEMA)

   def tearDown(self) -> None:
      """!Removes the folders.
      @return None
      """
      self.tmp.cleanup()

   def test_default(self) -> None:
      """!The engine's default reads, the build accepts it, its rows name every node."""
      data = fp.engine_default()
      self.assertIsNone(fp.check(data))
      rows = fp.rows(data)
      self.assertEqual((rows[0].path, rows[0].kind, rows[0].label), ((0,), fp.KIND_STAGE, "script_frame"))
      kinds = {r.kind for r in rows}
      self.assertTrue({fp.KIND_CHOICE, fp.KIND_BRANCH, fp.KIND_ELSE, fp.KIND_END} <= kinds)
      branch = next(r for r in rows if r.kind == fp.KIND_BRANCH)
      self.assertEqual(branch.label, "when transitioning")
      self.assertTrue(fp.is_branch(branch.path))
      stages, conditions = fp.vocabulary()
      self.assertIn("take_event", stages)
      self.assertIn("transitioning", conditions)

   def test_create_and_open(self) -> None:
      """!The game's own profile: the default written, named in the project; a second one refused."""
      self.assertIsNone(fp.open_profile(self.doc))
      path = fp.create(self.doc)
      self.assertEqual(self.doc.data[fp.PROJECT_KEY], fp.DEFAULT_FILE)
      self.assertEqual(json.loads(path.read_text(encoding="utf-8")), fp.engine_default())
      opened = fp.open_profile(self.doc)
      self.assertIsNotNone(opened)
      self.assertEqual(opened.schema, fp.SCHEMA)
      with self.assertRaises(fp.FieldProfileError):
         fp.create(self.doc)

   def test_edits(self) -> None:
      """!Items, a choice, branches and conditions, moves and removal, by path; the check follows."""
      data = {"schema": fp.SCHEMA, "frame": []}
      self.assertEqual(fp.insert_item(data, (), "timer"), (0,))
      self.assertEqual(fp.insert_item(data, (0,), "text_layer"), (1,))
      choice = fp.insert_item(data, (0,), fp.new_choice("script_running"))
      self.assertEqual(choice, (1,))
      self.assertEqual(fp.insert_item(data, (1, 0), "script"), (1, 0, 0))
      other = fp.add_branch(data, (1,), None)
      self.assertEqual(other, (1, 1))
      with self.assertRaises(fp.FieldProfileError):
         fp.add_branch(data, (1,), None)   # one else
      when = fp.add_branch(data, (1, 1), "transitioning")   # before the else
      self.assertEqual(when, (1, 1))
      self.assertIn(fp.ELSE, data["frame"][1][fp.FIRST][2])
      fp.insert_item(data, (1, 2), "field")
      fp.insert_item(data, (1, 2, 0), fp.HOOK_PREFIX + "steps")
      self.assertEqual(data["frame"][1][fp.FIRST][2][fp.ELSE], ["field", "hook:steps"])
      fp.set_condition(data, (1, 1), "!previewing")
      with self.assertRaises(fp.FieldProfileError):
         fp.set_condition(data, (1, 2), "previewing")   # the else has none
      self.assertIsNone(fp.check(data))
      self.assertEqual(fp.move(data, (1, 1), fp.UP), (1, 0))   # branches swap
      self.assertEqual(data["frame"][1][fp.FIRST][0][fp.WHEN], "!previewing")
      self.assertEqual(fp.move(data, (1, 1), fp.DOWN), (1, 1))   # the else stays last
      self.assertEqual(fp.move(data, (0,), fp.UP), (0,))   # already first
      self.assertEqual(fp.move(data, (1, 2, 1), fp.UP), (1, 2, 0))
      self.assertEqual(data["frame"][1][fp.FIRST][2][fp.ELSE], ["hook:steps", "field"])
      fp.insert_item(data, (2,), fp.END)
      fp.insert_item(data, (3,), "banner")
      self.assertIn("\"end\" is the last item", fp.check(data))
      fp.remove(data, (4,))
      self.assertIsNone(fp.check(data))
      fp.remove(data, (1, 0))
      self.assertEqual(len(data["frame"][1][fp.FIRST]), 2)
      with self.assertRaises(fp.FieldProfileError):
         fp.node_at(data, (9,))
      labels = [r.label for r in fp.rows(data)]
      self.assertEqual(labels, ["timer", "first of", "when script_running", "script", "else", "hook steps", "field",
                                "text_layer", "end the frame"])


def have_fade() -> str | None:
   """!Why the fade and warp tests cannot run, or None.
   @return the reason
   """
   why = have_compiler()
   if why is not None:
      return why
   if not hasattr(fp.compiler(), "FADE_STYLES"):
      return "the engine in use has no fade or warp in the field profile (D-36 §3.2 F2a)"
   return None


@unittest.skipIf(have_fade() is not None, f"{have_fade()}")
class FadeWarpTests(unittest.TestCase):
   """!D-36 §3.2 F2: the fade and the warp, edited from the engine's default."""

   def test_fade(self) -> None:
      """!A style set, its numbers and switches (defaults left out), the runner's own again; refusals."""
      data = fp.engine_default()
      self.assertIsNone(fp.fade(data))
      self.assertEqual(fp.fade_styles(), ("linear", "stepped"))
      with self.assertRaises(fp.FieldProfileError):
         fp.set_fade_value(data, "frames", 8)   # no style yet
      fp.set_fade_style(data, "linear")
      fp.set_fade_value(data, "frames", 16)
      self.assertEqual(fp.fade(data), {"style": "linear", "frames": 16})
      with self.assertRaises(fp.FieldProfileError):
         fp.set_fade_value(data, "delta", 2)   # a stepped fade's
      fp.set_fade_style(data, "stepped")
      self.assertEqual(fp.fade(data), {"style": "stepped", "delta": fp.NEW_STEP_DELTA})
      fp.set_fade_value(data, "hold", 4)
      for key in fp.FADE_FLAGS:
         fp.set_fade_value(data, key, True)
      fp.set_fade_value(data, "first_at_once", False)
      self.assertEqual(fp.fade(data), {"style": "stepped", "delta": fp.NEW_STEP_DELTA, "hold": 4, "alternate": True,
                                       "from_shown": True})
      self.assertIsNone(fp.check(data))
      fp.set_fade_value(data, "delta", fp.fade_limits()[0] + 1)
      self.assertIn("delta", fp.check(data))   # the build refuses it; the panel shows why
      with self.assertRaises(fp.FieldProfileError):
         fp.set_fade_style(data, "mosaic")
      fp.set_fade_style(data, None)
      self.assertNotIn(fp.FADE_KEY, data)

   def test_warp(self) -> None:
      """!Every warp field set gives the engine's own test profile's warp; cleared, the warp goes."""
      data = fp.engine_default()
      self.assertEqual(fp.warp(data), {})
      fp.set_warp_choice(data, "door_enter", "walk_up")
      fp.set_warp_hooks(data, "leave", ["leaving"])
      fp.set_warp_hooks(data, "covered_until", ["ready"])
      fp.set_load_frames(data, 3)
      fp.set_load_frame_hook(data, 2, "second_load_frame")
      fp.set_warp_hook(data, "arrive_with", "load_destination")
      fp.set_warp_hooks(data, "arrive", ["arrived"])
      fp.set_fade_in(data, "slow", 4)
      fp.set_warp_choice(data, "exit_door", "walk_down")
      fp.set_warp_hook(data, "exit_hook", "exiting")
      engine_test = engine.root() / "tests" / "data" / "field_profiles" / "warps.json"
      if engine_test.is_file():
         self.assertEqual(fp.warp(data), json.loads(engine_test.read_text(encoding="utf-8"))[fp.WARP_KEY])
      self.assertIsNone(fp.check(data))
      self.assertEqual(fp.hook_name(fp.warp(data)["covered_until"][0]), "ready")
      for bad in (lambda: fp.set_load_frames(data, 1),   # frame 2 has a hook
                  lambda: fp.set_load_frame_hook(data, 4, "late"),
                  lambda: fp.set_warp_hooks(data, "leave", ["hook:twice"]),
                  lambda: fp.set_warp_hooks(data, "leave", ["two words"]),
                  lambda: fp.set_warp_choice(data, "door_enter", "sideways"),
                  lambda: fp.set_fade_in(data, "slow", 0),
                  lambda: fp.set_warp_hook(data, "music", "play")):
         with self.assertRaises(fp.FieldProfileError):
            bad()
      fp.set_warp_choice(data, "door_enter", "toward")
      fp.set_warp_choice(data, "exit_door", "door_data")
      for key in fp.WARP_HOOK_LISTS:
         fp.set_warp_hooks(data, key, [])
      for key in fp.WARP_HOOKS:
         fp.set_warp_hook(data, key, None)
      fp.set_load_frame_hook(data, 2, None)
      fp.set_load_frames(data, 0)
      fp.set_fade_in(data, None, 1)
      self.assertNotIn(fp.WARP_KEY, data)   # every field the default: the runner's own warp
      self.assertIsNone(fp.check(data))


if __name__ == "__main__":
   unittest.main()
