#!/usr/bin/env python3
"""!Compares Jade's rulesets with the engine's tools/ruleset_compiler.py (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import sys
from typing import Any

import battle_data
import parity

## Expressions put into a formula, right and wrong.
EXPRESSIONS = ("n", "1 +", "n / 0", "n / n", "(n", "n n", "min(n)", "nothing", "sin(n)", "n $ 1", "99999999999",
               "n * 99999999",
               "n * n * n * n", "isqrt(0 - n)", "isqrt_ceil(n)", "n << 40", "n << 3 | 5", "n % 7 - n", "~n & 255",
               "-n ^ n",
               "if(n > 3, n, 3)", "clamp(n, 2, 9)", "abs(0 - n)", "!n || n && 0", "n.5", "a.b", "n >= 2 == 1", "", 5,
               "n >> n",
               "max(n, 4) / 3", "\u00e9", "\U0001f600", "abs(n - 50)", "A + n", "n / (0 - 3)", "(0 - n) % 5")
## Damaged rulesets per file and round.
DAMAGED = 12
## Runs of each pipeline per file and round.
RUNS = 2


def compare(both: parity.Both) -> None:
   """!Compares checking, writing and running rulesets.
   @param both  both sides
   @return None
   """
   import battle_compiler as bc
   import ruleset_compiler as rc

   def compiled(data: Any) -> list[str]:
      """!The C++ of a ruleset."""
      ruleset = rc.load(data, "here")
      return rc.emit_functions(ruleset) + rc.emit_pipelines(rc.bind(ruleset, None, "here"))

   def variables(bound: Any, name: str, values: dict[str, int], add: int, roll: int) -> list[Any]:
      """!Every variable after a run."""
      run = rc.run_pipeline(bound, name, values, lambda _name, value: value + add, roll)
      return [[k, v] for k, v in run["vars"].items()]

   known = (rc.RulesetError,)
   for path in battle_data.files_of(both, rc.SCHEMA):
      data = bc.strip(json.loads(path.read_text(encoding="utf-8")))
      battle_data.check(both, "ruleset.compile", lambda d=data: compiled(d), known, data=data)
      ruleset = rc.load(data, "here")
      try:
         bound = rc.bind(ruleset, None, "here")
      except rc.RulesetError:   # only valid with its battle's numbers
         bound = {"pipelines": {}}
      for name, pipeline in bound["pipelines"].items():
         ranges = rc.pipeline_inputs(bound["battle"])[name]
         for _ in range(RUNS):
            values = {k: both.random.randint(*ranges[k]) for k in pipeline["inputs"]}
            add, roll = both.random.randrange(9), both.random.randrange(200)
            battle_data.check(both, "ruleset.pipeline", lambda: variables(bound, name, values, add, roll), known,
                              data=data, name=name, values=values, add=add, roll=roll)
      for _ in range(both.rounds * DAMAGED):
         broken = both.damage(copy.deepcopy(data))
         battle_data.check(both, "ruleset.compile", lambda: compiled(broken), known, data=broken)
      for text in EXPRESSIONS:
         changed = copy.deepcopy(data)
         changed.setdefault("inputs", {})["n"] = [1, 100]
         changed.setdefault("constants", {})["A"] = -7
         changed["formulas"]["tried"] = {"args": ["n"], "expr": text, "range": [0, 1000]}
         battle_data.check(both, "ruleset.compile", lambda: compiled(changed), known, data=changed)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
