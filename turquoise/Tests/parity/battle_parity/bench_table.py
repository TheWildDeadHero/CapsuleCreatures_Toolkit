"""!The bench: its scenarios, their text forms and what a run wrote, with their arguments."""
from __future__ import annotations

import copy
import json
from typing import Any

from . import damage, game
from .arguments import FLAG, NEW, TEXT, maybe, mixed, names, number, one_of, or_none
from .edit_table import Call


def _bench() -> Any:
   """!The Python core's module of the bench."""
   from capsule_studio.core import bench
   return bench


def _data(project: Any) -> dict[str, Any]:
   """!Both manifests' keys."""
   return {**project.battle.data, **project.structure.data}


def scenario(rng: Any, project: Any) -> Any:
   """!A test battle, often damaged."""
   data = _data(project)
   made = game.scenario(rng, data, [], [])
   if rng.random() < 0.6:
      for _ in range(rng.randint(1, 3)):
         key = rng.choice([k for k in made])
         if isinstance(made[key], (dict, list)) and made[key] and rng.random() < 0.8:
            damage.damage(rng, made[key])
         else:
            made[key] = copy.deepcopy(rng.choice(damage.ODD))
      if rng.random() < 0.1:
         made.pop(rng.choice(list(made)))
   return made


def files(project: Any) -> list[str]:
   """!The scenarios' places."""
   return [str(p.relative_to(p.parents[1])) for p in _bench().scenario_paths(project)]


def file(rng: Any, project: Any) -> Any:
   """!One of the scenarios; nothing without any."""
   found = files(project)
   return rng.choice(found) if found else None


def _open(project: Any, name: str | None) -> Any:
   """!A scenario's document, or None."""
   return project.scenario(project.battle.path.parent / name) if name else None


CHOICES = one_of("first\nrun\nmove 1 @2\nmove Strike\nswitch 1", "first | move 2 @0 | run\n\nswitch 0", "jump", "move",
                 "move @1", "move X @", "switch a",
                 "switch", " first ", "move Flare Claw @1", "move a@b @3", "first|run", "", "move 01 @1", "first |",
                 "Move 1")
ANSWERS = one_of("learn_move 0\nswitch_target 1", "choice 2\n\n", "x 1", "choice", "choice a", " choice 3 ",
                 "learn_move  4")
CHOICE_VALUES = one_of("first", "run", {"move": 1}, {"move": "Strike", "target": 2}, {"switch": 3},
                       ["first", {"move": 2}], {"x": 1}, 5, {"item": "Tonic"},
                       {"move": None})
ANSWER_VALUES = one_of({"choice": 1}, {"learn_move": 0}, {"a": 1, "b": 2}, 5, {"choice": None}, "x")
CELL = one_of("", "-", "5", " 7 ", "x", "Strike, Fireball", "a,-, b", "attack +2, defence -1", "ep 5, uses 3/3/1",
              "ep 5/", "attack", "+3", "hp 4", " 3",
              "attack 1.5", ",", "a b 3")
ROWS = one_of({}, {"species": "A", "level": 3, "moves": ["x", None], "resources": {"pp": [1, 2], "ep": 3}, "seed": 4,
                   "item": None},
              {"side": 0, "flags": ["unowned"], "members": [], "data": "P"},
              {"party": 1, "stages": {"a": 2, "b": -1, "c": "x"}, "counters": {"d": 1}},
              {"level": "x", "moves": 4, "volatiles": []}, {"stages": {"a": 0}, "resources": {"a": None}})
COLUMNS = {"party": "PARTY_COLUMNS", "member": "MEMBER_COLUMNS", "poke": "POKE_COLUMNS"}
RECORDS = [
   {"t": "bench", "manifest": "battle.json", "rng": "default", "scenario": "x"},
   {"t": "line", "text": "A new turn", "turn": 1},
   {"t": "rng", "n": 1, "value": 77, "phase": "order"},
   {"t": "rng", "n": 2, "value": 7, "owner": "move Spark", "hook": "hit", "pc": 4},
   {"t": "vm", "op": "add", "value": 3, "sub": "s", "owner": "item Focus Lens", "hook": "land", "pc": 9,
    "file": "a.ceffect", "line": 3, "column": 5},
   {"t": "vm", "op": "x", "owner": "global", "pc": 1, "generated": True, "template": "t"},
   {"t": "event", "kind": "hurt", "battler": 1, "a": 2, "b": None},
   {"t": "request", "kind": "choice", "battler": 0, "answer": 1, "scripted": True},
   {"t": "trapped", "battler": 1, "turn": 4}, {"t": "note", "message": "é"},
   {"t": "stop", "reason": "end", "steps": 9, "turn": 3, "outcome": 1, "draws": 5},
   {"t": "error", "where": "parties[0]", "message": "bad"},
   {"t": "error", "message": "worse"}, {"t": "other", "x": [1, {"y": None}]}, {"t": "vm", "owner": "a b"}]


def output(rng: Any, project: Any) -> str:
   """!What a run may write."""
   lines = [json.dumps(rng.choice(RECORDS)) for _ in range(rng.randint(0, 8))]
   if rng.random() < 0.1:
      lines.insert(0, rng.choice(("[1]", '{"x": 1}', "")))
   return "\n".join(lines)


