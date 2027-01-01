"""!The sample's logic: a battle manifest's parties at a glance, and changes to their rewards."""
from __future__ import annotations

from dataclasses import dataclass
from typing import Any

## Schema of the battle manifest.
BATTLE_SCHEMA = "capsule.battle/1"
## Highest reward base of a party (the engine keeps it in 16 bits).
MAX_REWARD = 2**16 - 1
## A percentage's whole.
PERCENT = 100
## Added before a division by PERCENT, so that it rounds to the nearest.
PERCENT_HALF = PERCENT // 2


@dataclass(frozen=True)
class Opponent:
   """!One party."""
   ## Its name.
   name: str
   ## Its creatures as (species, level).
   members: list[tuple[str, int]]
   ## Its reward base.
   reward: int
   ## Whether the player can run from it.
   escape: bool

   def highest_level(self) -> int:
      """!The level of its strongest creature.
      @return level, 0 without creatures
      """
      return max((level for _species, level in self.members), default=0)


def opponents(battle: dict[str, Any]) -> list[Opponent]:
   """!The parties.
   @param battle  the battle manifest
   @return Opponents, in the manifest's order
   """
   return [Opponent(p["name"], [(m["species"], m["level"]) for m in p.get("members", [])], p.get("reward", 0),
                    p.get("escape", True))
           for p in battle.get("parties", [])]


def party(battle: dict[str, Any], name: str) -> dict[str, Any]:
   """!A party of the manifest, to change.
   @param battle  the battle manifest
   @param name    its name
   @return its record
   @throws ValueError when there is none
   """
   for p in battle.get("parties", []):
      if p["name"] == name:
         return p
   raise ValueError(f"no party is called {name!r}")


def set_reward(battle: dict[str, Any], name: str, text: str) -> None:
   """!Sets a party's reward from what was typed.
   @param battle  the battle manifest
   @param name    the party
   @param text    the reward
   @return None
   @throws ValueError when the text is no reward
   """
   try:
      reward = int(text)
   except ValueError:
      reward = -1
   if not 0 <= reward <= MAX_REWARD:
      raise ValueError(f"a reward is a whole number from 0 to {MAX_REWARD}, not {text!r}")
   party(battle, name)["reward"] = reward


def set_escape(battle: dict[str, Any], name: str, allowed: bool) -> None:
   """!Sets whether the player can run from a party.
   @param battle   the battle manifest
   @param name     the party
   @param allowed  True when they can (what a party without the key allows)
   @return None
   """
   record = party(battle, name)
   if allowed:
      record.pop("escape", None)
   else:
      record["escape"] = False


def raise_rewards(battle: dict[str, Any], percent: int) -> int:
   """!Raises every party's reward, rounded to the nearest whole number.
   @param battle   the battle manifest
   @param percent  by how much
   @return how many rewards changed
   """
   changed = 0
   for p in battle.get("parties", []):
      before = p.get("reward", 0)
      after = min((before * (PERCENT + percent) + PERCENT_HALF) // PERCENT, MAX_REWARD)
      if after != before:
         p["reward"] = after
         changed += 1
   return changed
