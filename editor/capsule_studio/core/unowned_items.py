"""!A species' unowned held items: the items a creature of it met without an owner holds, each with its chance
(battle.json species `unowned_items`), and the structure's `unowned_item_roll` that lays out the one draw a battle's
start makes for each unowned battler.

    "unowned_items": [{"item": "Mana Drop", "chance": "50%"}, {"item": "Focus Lens", "chance": "5%"}]
    "unowned_item_roll": {"out_of": 100, "empty": "first"}

The engine's tools/battlec/unowned_items.py is the one authority (re-exported by battle_compiler): the most items per
species, the chance format (the battle manifest's odds: "1/20", "5%" or [n, m]), the draw's layout and every check
(through the whole battle compile: holdable items, chances adding up to at most 1, whole shares of out_of). The
order of a species' list is the draw's order.

Each editing helper is one change: call it inside one edit() of either manifest and Undo takes the whole change
back. An edit that stops data that compiled from compiling is refused with the engine's message. An item's rename
follows into the lists (core.battle.references(), kind "items"), and an item a list names cannot be removed.
"""
from __future__ import annotations

import copy
from collections.abc import Callable
from fractions import Fraction
from typing import Any

from . import battle, engine, logic
from .document import Document, DocumentError

## A parsed JSON object.
JsonDict = dict[str, Any]

## A species' key (core.battle.UNOWNED_ITEMS_KEY).
ITEMS_KEY = battle.UNOWNED_ITEMS_KEY
## An entry's item.
ITEM_KEY = "item"
## An entry's chance.
CHANCE_KEY = "chance"
## The structure's draw layout.
ROLL_KEY = "unowned_item_roll"
## The draw's outcomes.
OUT_OF_KEY = "out_of"
## Where the share of no item lies.
EMPTY_KEY = "empty"
## A percentage's denominator (chance_text()).
PERCENT = 100
## Decimal places a chance is shown with as a percentage before it is shown as a fraction.
PERCENT_PLACES = 2
## Ten: the base of those decimal places.
DECIMAL_BASE = 10


def _bc() -> Any:
   """!The engine's battle compiler.
   @return module
   """
   return engine.tool("battle_compiler")


def max_items() -> int:
   """!The most items a species lists (the engine's MAX_UNOWNED_ITEMS).
   @return the count
   """
   return int(_bc().MAX_UNOWNED_ITEMS)


def empty_places() -> list[str]:
   """!Where the share of no item may lie in the draw (the engine's UNOWNED_ITEM_EMPTY_PLACES; the first is the
   default).
   @return names
   """
   return list(_bc().UNOWNED_ITEM_EMPTY_PLACES)


def chance_of(value: Any) -> Fraction:
   """!A chance as a fraction (the engine's odds parser: "1/20", "5%", [n, m], a number).
   @param value  the manifest's chance
   @return it
   @throws DocumentError when the engine does not read it as odds of at most 1
   """
   try:
      n, m = _bc().odds(value, "chance")
   except _bc().ManifestError as e:
      raise DocumentError(str(e)) from None
   return Fraction(n, m)


def chance_text(value: Any) -> str:
   """!A chance as the editors show it: a percentage when it is one with up to two decimals, else a fraction.
   @param value  the manifest's chance
   @return "50%", "12.5%", "1/3" (the value itself when the engine cannot read it)
   """
   try:
      c = chance_of(value)
   except DocumentError:
      return str(value)
   pct = c * PERCENT
   if pct.denominator == 1:
      return f"{pct.numerator}%"
   if (pct * DECIMAL_BASE ** PERCENT_PLACES).denominator == 1:
      return f"{float(pct):g}%"
   return f"{c.numerator}/{c.denominator}"


def items_of(doc: Document, species: str) -> list[JsonDict]:
   """!A species' unowned held items, in their draw order.
   @param doc      any manifest Document of the battle
   @param species  species name
   @return [{"item", "chance"}] (copies; [] when it lists none)
   """
   given = battle.entry(doc, "species", species).get(ITEMS_KEY)
   return [copy.deepcopy(r) for r in given if isinstance(r, dict)] if isinstance(given, list) else []


