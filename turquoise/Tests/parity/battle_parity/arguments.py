"""!Random arguments for the battle data's edit functions, from what the open data holds at that moment."""
from __future__ import annotations

import copy
import random
from collections.abc import Callable
from typing import Any

from .damage import ODD, number_near

## An argument's generator: gives a value for the open project.
Maker = Callable[[random.Random, Any], Any]
UNKNOWN = "unheard_of"
NEW_NAMES = ("fresh", "second", "third_one", "a", "zz9", "Fresh Name", "hp", "level", "", " ", " padded ", "9lives",
             "Ünder", "it")
TEXTS = ("Text", "A longer text", "", " ", " padded ", "é", "{user} did", "x", "10%")
EXPRESSIONS = ("level", "level + 1", "min(level, 5)", "level *", "", "0", "1 << 40", "unknown + 1", "7 / 2", "(level)",
               "~level & 3",
               "level >= 5 && level < 10", "species.x", "stat_genes", "if(level > 3, 1, 2)")
PLATFORMS = ("gba", "pc", "desktop", "nowhere")
## How often a wrong name is given, and how often an optional argument is left out.
WRONG, LEFT_OUT = 0.07, 0.5


class LeftOut:
   """!Stands for an argument that is not given."""


def names(key: str) -> Maker:
   """!A name of one of the battle data's lists.
   @param key  the list
   @return the generator
   """
   def make(rng: random.Random, project: Any) -> Any:
      """!Picks one."""
      from capsule_studio.core import battle
      data = battle.data_of(project.battle, key).get(key)
      found = list(data) if isinstance(data, dict) else [e.get("name") for e in data or [] if isinstance(e, dict)]
      found = [n for n in found if isinstance(n, str)]
      return UNKNOWN if not found or rng.random() < WRONG else rng.choice(found)
   return make


def found(give: Callable[[Any], list[Any]]) -> Maker:
   """!A name from a list the editor's own core gives.
   @param give  gives the names for a project
   @return the generator
   """
   def make(rng: random.Random, project: Any) -> Any:
      """!Picks one."""
      try:
         listed = give(project)
      except (TypeError, ValueError, KeyError, AttributeError, IndexError):   # odd data can stop the Python core
         listed = []
      return UNKNOWN if not listed or rng.random() < WRONG else rng.choice(listed)
   return make


def one_of(*choices: Any) -> Maker:
   """!One of some values.
   @param choices  the values
   @return the generator
   """
   return lambda rng, _project: copy.deepcopy(rng.choice(choices))


def number(low: int, high: int) -> Maker:
   """!A whole number.
   @param low   the lowest
   @param high  the highest
   @return the generator
   """
   return lambda rng, _project: rng.randint(low, high)


def maybe(make: Maker) -> Maker:
   """!An argument that is often left out.
   @param make  its generator
   @return the generator
   """
   return lambda rng, project: LeftOut if rng.random() < LEFT_OUT else make(rng, project)


def or_none(make: Maker) -> Maker:
   """!An argument that may be None.
   @param make  its generator
   @return the generator
   """
   return lambda rng, project: None if rng.random() < LEFT_OUT / 2 else make(rng, project)


def mixed(*makers: Maker) -> Maker:
   """!What one of some generators gives.
   @param makers  the generators
   @return the generator
   """
   return lambda rng, project: rng.choice(makers)(rng, project)


def many(make: Maker, most: int = 3, unlike: int | None = None) -> Maker:
   """!A list of values.
   @param make    one value's generator
   @param most    the most values
   @param unlike  a count no page gives as a list
   @return the generator
   """
   counts = [n for n in range(most + 1) if n != unlike]
   return lambda rng, project: [make(rng, project) for _ in range(rng.choice(counts))]


def fitting(choice: str, value: str, makers: dict[str, Maker]) -> dict[str, Maker]:
   """!Two arguments of which the second must fit the first (a field and its value): the forms only the command line
   gives a field in, such as text for a list, are not made.
   @param choice  the first argument
   @param value   the second
   @param makers  the second's generator for each value of the first
   @return both arguments
   """
   drawn: list[str] = []

   def choose(rng: random.Random, _project: Any) -> str:
      """!Draws the first."""
      drawn[:] = [rng.choice(list(makers))]
      return drawn[0]
   return {choice: choose, value: lambda rng, project: makers[drawn[0]](rng, project)}


NEW = one_of(*NEW_NAMES)
TEXT = one_of(*TEXTS)
EXPRESSION = one_of(*EXPRESSIONS)
INDEX = number(-1, 6)
DELTA = one_of(-2, -1, -1, 1, 1, 2)
FLAG = one_of(True, False)
TARGETS = many(one_of(*PLATFORMS[:1]), 1)


def anything(rng: random.Random, project: Any) -> Any:
   """!Any JSON value, often one the data already has somewhere.
   @param rng      the source of randomness
   @param project  the open project
   @return the value
   """
   if rng.random() < WRONG * 5:
      return copy.deepcopy(rng.choice(ODD))
   value: Any = project.structure.data if rng.random() < LEFT_OUT else project.battle.data
   while isinstance(value, (dict, list)) and value and rng.random() < 0.85:
      value = rng.choice(list(value.values()) if isinstance(value, dict) else value)
   if isinstance(value, int) and not isinstance(value, bool) and rng.random() < LEFT_OUT:
      return number_near(rng, value)
   return copy.deepcopy(value)