def _run(project: Any, given: dict[str, Any]) -> Any:
   """!The views of a run."""
   run = _bench().BenchRun.from_output(given["text"], given["status"], given["errors"])
   kinds = given.get("kinds")
   return {"transcript": run.transcript(), "errors": run.errors(), "ok": run.ok(),
           "events": [{"index": e.index, "kind": e.kind, "turn": e.turn, "text": e.text, "draws": e.draws}
                      for e in run.events(kinds)],
           "positions": [{"owner": p.owner, "hook": p.hook, "pc": p.pc, "file": p.file, "line": p.line,
                          "column": p.col, "template": p.template}
                         for p in run.trace_positions()]}


def _with(change: Any) -> Any:
   """!Runs something with a scenario's document; nothing without one."""
   return lambda p, g: None if (doc := _open(p, g["file"])) is None else change(p, doc, g)


def _edited(change: Any) -> Any:
   """!Changes a scenario's document in an edit of its own."""
   def run(project: Any, doc: Any, given: dict[str, Any]) -> Any:
      """!Makes the change."""
      with doc.edit("change"):
         return change(doc, given)
   return _with(run)


def _name(project: Any, path: Any) -> Any:
   """!A file's place from the game's folder."""
   return None if path is None else str(path.relative_to(project.battle.path.parent))


def _create(project: Any, given: dict[str, Any]) -> Any:
   """!Writes a new scenario."""
   options = {k: given[k] for k in ("format_name", "parties", "seed") if k in given}
   return _name(project, _bench().create(project, given["name"], **options).path)


PARTY = names("parties")
CALLS = [
   Call("bench.files", {}, runs=lambda p, g: files(p)),
   Call("bench.create", {"name": mixed(NEW, one_of("a/b", ".x", "new.json", "one")),
                         "format_name": maybe(or_none(names("formats"))),
                         "parties": maybe(lambda r, p: [PARTY(r, p) for _ in range(r.randint(0, 3))]),
                         "seed": maybe(number(-1, 9))}, runs=_create, weight=4),
   Call("bench.validate", {"scenario": scenario, "names": FLAG}, weight=12,
        runs=lambda p, g: _bench().validate(copy.deepcopy(g["scenario"]), p if g["names"] else None)),
   Call("bench.set_scenario", {"file": file, "scenario": scenario},
        runs=_edited(lambda d, g: _bench().set_scenario(d, g["scenario"])), weight=2),
   Call("bench.set_owner_texts", {"file": file, "on": FLAG},
        runs=_edited(lambda d, g: _bench().set_owner_texts(d, g["on"]))),
   Call("bench.scenario_rng", {"scenario": scenario}, runs=lambda p, g: _bench().scenario_rng(g["scenario"])),
   Call("bench.trace_options", {"scenario": scenario}, runs=lambda p, g: _bench().trace_options(g["scenario"])),
   Call("bench.new_member_level", {"scenario": or_none(scenario), "party": or_none(number(0, 2))},
        runs=lambda p, g: _bench().new_member_level(p, g["scenario"], g["party"])),
   Call("bench.expected_path", {"file": file}, runs=_with(lambda p, d, g: _name(p, _bench().expected_path(d)))),
   Call("bench.expected_text", {"file": file}, runs=_with(lambda p, d, g: _bench().expected_text(d))),
   Call("bench.save_expected", {"file": file, "text": TEXT},
        runs=_with(lambda p, d, g: _name(p, _bench().save_expected(d, g["text"])))),
   Call("bench.expected_problems",
        {"expected": one_of("a\nb\n", "a\n", "", "a\r\nb\n"), "text": one_of("a\nb\n", "a\nc\n", "a", "a\nb")},
        runs=lambda p, g: _bench().expected_problems(g["expected"], g["text"])),
   Call("bench.scenarios_to_migrate", {}, runs=lambda p, g: _bench().scenarios_to_migrate(p), weight=2),
   Call("bench.migrate_scenarios", {}, runs=lambda p, g: _bench().migrate_scenarios(p)),
   Call("bench.choices_text", {"choices": lambda r, p: [CHOICE_VALUES(r, p) for _ in range(r.randint(0, 4))]},
        runs=lambda p, g: _bench().choices_text(g["choices"])),
   Call("bench.parse_choices", {"text": CHOICES}, runs=lambda p, g: _bench().parse_choices(g["text"]), weight=3),
   Call("bench.answers_text", {"answers": lambda r, p: [ANSWER_VALUES(r, p) for _ in range(r.randint(0, 3))]},
        runs=lambda p, g: _bench().answers_text(g["answers"])),
   Call("bench.parse_answers", {"text": ANSWERS}, runs=lambda p, g: _bench().parse_answers(g["text"])),
   Call("bench.cells", {"row": ROWS, "table": one_of(*COLUMNS)},
        runs=lambda p, g: _bench().cells(g["row"], getattr(_bench(), COLUMNS[g["table"]])), weight=2),
   Call("bench.from_cells", {"cells": lambda r, p: [CELL(r, p) if r.random() < 0.3 else "" for _ in range(11)],
                             "table": one_of(*COLUMNS), "base": or_none(ROWS)},
        runs=lambda p, g: _bench().from_cells(g["cells"], getattr(_bench(), COLUMNS[g["table"]]), g["base"]), weight=6),
   Call("bench.run", {"text": output, "status": one_of(0, 0, 1), "errors": one_of("", "boom\n"),
                      "kinds": maybe(one_of(["line"], ["rng", "vm"]))},
        runs=_run, weight=4)]