def describe(doc: Document, species: str) -> str:
   """!A species' unowned held items as one line.
   @param doc      any manifest Document of the battle
   @param species  species name
   @return "Mana Drop 50%, Focus Lens 5%" (empty: none)
   """
   return ", ".join(f"{r.get(ITEM_KEY)} {chance_text(r.get(CHANCE_KEY))}" for r in items_of(doc, species))


def roll(doc: Document) -> JsonDict:
   """!The structure's draw layout as given.
   @param doc  any manifest Document of the battle
   @return {"out_of": int or None (the chances' least common multiple), "empty": a place}
   """
   given = battle.data_of(doc, ROLL_KEY).get(ROLL_KEY)
   given = given if isinstance(given, dict) else {}
   return {OUT_OF_KEY: given.get(OUT_OF_KEY), EMPTY_KEY: given.get(EMPTY_KEY, empty_places()[0])}


def table(doc: Document) -> JsonDict | None:
   """!What the engine makes of every species' list (no compile: the engine's unowned_item_table()).
   @param doc  any manifest Document of the battle
   @return None when no species lists items (or the lists do not read), else {"out_of", "empty_first", "items",
           "by_species": {species: [(item id, share, chance)]}}
   """
   try:
      return _bc().unowned_item_table(battle.merged(doc))
   except _bc().ManifestError:
      return None


def draw_text(doc: Document) -> str:
   """!The draw a battle's start makes, as one line.
   @param doc  any manifest Document of the battle
   @return "a draw of 100, nothing first" (empty: no species lists items)
   """
   t = table(doc)
   if t is None:
      return ""
   return f"a draw of {t['out_of']}, nothing {'first' if t['empty_first'] else 'last'}"


def max_out_of() -> int:
   """!The largest draw (the engine's MAX_OUT_OF: a share is 16 bits; battle_compiler re-exports it as U16_MAX).
   @return outcomes
   """
   return int(_bc().U16_MAX)


def draw_lines(doc: Document) -> list[str]:
   """!The effective draw, explained (the Structure > Unowned held items page, CLI `unowned-roll --explain`): its
   outcomes and where they come from, then each listing species' outcomes as ranges in the draw's order.
   @param doc  any manifest Document of the battle
   @return lines (a single line saying why when no species lists items or the lists do not read)
   """
   t = table(doc)
   if t is None:
      return ["No species lists unowned held items (Content > Species: Unowned items), so a battle draws nothing; "
              "the layout waits for them."]
   given = roll(doc)[OUT_OF_KEY]
   source = "given" if given is not None else "the least common multiple of the chances"
   where = "before" if t["empty_first"] else "after"
   out = [f"At a battle's start, each unowned battler holding nothing draws once: 0 to {t['out_of'] - 1} "
          f"({t['out_of']} outcomes, {source}); the share of no item lies {where} the items' shares."]
   for name, rows in t["by_species"].items():
      ranges, at = [], 0
      empty = t["out_of"] - sum(share for _i, share, _c in rows)
      if len(rows) == 1 and empty == 0:
         out.append(f"{name}: holds {t['items'][rows[0][0] - 1]} without a draw (its whole share)")
         continue
      parts = [("nothing", empty, None)] if t["empty_first"] else []
      parts += [(t["items"][ident - 1], share, c) for ident, share, c in rows]
      parts += [] if t["empty_first"] else [("nothing", empty, None)]
      for label, share, c in parts:
         if share == 0:
            continue
         odds_text = f" ({chance_text([c.numerator, c.denominator])})" if c is not None else ""
         ranges.append(f"{at}-{at + share - 1} {label}{odds_text}")
         at += share
      out.append(f"{name}: " + ", ".join(ranges))
   return out


# -- editing (inside one edit()) -------------------------------------------------------------------------------------

def _guarded(doc: Document, change: Callable[[], Any]) -> Any:
   """!Runs a change; refuses it with the engine's message when the battle data compiled before and does not after.
   @param doc     any manifest Document of the battle
   @param change  the change
   @return what change() returned
   @throws DocumentError with the engine's message
   """
   project = logic.project_of(doc)
   before = project.error_now() if project is not None else None
   result = change()
   if before is None and project is not None:
      error = project.error_now()
      if error is not None:
         raise DocumentError(error)
   return result


