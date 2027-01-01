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


def engine_has_field_runs() -> bool:
   """!Whether the engine's warp takes field_runs (D-36 §3.2 F2c).
   @return True when it does
   """
   return "field_runs" in getattr(fp.compiler(), "WARP_KEYS", ())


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
      if engine_has_field_runs():
         fp.set_field_runs(data, True)   # F2c
      if fp.has_warp_starting():
         fp.set_warp_starting(data, "warp_starting")   # F4b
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
      fp.set_field_runs(data, False)
      if fp.has_warp_starting():
         fp.set_warp_starting(data, None)
      self.assertNotIn(fp.WARP_KEY, data)   # every field the default: the runner's own warp
      self.assertIsNone(fp.check(data))


def have_steps() -> str | None:
   """!Why the step events tests cannot run, or None.
   @return the reason
   """
   why = have_compiler()
   if why is not None:
      return why
   if not hasattr(fp.compiler(), "STEP_ITEMS"):
      return "the engine in use has no step events in the field profile (D-36 §3.2 F3)"
   return None


@unittest.skipIf(have_steps() is not None, f"{have_steps()}")
class StepEventsTests(unittest.TestCase):
   """!D-36 §3.2 F3: the step events and the field scripts' hooks, edited from the engine's default."""

   def test_order(self) -> None:
      """!Items added, the event given a hook in its place, moved, removed; the default order leaves the key out."""
      data = fp.engine_default()
      self.assertEqual(fp.step_order(data), [("event", None), ("expiry", None), ("trigger", None)])
      self.assertEqual(fp.add_step_item(data, "spotter"), 3)
      self.assertEqual(fp.add_step_item(data, "on_step", "took_step"), 4)
      self.assertEqual(fp.add_step_item(data, "event", "request"), 0)   # the event stays in its place
      self.assertEqual(fp.move_step_item(data, 3, -1), 2)
      self.assertEqual(fp.step_order(data), [("event", "request"), ("expiry", None), ("spotter", None),
                                             ("trigger", None), ("on_step", "took_step")])
      self.assertEqual(data[fp.STEPS_KEY][fp.ORDER_KEY][0], {"event": "hook_event:request"})
      self.assertEqual(data[fp.STEPS_KEY][fp.ORDER_KEY][-1], {"on_step": "hook_script:took_step"})
      self.assertIsNone(fp.check(data))
      for bad in (lambda: fp.add_step_item(data, "spotter"),   # already there
                  lambda: fp.add_step_item(data, "walk"),
                  lambda: fp.add_step_item(data, "check", "two words"),
                  lambda: fp.remove_step_item(data, 0),    # the event
                  lambda: fp.set_no_step_on(data, ["ice"])):
         with self.assertRaises(fp.FieldProfileError):
            bad()
      fp.set_no_step_on(data, ["push", "slide"])
      self.assertEqual(fp.no_step_on(data), ["slide", "push"])
      self.assertIsNone(fp.check(data))
      fp.set_no_step_on(data, [])
      fp.add_step_item(data, "event")   # back to the runner's event
      for item in ("on_step", "spotter"):
         fp.remove_step_item(data, [i for i, _ in fp.step_order(data)].index(item))
      fp.move_step_item(data, 1, -1)
      fp.move_step_item(data, 0, 1)
      self.assertNotIn(fp.STEPS_KEY, data)   # the default order: the key goes

   def test_scripts(self) -> None:
      """!The start and end hooks and the spotters' sight; cleared, the key goes."""
      data = fp.engine_default()
      fp.set_script_hook(data, fp.SCRIPT_START, "script_start")
      fp.set_script_hook(data, fp.SCRIPT_END, "script_ended")
      fp.set_spotters_stop(data, True)
      self.assertEqual(data[fp.SCRIPTS_KEY], {"start": "hook_start:script_start", "end": "hook:script_ended",
                                              "spotters_stop": True})
      self.assertEqual(fp.scripts(data), {"start": "script_start", "end": "script_ended", "stop": None, "release": None,
                                          "spotters_stop": True})
      self.assertIsNone(fp.check(data))
      with self.assertRaises(fp.FieldProfileError):
         fp.set_script_hook(data, "middle", "x")
      fp.set_script_hook(data, fp.SCRIPT_START, None)
      fp.set_script_hook(data, fp.SCRIPT_END, None)
      fp.set_spotters_stop(data, False)
      self.assertNotIn(fp.SCRIPTS_KEY, data)



def have_parts() -> str | None:
   """!Why the parts tests cannot run, or None.
   @return the reason
   """
   why = have_steps()
   if why is not None:
      return why
   if not fp.has_parts():
      return "the engine in use has no parts or intent hook in the field profile (D-36 §3.2 F4a)"
   return None


