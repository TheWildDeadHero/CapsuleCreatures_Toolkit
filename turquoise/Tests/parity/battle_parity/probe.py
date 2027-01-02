"""!Asks ProjectTurquoise's development program a batch of questions."""
from __future__ import annotations

import json
import subprocess
from collections.abc import Sequence
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]


def ask(probe: Path, requests: Sequence[JsonDict]) -> list[JsonDict]:
   """!Runs the program over all requests.
   @param probe     the program
   @param requests  the requests
   @return one answer per request: {"ok": value} or {"error": words}
   @throws RuntimeError when it stops before the last one
   """
   lines = "".join(json.dumps(r) + "\n" for r in requests)
   done = subprocess.run([str(probe)], input=lines, capture_output=True, text=True, check=False)
   answers = [json.loads(line) for line in done.stdout.splitlines()]
   if len(answers) != len(requests):
      crashed = json.dumps(requests[len(answers)])[:2000]
      raise RuntimeError(f"the probe stopped at request {len(answers)}: {crashed}\n{done.stderr[-2000:]}")
   return answers