def _store(s: JsonDict, rows: list[JsonDict]) -> None:
   """!Writes a species' list (an empty one goes).
   @param s     the species dict
   @param rows  its entries
   @return None
   """
   if rows:
      s[ITEMS_KEY] = rows
   else:
      s.pop(ITEMS_KEY, None)


def set_item(doc: Document, species: str, item: str, chance: Any) -> bool:
   """!Lists an item for a species with its chance (a new one goes last), or changes the chance of one it lists.
   @param doc      any manifest Document of the battle
   @param species  species name
   @param item     item name
   @param chance   the chance ("5%", "1/20", [n, m])
   @return True when the list changed
   @throws DocumentError for an unknown item, a chance that does not read or is 0, a full list, or the engine's
           refusal (an item that is not holdable, chances above 1, no whole share of the draw)
   """
   if item not in [e.get("name") for e in battle.entries(doc, "items")]:
      raise DocumentError(f"no item {item!r}")
   if chance_of(chance) == 0:
      raise DocumentError("a chance above 0 (remove the item instead)")
   s = battle.entry(doc, "species", species)
   rows = items_of(doc, species)
   at = next((k for k, r in enumerate(rows) if r.get(ITEM_KEY) == item), None)
   if at is not None and rows[at].get(CHANCE_KEY) == chance:
      return False
   if at is None and len(rows) >= max_items():
      raise DocumentError(f"{species} lists {max_items()} items already (the most)")

   def change() -> None:
      """!The list with the item set."""
      if at is None:
         rows.append({ITEM_KEY: item, CHANCE_KEY: chance})
      else:
         rows[at][CHANCE_KEY] = chance
      _store(s, rows)
   _guarded(doc, change)
   return True


def remove_item(doc: Document, species: str, item: str) -> bool:
   """!Takes an item out of a species' list.
   @param doc      any manifest Document of the battle
   @param species  species name
   @param item     item name
   @return True when it was listed
   """
   s = battle.entry(doc, "species", species)
   rows = items_of(doc, species)
   kept = [r for r in rows if r.get(ITEM_KEY) != item]
   if len(kept) == len(rows):
      return False
   _guarded(doc, lambda: _store(s, kept))
   return True


def move_item(doc: Document, species: str, item: str, offset: int) -> bool:
   """!Moves an item up (-1) or down (+1) in a species' list (the draw's order).
   @param doc      any manifest Document of the battle
   @param species  species name
   @param item     item name
   @param offset   -1 or +1
   @return True when it moved (False: not listed, or already at that end)
   """
   s = battle.entry(doc, "species", species)
   rows = items_of(doc, species)
   at = next((k for k, r in enumerate(rows) if r.get(ITEM_KEY) == item), None)
   to = at + offset if at is not None else -1
   if at is None or not 0 <= to < len(rows):
      return False
   rows[at], rows[to] = rows[to], rows[at]
   _store(s, rows)
   return True


def set_roll(doc: Document, out_of: int | None, empty: str | None = None) -> bool:
   """!Sets the structure's draw layout (the defaults, out_of None and the first empty place, drop the section).
   @param doc     any manifest Document of the battle
   @param out_of  the draw's outcomes, or None: the chances' least common multiple
   @param empty   where the share of no item lies (empty_places()), or None: keep it
   @return True when it changed
   @throws DocumentError for an unknown place, or the engine's refusal (a chance that is no whole share of out_of,
           with the species' lists)
   """
   now = roll(doc)
   empty = now[EMPTY_KEY] if empty is None else empty
   if empty not in empty_places():
      raise DocumentError(f"empty: one of {', '.join(empty_places())}, got {empty!r}")
   if (now[OUT_OF_KEY], now[EMPTY_KEY]) == (out_of, empty):
      return False
   data = battle.data_of(doc, ROLL_KEY)

   def change() -> None:
      """!The section with the new layout (gone at the defaults)."""
      section: JsonDict = {}
      if out_of is not None:
         section[OUT_OF_KEY] = int(out_of)
      if empty != empty_places()[0]:
         section[EMPTY_KEY] = empty
      if section:
         data[ROLL_KEY] = section
      else:
         data.pop(ROLL_KEY, None)
   _guarded(doc, change)
   return True
