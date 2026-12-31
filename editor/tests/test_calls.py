#!/usr/bin/env python3
"""!Tests for contact lists and call methods in the studio (core.structure.calls): adding, removing, renaming and
ordering both, every value of a method, the changes, the events' scripts, the renames that follow into the section
and into the game's scripts, the refused removals, the preview, and the `battle FILE calls ...` commands. No Qt.

Uses the map sandbox as one game (sample_data.make_field_game); its structure has no calls until a test adds them.
"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core.battle import BattleProject  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.structure import calls, field_expressions, record, species_fields, step_effects  # noqa: E402
from test_nursery import CHECK, SPROUTLE, NurseryCase, run_cli  # noqa: E402

## The kinds, short.
LISTS, METHODS = calls.LISTS_KEY, calls.METHODS_KEY
## The list and the methods the tests add.
BOOK, ASK, KNOCK = "book", "ask", "knock"
## A stored one-element custom role of the Starter, and a species field.
ROLE, FIELD = "bond", "hatch_cycles"
## A script of the sandbox.
SCRIPT = "hatch_egg"
## A level and the fee per level the tests state.
LEVEL, PER_LEVEL = 7, 10


class CallsCase(NurseryCase):
   """!Base: the game with a contact list and an outgoing method."""

   def setUp(self) -> None:
      """!Copies the game and adds them.
      @return None
      """
      super().setUp()
      ## The structure manifest.
      self.doc = self.project.structure
      with self.doc.edit("add"):
         calls.add_list(self.doc, BOOK, 5)
         calls.add_method(self.doc, ASK)

   def set(self, key: str, value: object, name: str = ASK) -> None:
      """!Sets a method's value in one edit.
      @param key    the value's name
      @param value  the value
      @param name   the method
      @return None
      """
      with self.doc.edit(key):
         calls.set_method(self.doc, name, key, value)

   def method(self) -> dict:
      """!The method as the manifest holds it now (a refused edit replaces the data).
      @return it
      """
      return calls.entry(self.doc, METHODS, ASK)

   def refused(self, fn: object, pattern: str) -> None:
      """!Asserts that an edit is refused and changes nothing.
      @param fn       callable
      @param pattern  regex of the message
      @return None
      """
      before = str(self.doc.data)
      with self.assertRaisesRegex(DocumentError, pattern), self.doc.edit("refused"):
         fn()
      self.assertEqual(str(self.doc.data), before)

   def add_script(self, body: str) -> Path:
      """!Appends a script to the game's first script source.
      @param body  its statements
      @return the source
      """
      path = sorted(self.project.scripts_manifest().parent.rglob("sandbox.cscript"))[0]
      path.write_text(path.read_text(encoding="utf-8") + f"\nvar call_n : u8;\nscript dialler {{\n{body}\n}}\n",
                      encoding="utf-8")
      return path


class EditTests(CallsCase):
   """!The lists, the methods and their values."""

   def test_entries(self) -> None:
      """!Names, order, limits, removal; the section goes with its last list.
      @return None
      """
      doc = self.doc
      self.compiles()
      self.assertEqual((calls.names(doc, LISTS), calls.names(doc, METHODS)), ([BOOK], [ASK]))
      self.assertEqual(calls.list_row(doc, BOOK), {"label": BOOK, "capacity": 5, "accepts": ""})
      self.assertEqual((calls.new_name(doc, LISTS), calls.new_name(doc, METHODS)), ("contacts", "call"))
      for bad in ("The Book", BOOK, "", "9lives"):
         self.refused(lambda b=bad: calls.add_list(doc, b), "name|already")
      self.refused(lambda: calls.add_method(doc, KNOCK, "attic"), "list: one of book")
      self.refused(lambda: calls.add_list(doc, "huge", calls.max_capacity() + 1), "capacity")
      self.refused(lambda: calls.remove(doc, LISTS, BOOK), "used by call method 'ask'")
      with doc.edit("second"):
         calls.add_list(doc, "desk", 2)
         calls.move(doc, LISTS, "desk", -1)
         calls.rename(doc, LISTS, BOOK, "ledger")
      self.assertEqual(calls.names(doc, LISTS), ["desk", "ledger"])
      self.assertEqual(calls.method_row(doc, ASK)["list"], "ledger")
      self.compiles()
      with doc.edit("remove"):
         calls.remove(doc, METHODS, ASK)
         for name in ("desk", "ledger"):
            calls.remove(doc, LISTS, name)
      self.assertNotIn(calls.CALLS_KEY, doc.data)
      self.compiles()
      self.refused(lambda: calls.add_method(doc, ASK), "add one first")
      self.refused(lambda: calls.set_script(doc, "ring", SCRIPT), "add one first")

   def test_values(self) -> None:
      """!Every value of a method in the manifest's form; its defaults leave the key out; what the engine refuses.
      @return None
      """
      self.set("odds", "callee.level + 20")
      self.set("out_of", 50)
      self.set("fee", "30")
      self.set("requires", f"callee.{FIELD} > 2")
      self.set("rest", "40")
      m = self.method()
      self.assertEqual((m["odds"], m["fee"], m["rest"]),
                       ({"value": "callee.level + 20", "out_of": 50}, {"value": 30}, 40))
      self.refused(lambda: calls.set_method(self.doc, ASK, "after", "10"), "no arrival")
      self.set("arrives", True)
      self.set("after", "10")
      self.refused(lambda: calls.set_method(self.doc, ASK, "arrive_out_of", 4), "set arrive_odds first")
      self.set("arrive_odds", "3")
      self.set("arrive_out_of", 4)
      self.assertEqual(self.method()["arrives"], {"after": 10, "odds": {"value": 3, "out_of": 4}})
      row = calls.method_row(self.doc, ASK)
      self.assertEqual((row["odds"], row["out_of"], row["fee"], row["arrives"], row["after"], row["arrive_out_of"]),
                       ("callee.level + 20", 50, "30", True, "10", 4))
      self.compiles()
      self.refused(lambda: calls.set_method(self.doc, ASK, "fee", "callee.nothing"), "nothing")
      self.refused(lambda: calls.set_method(self.doc, ASK, "check", CHECK), "incoming")
      self.set("out_of", calls.default_out_of())
      self.assertEqual(self.method()["odds"], {"value": "callee.level + 20"})
      for key in ("odds", "fee", "requires", "rest", "arrive_odds", "after"):
         self.set(key, "")
      self.set("arrives", False)
      self.assertEqual(self.method(), {"name": ASK, "list": BOOK})

   def test_direction(self) -> None:
      """!An incoming call gets a check and has no fee; turned back it has none.
      @return None
      """
      self.set("fee", "5")
      self.set("direction", "incoming")
      self.assertIn(self.method()["check"], calls.step_choices(self.doc))
      self.assertNotIn("fee", self.method())
      self.set("check", CHECK)
      self.refused(lambda: calls.set_method(self.doc, ASK, "fee", "5"), "outgoing")
      self.compiles()
      self.set("direction", "outgoing")
      self.assertEqual(self.method(), {"name": ASK, "list": BOOK})

   def test_changes(self) -> None:
      """!The changes by their place; the arrival's need it and go with it.
      @return None
      """
      doc = self.doc
      with doc.edit("changes"):
         calls.add_change(doc, ASK, "unanswered", ROLE, "0")
         calls.add_change(doc, ASK, "answered", ROLE, f"callee.{ROLE} + 1")
      self.assertEqual(calls.changes(doc, ASK), [("answered", ROLE, f"callee.{ROLE} + 1"), ("unanswered", ROLE, "0")])
      self.compiles()
      self.refused(lambda: calls.add_change(doc, ASK, "arrived", ROLE, "1"), "arrives")
      self.refused(lambda: calls.add_change(doc, ASK, "answered", "level", "1"), "role: one of")
      self.refused(lambda: calls.add_change(doc, ASK, "answered", ROLE, " "), "needs a value")
      self.refused(lambda: calls.set_change(doc, ASK, 2, "1"), "no change 2")
      self.set("arrives", True)
      with doc.edit("more"):
         calls.add_change(doc, ASK, "lost", ROLE, "3")
         calls.set_change(doc, ASK, 1, "2")
         calls.remove_change(doc, ASK, 0)
      self.assertEqual(calls.changes(doc, ASK), [("unanswered", ROLE, "2"), ("lost", ROLE, "3")])
      self.set("arrives", False)
      self.assertEqual(calls.changes(doc, ASK), [("unanswered", ROLE, "2")])
      with doc.edit("last"):
         calls.remove_change(doc, ASK, 0)
      self.assertNotIn("changes", calls.entry(doc, METHODS, ASK))

   def test_scripts(self) -> None:
      """!The events' scripts.
      @return None
      """
      with self.doc.edit("scripts"):
         calls.set_script(self.doc, "lose", SCRIPT)
         calls.set_script(self.doc, "ring", SCRIPT)
      self.assertEqual(self.doc.data["calls"]["scripts"], {"ring": SCRIPT, "lose": SCRIPT})
      self.refused(lambda: calls.set_script(self.doc, "ring", "nobody"), "script: one of")
      with self.doc.edit("none"):
         calls.set_script(self.doc, "ring", None)
         calls.set_script(self.doc, "lose", None)
      self.assertNotIn("scripts", self.doc.data["calls"])


class FollowTests(CallsCase):
   """!What renames elsewhere follow, and what they are refused for."""

   def test_names_elsewhere(self) -> None:
      """!A role, a species field, a step effect and a script the section names.
      @return None
      """
      doc = self.doc
      self.set("requires", f"callee.{FIELD} > 2 && caller.{ROLE} < 200")
      with doc.edit("rest"):
         calls.add_change(doc, ASK, "answered", ROLE, f"callee.{ROLE} + 1")
         calls.set_script(doc, "ring", SCRIPT)
         calls.set_list(doc, BOOK, "accepts", f"callee.{FIELD} > 1")
         calls.add_method(doc, KNOCK)
         calls.set_method(doc, KNOCK, "direction", "incoming")
         calls.set_method(doc, KNOCK, "check", CHECK)
      self.compiles()
      self.refused(lambda: record.remove_role(doc, ROLE), "ask")
      self.refused(lambda: species_fields.remove_field(doc, FIELD), "ask|book")
      self.refused(lambda: step_effects.remove_effect(doc, CHECK), "knock")
      with doc.edit("renames"):
         species_fields.rename_field(doc, FIELD, "warmth")
         step_effects.rename_effect(doc, CHECK, "wood_check")
      self.assertEqual(calls.method_row(doc, ASK)["requires"], f"callee.warmth > 2 && caller.{ROLE} < 200")
      self.assertEqual(calls.list_row(doc, BOOK)["accepts"], "callee.warmth > 1")
      self.assertEqual(calls.method_row(doc, KNOCK)["check"], "wood_check")
      self.compiles()
      with doc.edit("role"):
         record.rename_role(doc, ROLE, "warm_bond")
      self.assertEqual(calls.changes(doc, ASK), [("answered", "warm_bond", "callee.warm_bond + 1")])
      self.assertEqual(calls.method_row(doc, ASK)["requires"], "callee.warmth > 2 && caller.warm_bond < 200")
      from capsule_studio.core import battle
      with doc.edit("script"):
         self.assertIn("calls.scripts.ring", field_expressions.follow_script(battle.merged(doc), SCRIPT, "crack"))
      self.assertEqual(calls.script_of(doc, "ring"), "crack")

   def test_game_scripts(self) -> None:
      """!The game's scripts name a list and a method: removals are refused, renames follow.
      @return None
      """
      self.project.save_all()
      path = self.add_script(f"   contact count {BOOK} -> var(call_n);\n   contact call {ASK} 0 -> var(call_n);")
      doc = self.doc
      self.refused(lambda: calls.remove(doc, METHODS, ASK), "sandbox.cscript: line")
      # a list and a method of one name are two things
      with doc.edit("Rename"):
         calls.rename(doc, METHODS, ASK, BOOK)
      text = path.read_text(encoding="utf-8")
      self.assertIn(f"contact count {BOOK} ", text)
      self.assertIn(f"contact call {BOOK} 0", text)
      with doc.edit("Rename"):
         places = calls.rename(doc, LISTS, BOOK, "ledger")
      self.assertEqual(len(places), 1)
      text = path.read_text(encoding="utf-8")
      self.assertIn("contact count ledger ", text)
      self.assertIn(f"contact call {BOOK} 0", text)


class PreviewTests(CallsCase):
   """!A call before any draw, and the commands."""

   def test_preview(self) -> None:
      """!The engine's mirror over a creature as a new one is.
      @return None
      """
      self.set("fee", f"callee.level * {PER_LEVEL} + calls")
      self.set("odds", f"callee.{ROLE}")
      one = calls.test_record(self.doc, SPROUTLE, LEVEL, {ROLE: 80})
      p = calls.preview(self.doc, ASK, one, parts={"calls": 2})
      self.assertEqual((p["fee"], p["odds"], p["after"]), (LEVEL * PER_LEVEL + 2, 80, None))
      self.assertEqual(calls.preview_text(p), "odds 80 in 100; fee 72; rest 0 steps")

   def test_commands(self) -> None:
      """!The section built from nothing on the command line.
      @return None
      """
      with self.doc.edit("away"):
         calls.remove(self.doc, METHODS, ASK)
         calls.remove(self.doc, LISTS, BOOK)
      self.project.save_all()

      def run(*argv: str, status: int = 0) -> str:
         """!One command.
         @param argv    after `battle FILE calls`
         @param status  the exit status expected
         @return its output
         """
         code, out = run_cli("battle", str(self.battle_json), "calls", *argv)
         self.assertEqual(code, status, out)
         return out
      self.assertIn("calls: none", run("show"))
      run("add-list", BOOK, "--capacity", "6")
      run("set-list", BOOK, "accepts", "alike < 2")
      run("add-method", ASK, "--list", BOOK)
      run("set-method", ASK, "odds", "callee.level + 10")
      run("set-method", ASK, "out_of", "60")
      run("set-method", ASK, "arrives", "on")
      run("set-method", ASK, "after", "100")
      run("change", "add", ASK, "lost", ROLE, "0")
      run("change", "set", ASK, "0", "1")
      run("script", "arrive", SCRIPT)
      out = run("show")
      for line in (f"list {BOOK}: label {BOOK}, capacity 6, accepts alike < 2", f"0: lost: {ROLE} = 1",
                   f"scripts: arrive {SCRIPT}", "arrives true, after 100"):
         self.assertIn(line, out)
      self.assertIn("odds 17 in 60; fee 0; rest 0 steps; arrives after 100 steps, always; lost: bond 1",
                    run("preview", ASK, SPROUTLE, "--level", str(LEVEL), "--caller", SPROUTLE, "--read", "calls=3"))
      run("set-method", ASK, "arrives", "maybe", status=1)
      run("set-method", ASK, "fee", "callee.nothing", status=1)
      run("change", "add", ASK, "lost", status=1)
      run("rename-method", ASK, "ring_up")
      run("rename-list", BOOK, "ledger")
      run("add-list", "desk")
      run("move-list", "desk", "up")
      saved = BattleProject.open(self.battle_json).structure
      self.assertEqual((calls.names(saved, LISTS), calls.names(saved, METHODS)), (["desk", "ledger"], ["ring_up"]))
      run("remove-list", "ledger", status=1)
      run("change", "remove", "ring_up", "0")
      run("remove-method", "ring_up")
      run("remove-list", "ledger")


if __name__ == "__main__":
   unittest.main()
