"""!What every subject of compare_project.py shares: a case is a folder of files and one thing done with them, by the
Python editor in one copy of the folder and by Turquoise in another; the answers and the files afterwards must be the
same."""
from __future__ import annotations

import json
import random
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## Marks a path in the case's folder.
HERE = "@/"


@dataclass
class Case:
   """!One comparison."""

   ## What is done, as the probe knows it.
   do: str
   ## The values it is done with; texts that start with HERE are paths in the case's folder.
   values: JsonDict
   ## The same with the Python editor: gets the folder and gives the answer.
   python: Callable[[Path], Any]
   ## The files it starts with, by their paths in the folder.
   files: dict[str, str | bytes] = field(default_factory=dict)
   ## Turns an answer into what is compared, for known differences in wording.
   seen: Callable[[Any], Any] | None = None


def write_files(folder: Path, files: dict[str, str | bytes]) -> None:
   """!Writes a case's files.
   @param folder  where to
   @param files   their contents by path
   """
   folder.mkdir(parents=True, exist_ok=True)
   for name, content in files.items():
      path = folder / name
      path.parent.mkdir(parents=True, exist_ok=True)
      path.write_bytes(content if isinstance(content, bytes) else content.encode("utf-8"))


def placed(value: Any, folder: Path) -> Any:
   """!Values with the paths of a folder in them.
   @param value   values with HERE marks
   @param folder  the folder
   @return the values
   """
   if isinstance(value, str) and value.startswith(HERE):
      return str(folder / value[len(HERE):]) if value != HERE else str(folder)
   if isinstance(value, list):
      return [placed(v, folder) for v in value]
   if isinstance(value, dict):
      return {placed(k, folder): placed(v, folder) for k, v in value.items()}
   return value


def dumped(data: Any) -> str:
   """!JSON text for a file.
   @param data  the value
   @return the text
   """
   return json.dumps(data, ensure_ascii=False)


def spoiled(rng: random.Random, value: Any) -> Any:
   """!A value of a wrong kind in place of one of a manifest's values, chosen at random.
   @param rng    the random source
   @param value  the manifest
   @return a copy with one thing wrong
   """
   value = json.loads(json.dumps(value))
   at = value
   while True:
      keys = list(at) if isinstance(at, dict) else list(range(len(at)))
      if not keys:
         return value
      key = rng.choice(keys)
      if isinstance(at[key], (dict, list)) and at[key] and rng.random() < 0.7:
         at = at[key]
         continue
      way = rng.randrange(4)
      if way == 0 and isinstance(at, dict):
         del at[key]
      elif way == 1 and isinstance(at, dict):
         at["odd_" + str(key)] = at.pop(key)
      else:
         # Python goes through a text given for a list or an object letter by letter; nobody means that.
         texts = () if isinstance(at[key], (list, dict)) else ("", "odd", "Größe")
         at[key] = rng.choice((None, -1, 1.5, [], {}, 70000, ["x"], *texts))
      return value