@unittest.skipIf(have_parts() is not None, f"{have_parts()}")
class PartsTests(unittest.TestCase):
   """!D-36 §3.2 F4a: the parts, the intent hook and the scripts' stop condition."""

   def test_parts(self) -> None:
      """!A part is added, edited by path as the frame is, run from the frame, refused removal while run, and
      removed (the key goes with the last)."""
      data = fp.engine_default()
      fp.add_part(data, "walk")
      self.assertEqual(fp.part_names(data), ["walk"])
      at = fp.insert_item(data, (), "field", part="walk")
      fp.insert_item(data, at, "take_event", part="walk")
      choice = fp.insert_item(data, (), fp.new_choice("hook_if:paused"), part="walk")
      fp.add_branch(data, choice, None, part="walk")
      fp.set_condition(data, choice + (0,), "!script_running", part="walk")
      fp.move(data, choice, fp.UP, part="walk")
      self.assertEqual(data["parts"]["walk"][2], "take_event")
      self.assertEqual([r.label for r in fp.rows(data, "walk")][:2], ["field", "first of"])
      fp.remove(data, (1,), part="walk")
      self.assertEqual(data["parts"]["walk"], ["field", "take_event"])
      call = fp.insert_item(data, (), fp.PART_PREFIX + "walk")
      self.assertEqual([r.kind for r in fp.rows(data) if r.path == call], [fp.KIND_PART])
      self.assertIsNone(fp.check(data))
      for name in ("Walk", "walk"):
         with self.subTest(name=name), self.assertRaises(fp.FieldProfileError):
            fp.add_part(data, name)
      with self.assertRaises(fp.FieldProfileError):
         fp.remove_part(data, "walk")   # the frame runs it
      with self.assertRaises(fp.FieldProfileError):
         fp.insert_item(data, (), "field", part="none")
      fp.remove(data, call)
      fp.remove_part(data, "walk")
      self.assertNotIn(fp.PARTS_KEY, data)

   def test_intent_and_stop(self) -> None:
      """!The intent hook and the stop condition are written with their prefixes; cleared, they go."""
      data = fp.engine_default()
      fp.set_intent(data, "read_keys")
      fp.set_script_hook(data, fp.SCRIPT_STOP, "native_stop")
      self.assertEqual(data[fp.INTENT_KEY], "hook_intent:read_keys")
      self.assertEqual(data[fp.SCRIPTS_KEY], {"stop": "hook_if:native_stop"})
      self.assertEqual(fp.intent(data), "read_keys")
      self.assertEqual(fp.scripts(data)[fp.SCRIPT_STOP], "native_stop")
      self.assertIsNone(fp.check(data))
      with self.assertRaises(fp.FieldProfileError):
         fp.set_intent(data, "two words")
      fp.set_intent(data, None)
      fp.set_script_hook(data, fp.SCRIPT_STOP, None)
      self.assertNotIn(fp.INTENT_KEY, data)
      self.assertNotIn(fp.SCRIPTS_KEY, data)



def have_warp_starting() -> str | None:
   """!Why the warp starting hook's tests cannot run, or None.
   @return the reason
   """
   why = have_fade()
   if why is not None:
      return why
   if not fp.has_warp_starting():
      return "the engine in use has no warp starting hook (D-36 §3.2 F4b)"
   return None


@unittest.skipIf(have_warp_starting() is not None, f"{have_warp_starting()}")
class WarpStartingTests(unittest.TestCase):
   """!D-36 §3.2 F4b: the warp's starting hook."""

   def test_starting(self) -> None:
      """!Written with its prefix, read back bare, refused with a bad name; cleared, the warp key goes."""
      data = fp.engine_default()
      fp.set_warp_starting(data, "warp_starting")
      self.assertEqual(data[fp.WARP_KEY], {"starting": "hook_warp:warp_starting"})
      self.assertEqual(fp.warp_starting(data), "warp_starting")
      self.assertIsNone(fp.check(data))
      with self.assertRaises(fp.FieldProfileError):
         fp.set_warp_starting(data, "hook:x")
      fp.set_warp_starting(data, None)
      self.assertNotIn(fp.WARP_KEY, data)



def have_cell_hooks() -> str | None:
   """!Why the map edits' tests cannot run, or None.
   @return the reason
   """
   why = have_steps()
   if why is not None:
      return why
   if not fp.has_cell_hooks():
      return "the engine in use has no map edits' hooks (D-36 §3.2 F4c)"
   return None


@unittest.skipIf(have_cell_hooks() is not None, f"{have_cell_hooks()}")
class CellHooksTests(unittest.TestCase):
   """!D-36 §3.2 F4c: the release hook and the map edits' hooks."""

   def test_hooks(self) -> None:
      """!Written with their prefixes, read back bare, refused with a bad name or key; cleared, their keys go."""
      data = fp.engine_default()
      fp.set_script_hook(data, fp.SCRIPT_RELEASE, "close_box")
      fp.set_cell_hook(data, fp.CELL_METATILE, "game_tile")
      fp.set_cell_hook(data, fp.CELL_MOVEMENT, "game_move")
      self.assertEqual(data[fp.SCRIPTS_KEY], {"release": "hook:close_box"})
      self.assertEqual(data[fp.CELLS_KEY], {"metatile": "hook_metatile:game_tile",
                                            "movement": "hook_movement:game_move"})
      self.assertEqual(fp.scripts(data)[fp.SCRIPT_RELEASE], "close_box")
      self.assertEqual(fp.cell_hooks(data), {"metatile": "game_tile", "movement": "game_move"})
      self.assertIsNone(fp.check(data))
      for key, name in (("tiles", "x"), (fp.CELL_METATILE, "two words")):
         with self.subTest(key=key), self.assertRaises(fp.FieldProfileError):
            fp.set_cell_hook(data, key, name)
      fp.set_script_hook(data, fp.SCRIPT_RELEASE, None)
      fp.set_cell_hook(data, fp.CELL_METATILE, None)
      fp.set_cell_hook(data, fp.CELL_MOVEMENT, None)
      self.assertNotIn(fp.SCRIPTS_KEY, data)
      self.assertNotIn(fp.CELLS_KEY, data)


if __name__ == "__main__":
   unittest.main()
