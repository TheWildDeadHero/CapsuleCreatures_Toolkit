"""!The limit registry (limits.json) and a game's combined profile: the strictest value over all its targets."""
from __future__ import annotations

import json
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from .manifest import PackageError, TargetPackage

## The registry, beside this folder.
REGISTRY_FILE = Path(__file__).resolve().parent.parent / "limits.json"
## The registry's format.
REGISTRY_SCHEMA = "capsule.target_limits/1"
## Numbers in a size: width and height.
SIZE_LENGTH = 2
## Each type's only way to merge (written out in limits.json too, for its readers).
MERGES = {"number": "min", "size": "min", "set": "common", "flag": "all"}


def _is_number(value: Any) -> bool:
   """!Whether a value is a whole number of at least 0 (true and false are not).
   @param value  the value
   @return True when it is
   """
   return isinstance(value, int) and not isinstance(value, bool) and value >= 0


def _fits(kind: str, value: Any) -> bool:
   """!Whether a value is of a limit's type.
   @param kind   the type (MERGES)
   @param value  the value
   @return True when it is
   """
   if kind == "number":
      return _is_number(value)
   if kind == "flag":
      return isinstance(value, bool)
   if not isinstance(value, list):
      return False
   if kind == "size":
      return len(value) == SIZE_LENGTH and all(_is_number(v) for v in value)
   return all(isinstance(v, str) and v for v in value) and len(set(value)) == len(value)


@dataclass(frozen=True)
class Limit:
   """!One limit's entry in the registry."""
   ## Its key.
   key: str
   ## Its type: number, size, set or flag.
   kind: str
   ## The value of a package that leaves it out.
   default: Any
   ## What it limits, for messages.
   text: str

   def merged(self, values: Sequence[Any]) -> Any:
      """!The strictest of several targets' values.
      @param values  one value per target, at least one
      @return the value every target takes
      """
      kind = self.kind
      if kind == "number":
         return min(values)
      if kind == "flag":
         return all(values)
      if kind == "size":
         return [min(axis) for axis in zip(*values)]
      return [v for v in values[0] if all(v in other for other in values)]


@dataclass(frozen=True)
class Profile:
   """!What a game may use on every one of its targets."""
   ## Merged values by key.
   values: dict[str, Any]
   ## For each key, the ids of the targets that hold it at its value (empty when only all of them together do, such
   ## as buttons that each lack another one).
   sources: dict[str, list[str]]


def registry(path: Path = REGISTRY_FILE) -> dict[str, Limit]:
   """!Reads the registry.
   @param path  limits.json
   @return limits by key
   @throws PackageError when it does not fit its format
   """
   try:
      data = json.loads(path.read_text(encoding="utf-8"))
      if data["schema"] != REGISTRY_SCHEMA:
         raise ValueError(f"the schema is not {REGISTRY_SCHEMA}")
      out = {}
      for key, row in data["limits"].items():
         if MERGES.get(row["type"]) != row["merge"] or not _fits(row["type"], row["default"]):
            raise ValueError(f"{key}: its type, merge and default do not go together")
         out[key] = Limit(key, row["type"], row["default"], row["text"])
   except (OSError, ValueError, KeyError, TypeError, AttributeError) as e:
      raise PackageError(f"cannot read {path}: {e!r}") from None
   return out


def check_limits(package: TargetPackage, known: dict[str, Limit]) -> None:
   """!Checks the limits a package sets.
   @param package  the package
   @param known    the registry
   @return None
   @throws PackageError for an unknown key or a value of another type
   """
   problems = []
   for key, value in package.limits.items():
      if key not in known:
         problems.append(f"limits.{key}: unknown limit")
      elif not _fits(known[key].kind, value):
         problems.append(f"limits.{key}: has to be a {known[key].kind}; got {value!r}")
   if problems:
      raise PackageError("\n   ".join([f"{package.folder}:"] + problems))


def profile(packages: Sequence[TargetPackage], known: dict[str, Limit]) -> Profile:
   """!The combined profile of a game's targets.
   @param packages  the targets, at least one
   @param known     the registry
   @return the profile
   @throws PackageError when there is no target
   """
   if not packages:
      raise PackageError("a profile needs at least one target")
   values, sources = {}, {}
   for key, limit in known.items():
      given = {p.target_id: p.limits.get(key, limit.default) for p in packages}
      values[key] = limit.merged(list(given.values()))
      sources[key] = [i for i, v in given.items() if limit.merged([v, values[key]]) == v]
   return Profile(values, sources)
