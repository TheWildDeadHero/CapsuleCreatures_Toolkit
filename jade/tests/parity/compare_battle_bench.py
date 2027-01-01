#!/usr/bin/env python3
"""!Compares the bench's scenarios and records (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import random as random_module
import sys
import tempfile
from pathlib import Path
from typing import Any

import battle_data
import parity

## Damaged scenarios per scenario and round.
DAMAGES = 40
## Invented tables, texts and outputs per round.
INVENTED = 150
## Lines of choices and answers.
WHOLE = ["first", "run", "move 1", "move Vine Whip @2", "switch 3", "move 2 | first", " move Hit|switch 1", "choice 2",
         "learn_move 0", "switch_target 1", ""]
## Pieces of choices and answers.
PIECES = ["first", "run", "move", "switch", "1", "2", "Strike", "@1", "@", "@x", "|", "Vine Whip", "choice", "-1",
          "learn_move",
          "switch_target", "0", " ", "\n", "\n", "move 1", "switch 2"]
## Texts of cells.
CELLS = ["", "1", "-", "+2", "-3", "x", "1_0", "007", "0x1", "attack +2", "attack 2, defense -1", "pp 1/2/3", "pp 5",
         "a, b", "a, -, b", "attack", " Strike ", "pp 1/x", "3.5", "energy 3, pp 1/2", "attack +2,, b 1", "1 2"]
## Whole scenarios to begin with, for lists the samples don't use.
RICH = {"schema": "capsule.bench/1", "name": "rich", "seed": 3, "no_escape": True, "owner_texts": True,
        "rng": "default",
        "field": {"weather": None, "weather_turns": 2}, "step_limit": 100, "stop": {"turns": 3},
        "parties": [{"side": 0, "controller": "human", "bag": {"Tonic": 2}, "rank": 1, "ai": "x", "flags": ["unowned"],
                     "members": [{"species": "a", "level": 5, "item": None, "moves": ["Tackle", None], "seed": 1,
                                  "resources": {"pp": [1, 300], "energy": 3}, "passive_slot": 9, "hp": 3, "pp": 1}]},
                    {"side": 1, "data": "b"}],
        "pokes": [{"party": 0, "member": 0, "hp": 1, "status": "x", "status_turns": 1, "item": None, "volatiles": ["v"],
                   "counters": {"v": 1}, "stages": {"attack": 9, "z": 1}, "resources": {"pp": [1], "energy": [3]}}],
        "choices": ["first", ["run", {"move": 1, "target": 2}], {"item": "Tonic", "target": 1}, {"switch": 1}],
        "answers": [{"learn_move": 0}, {"choice": 1}], "trace": {"rng": True, "vm": False}}


def record(random: random_module.Random) -> dict[str, Any]:
   """!An invented record of a run."""
   place = {"owner": random.choice(["move Strike", "global", "item Vine Seed"]), "pc": random.randrange(9),
            "hook": "on_hit"}
   place |= random.choice([{}, {"generated": True}, {"file": "a.effects", "line": 3, "column": 2},
                           {"template": "drain"}])
   kind = random.choice(["line", "line", "rng", "rng", "vm", "vm", "event", "request", "trapped", "note", "stop",
                         "error",
                         "bench", "new"])
   made: dict[str, Any] = {"t": kind}
   if random.random() < 0.3:
      made["turn"] = random.randrange(5)
   if kind == "line":
      return {**made, "text": random.choice(["Hit!", "", "É 5"])}
   if kind == "rng":
      return {**made, "n": 1, "value": 77, "phase": "hit", **(place if random.random() < 0.5 else {})}
   if kind == "vm":
      return {**made, "op": "add", **place, **random.choice([{}, {"value": 3}, {"sub": "x"}, {"value": None}])}
   keys = ["kind", "battler", "target", "extra", "a", "b", "answer", "scripted", "message", "reason", "steps",
           "outcome",
           "draws", "manifest", "rng", "scenario"]
   made |= {key: random.choice([1, "x", True, None]) for key in keys if random.random() < 0.8}
   return {**made, "message": "wrong", **random.choice([{}, {"where": "here"}, {"where": ""}])}


def compare(both: parity.Both) -> None:
   """!Asks both sides the same.
   @param both  both sides
   @return None
   """
   sys.path.insert(0, str(both.toolkit / "editor"))
   from capsule_studio.core import battle as core
   from capsule_studio.core import bench, engine
   from capsule_studio.core.document import DocumentError
   from capsule_studio.core.workspace import Workspace

   random, tool = both.random, engine.tool("bench_scenario")
   known = (DocumentError, tool.BenchError)

   def check(call: str, run: Any, **arguments: Any) -> None:
      """!Compares one call."""
      battle_data.check(both, call, run, known, **arguments)

   scenarios = [json.loads(p.read_text(encoding="utf-8"))
                for p in sorted((both.engine / "tests" / "bench").rglob("*.json"))
                if '"capsule.bench/1"' in p.read_text(encoding="utf-8")] + [RICH]
   for path in battle_data.battle_files(both):
      project = core.BattleProject.open(path, Workspace())
      check("bench.start", lambda: bench.new_scenario(project, "made"), path=str(path))
      for scenario in scenarios:
         check("bench.check", lambda: bench.validate(scenario, project), scenario=scenario, path=str(path))
         clean = {**scenario, "pokes": [{k: v for k, v in one.items() if k != "status_turns"}
                                        for one in scenario.get("pokes", [])],
                  "parties": [{**one, "members": [{k: v for k, v in m.items() if k != "pp"} for m in one["members"]]}
                              if "members" in one else one for one in scenario["parties"]]}
         check("bench.check", lambda: bench.validate(clean, project), scenario=clean, path=str(path))
   for scenario in scenarios:
      for _ in range(DAMAGES * both.rounds):
         given = copy.deepcopy(scenario)
         both.damage(given)
         if random.random() < 0.3:
            both.damage(given)
         try:
            found = bench.validate(given)
         except TypeError:   # a list among a party's flags stops the tool; Jade says what is wrong with it
            continue
         check("bench.check", lambda: found, scenario=given)
      check("bench.texts", lambda: [bench.choices_text(scenario.get("choices", [])),
                                    bench.answers_text(scenario.get("answers", []))],
            choices=scenario.get("choices", []), answers=scenario.get("answers", []))
      rows = [("parties", bench.PARTY_COLUMNS, scenario["parties"]),
              ("pokes", bench.POKE_COLUMNS, scenario.get("pokes", []))]
      rows += [("members", bench.MEMBER_COLUMNS, party.get("members", [])) for party in scenario["parties"]]
      for name, columns, given_rows in rows:
         for row in given_rows:
            texts = bench.cells(row, columns)
            check("bench.cells", lambda: texts, table=name, row=row)
            check("bench.cells", lambda: [bench.from_cells(texts, columns, row)], table=name, row=row, texts=texts)
   tables = {"parties": bench.PARTY_COLUMNS, "members": bench.MEMBER_COLUMNS, "pokes": bench.POKE_COLUMNS}
   for _ in range(INVENTED * both.rounds):
      name = random.choice(list(tables))
      texts = [random.choice(CELLS) if random.random() < 0.4 else "" for _ in tables[name]]
      old = random.choice([None, {"side": 4, "note": [1]}])
      check("bench.cells", lambda: [bench.from_cells(texts, tables[name], old)], table=name, row=old, texts=texts)
      text = " ".join(random.choice(PIECES) for _ in range(random.randrange(1, 6))) if random.random() < 0.5 else \
         "\n".join(random.choice(WHOLE[:7] if random.random() < 0.5 else WHOLE[7:]) for _ in range(2))
      check("bench.choices", lambda: bench.parse_choices(text), text=text)
      check("bench.answers", lambda: bench.parse_answers(text), text=text)
      wanted = "".join(random.choice(["a\n", "b\n", "c"]) for _ in range(random.randrange(4)))
      got = "".join(random.choice(["a\n", "b\n", "c"]) for _ in range(random.randrange(4)))
      check("bench.difference", lambda: next(iter(bench.expected_problems(wanted, got, "name")), None), wanted=wanted,
            got=got)
      records = [record(random) for _ in range(random.randrange(12))]
      output, status, errors = "\n".join(map(json.dumps, records)), random.choice([0, 1]), random.choice(["", " bad\n"])

      def ran() -> dict[str, Any]:
         """!The run as the editor shows it."""
         run = bench.BenchRun.from_output(output, status, errors)
         return {"transcript": run.transcript(), "errors": run.errors(), "ok": run.ok(),
                 "events": [[one.index, one.kind, one.turn, one.text, one.draws]
                            for one in run.events(set(bench.RECORD_KINDS) - {"bench"})],
                 "places": [[one.owner, one.hook, one.pc, one.file, one.line, one.col, one.template]
                            for one in run.trace_positions()]}

      check("bench.records", ran, output=output, status=status, errors=errors)
   with tempfile.TemporaryDirectory() as folder:
      (Path(folder) / "g.cpp").write_text("", encoding="utf-8")
      file = Path(folder) / "generators.json"
      base = {"schema": "capsule.generators/1", "generators": [{"name": "odd", "source": "g.cpp"},
                                                               {"name": "two", "source": "g.cpp", "description": "x"}]}
      for n in range(DAMAGES * both.rounds):
         given = copy.deepcopy(base)
         if n:
            both.damage(given)
         if not isinstance(given.get("generators", []), list):
            continue   # the tool goes through a name's letters or an object's keys here
         file.write_text(json.dumps(given), encoding="utf-8")
         check("bench.generators", lambda: {k: str(v) for k, v in tool.load_generators(file).items()}, path=str(file))


if __name__ == "__main__":
   sys.exit(parity.main(compare))
