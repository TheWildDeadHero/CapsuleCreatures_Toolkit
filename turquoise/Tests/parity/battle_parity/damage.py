"""!Random changes and damage of battle manifests and effect code."""
from __future__ import annotations

import copy
import random
import re
from typing import Any

## Values that seldom fit where they are put.
ODD = (None, True, False, 0, 1, -1, 2, 7, 255, 256, 65535, 65536, 2**31, -(2**31), 1.5, "", " ", "x", "hp", "1/2",
       "level",
       "level + 1", "level >", "2 * power", [], {}, [1, 2], [0, 0], ["x"], {"x": 1}, [[1, 2]], "30%", "é", "{user}")
UNKNOWN = "unheard_of"
## Words of the effect language that take another's place.
WORDS = ("damage", "yield", "stop", "holder", "target", "user", "other", "if", "else", "when", "on", "hit", "start",
         "end",
         "residual", "point", "modify", "by", "to", "let", "chance", "stat", "stage", "status", "volatile", "weather",
         "has", "self", "fail", "say", "text", "cue", "delay", "not", "and", "or", "0", "1", "3", "300", "70000", "-1",
         "1.5",
         "{", "}", "(", ")", ";", ",", ".", "==", "<", ">", "+", "-", "*", "/", "%", "\"x\"", "true", "each", "field",
         "side",
         "tags", "announce", "sub", "call", "return", "random", "min", "max", "#", "@", "'", "\n", "move", "passive")
TOKEN = re.compile(r"\"[^\"\n]*\"|#[^\n]*|[A-Za-z_]\w*|\d+(?:\.\d+)?|[^\s\w]|\s+")
## How often damage takes a value from elsewhere in the manifest instead of an odd one.
BORROWED = 0.6


def places(value: Any, found: list[tuple[Any, Any]]) -> list[tuple[Any, Any]]:
   """!Every place inside a value.
   @param value  the value
   @param found  collects (container, key)
   @return found
   """
   if isinstance(value, dict):
      for key in value:
         found.append((value, key))
         places(value[key], found)
   elif isinstance(value, list):
      for i in range(len(value)):
         found.append((value, i))
         places(value[i], found)
   return found


def number_near(rng: random.Random, value: int) -> int:
   """!A number close to another.
   @param rng    the source of randomness
   @param value  the number
   @return the new one
   """
   return rng.choice((value + 1, value - 1, -value, value * 2, value * 100, value // 2))


def damage(rng: random.Random, data: Any) -> None:
   """!Changes one place of a manifest.
   @param rng   the source of randomness
   @param data  the manifest (changed)
   """
   found = places(data, [])
   # a list of lists such as a record layout has many places, so a depth is chosen first
   box, key = rng.choice(found)
   way = rng.randrange(8)
   if way == 0:
      del box[key]
   elif way == 1:
      box[key] = copy.deepcopy(rng.choice(ODD))
   elif way == 2 and isinstance(box, list):
      box.insert(rng.randrange(len(box) + 1), copy.deepcopy(box[key]))
   elif way == 3 and isinstance(box, dict):
      box[rng.choice((UNKNOWN, *[k for b,
                                 k in rng.choices(found, k=3) if isinstance(b, dict)]))] = copy.deepcopy(box[key])
   elif way == 4 and isinstance(box, list):
      rng.shuffle(box)
   elif isinstance(box[key], int) and not isinstance(box[key], bool):
      box[key] = number_near(rng, box[key])
   else:
      same = [b[k] for b, k in found if type(b[k]) is type(box[key])]
      box[key] = copy.deepcopy(rng.choice(same) if rng.random() < BORROWED else rng.choice(ODD))


def damage_code(rng: random.Random, text: str) -> str:
   """!Changes one word of effect code.
   @param rng   the source of randomness
   @param text  the code
   @return the new code
   """
   tokens = TOKEN.findall(text)
   solid = [i for i, t in enumerate(tokens) if t.strip()]
   if not solid:
      return rng.choice(WORDS)
   i = rng.choice(solid)
   way = rng.randrange(6)
   if way == 0:
      del tokens[i]
   elif way == 1:
      tokens.insert(i, rng.choice(WORDS) + " ")
   elif way == 2:
      tokens[i] = rng.choice(WORDS)
   elif way == 3:
      tokens[i] = tokens[rng.choice(solid)]
   elif way == 4:
      j = rng.choice(solid)
      tokens[i], tokens[j] = tokens[j], tokens[i]
   else:
      j = min(len(tokens), i + rng.randrange(1, 40))
      tokens[i:i] = tokens[i:j]
   return "".join(tokens)
