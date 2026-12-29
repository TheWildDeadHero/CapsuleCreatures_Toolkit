"""!The battle's context (engine D-51, tools/battlec/context.py): the structure manifest's "battle_context" section,
the names effect logic compares what a battle is about with.

    "battle_context": {"encounter_methods": ["walk", "wade"], "map_kinds": ["meadow", "deep"],
                       "battle_kinds": ["roaming", "party"], "times_of_day": ["light", "dark"]}

The game fills capsule::battle::Setup::context when it sets a battle up (the encounter method that started it, the
map's kind, its kind of battle); effect logic reads it as `field.encounter_method`, `field.map_kind`,
`field.battle_kind`, and the clock's `field.time_of_day`, compared with these names (`field.map_kind == deep`).
Every list is optional. encounter_methods and map_kinds are the world's in its order (the world's compile checks
them: from_world() copies them); times_of_day defaults to the transformation's time_of_day context value's values.

The engine's tools/battlec/context.py is the one authority (re-exported by battle_compiler): the lists, the limits,
every check (through the whole battle compile). Each editing helper is one change: call it inside one edit() of the
structure manifest; an edit that stops data that compiled from compiling is refused with the engine's message.

Renames follow (D-52): a name renamed (rename(), or set_names() with one name changed in its place) is rewritten in
the effect logic that compares with it (core.logic.references(): the .ceffect sources, the items' use logic among
them, and the manifests' point handler code) and in the plugins' data, through their rename hooks (RenameChange.kind
is the list's key, "map_kinds" for example: the capture devices' conditions follow so). A name the logic or a
plugin's data still uses cannot be taken out: the refusal names where it is used.
"""
from __future__ import annotations

import json
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from typing import Any

from .. import battle, engine, logic
from ..document import Document, DocumentError

## A parsed JSON object.
JsonDict = dict[str, Any]

## The structure manifest's section.
CONTEXT_KEY = "battle_context"
## The list of the clock's periods (defaulted from the transformation).
TIMES_KEY = "times_of_day"
## The world's lists the section copies (from_world()).
WORLD_LISTS = ("encounter_methods", "map_kinds")
## The world manifest's key of a method's name.
NAME_KEY = "name"
## The transformation section and its context values (the default periods).
TRANSFORMATION_KEY = "transformation"
## Its context values.
CONTEXT_VALUES_KEY = "context_values"
## The read each list names (the Logic page's reads, the report).
READS = {"encounter_methods": "field.encounter_method", "map_kinds": "field.map_kind",
         "battle_kinds": "field.battle_kind", "times_of_day": "field.time_of_day"}
## How many places a refused removal names.
USES_SHOWN = 5


def _bc() -> Any:
   """!The engine's battle compiler.
   @return module
   """
   return engine.tool("battle_compiler")


def lists() -> list[str]:
   """!The section's lists, in the engine's order.
   @return keys
   """
   return list(_bc().BATTLE_CONTEXT_LISTS)


def _check_list(key: str) -> None:
   """!Refuses a key that is not one of the lists.
   @param key  a list key
   @return None
   @throws DocumentError for another key
   """
   if key not in lists():
      raise DocumentError(f"no battle context list {key!r} (lists: {', '.join(lists())})")


def given(doc: Document) -> JsonDict:
   """!The section as given.
   @param doc  any manifest Document of the battle
   @return the dict ({} when not stated)
   """
   value = battle.data_of(doc, CONTEXT_KEY).get(CONTEXT_KEY)
   return value if isinstance(value, dict) else {}


def clock_periods(doc: Document) -> list[str]:
   """!The transformation's time_of_day values (the default periods).
   @param doc  any manifest Document of the battle
   @return names ([] without them)
   """
   t = battle.data_of(doc, TRANSFORMATION_KEY).get(TRANSFORMATION_KEY)
   values = t.get(CONTEXT_VALUES_KEY) if isinstance(t, dict) else None
   for cv in values if isinstance(values, list) else []:
      if isinstance(cv, dict) and cv.get(NAME_KEY) == _bc().TIME_OF_DAY and isinstance(cv.get("values"), list):
         return [str(v) for v in cv["values"]]
   return []


def names(doc: Document, key: str) -> list[str]:
   """!A list's names as the engine reads them (times_of_day: its default when the section gives none).
   @param doc  any manifest Document of the battle
   @param key  a list key
   @return names
   """
   _check_list(key)
   g = given(doc)
   if key == TIMES_KEY and key not in g:
      return clock_periods(doc)
   value = g.get(key)
   return [str(x) for x in value] if isinstance(value, list) else []


def is_given(doc: Document, key: str) -> bool:
   """!Whether the section gives a list (else: none, or times_of_day's default).
   @param doc  any manifest Document of the battle
   @param key  a list key
   @return True when given
   """
   _check_list(key)
   return key in given(doc)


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


def _follow(doc: Document, key: str, old: str, new: str | None, label: str) -> list[str]:
   """!The places naming a list's name: the effect logic (core.logic.references()) and the plugins' data (their
   rename hooks, core.battle.run_rename_hooks(), with the list's key as the kind); with new, renames them inside the
   edit running now (one undo step).
   @param doc    any manifest Document of the battle
   @param key    a list key
   @param old    the name
   @param new    its new name, or None to only look
   @param label  undo label
   @return "where" strings
   @throws DocumentError when a source does not parse, or a plugin's hook fails
   """
   found = logic.references(doc, (key,), old, new, label)
   found += battle.run_rename_hooks(logic.project_of(doc), key, old, new, label)
   return found


def uses(doc: Document, key: str, name: str) -> list[str]:
   """!Where a list's name is used (CLI `context uses`; a removal is refused while there are places).
   @param doc   any manifest Document of the battle
   @param key   a list key
   @param name  the name
   @return "where" strings
   @throws DocumentError when a source does not parse
   """
   _check_list(key)
   return _follow(doc, key, name, None, "")


def renamed_pair(before: Sequence[str], after: Sequence[str]) -> tuple[str, str] | None:
   """!The rename a new list makes of an old one: the same length, one name changed in its place (the old name gone,
   the new one not there before).
   @param before  the names now
   @param after   the names wanted
   @return (old, new), or None when the change is not one rename
   """
   if len(before) != len(after):
      return None
   changed = [(a, b) for a, b in zip(before, after) if a != b]
   if len(changed) != 1:
      return None
   old, new = changed[0]
   return (old, new) if old not in after and new not in before else None


def _refuse_removed(doc: Document, key: str, removed: Sequence[str]) -> None:
   """!Refuses taking out names the logic or a plugin's data uses.
   @param doc      any manifest Document of the battle
   @param key      a list key
   @param removed  the names leaving the list
   @return None
   @throws DocumentError naming the first used name and where it is used
   """
   for name in removed:
      where = uses(doc, key, name)
      if where:
         shown = ", ".join(logic.per_owner(where)[:USES_SHOWN])
         raise DocumentError(f"{key} {name!r} is still used by: {shown} (rename it in its place instead, or "
                             "change what uses it first)")


def set_names(doc: Document, key: str, values: Sequence[str] | None) -> list[str]:
   """!Sets a list (None: takes it out; the section goes when it is empty). One name changed in its place is a rename:
   the logic and the plugins' data naming it follow (renamed_pair()); a name taken out that is still used is refused.
   @param doc     any manifest Document of the battle
   @param key     a list key
   @param values  the names in order, or None
   @return the places a rename rewrote ([] for none)
   @throws DocumentError for a bad name, a used name taken out, or data the engine then refuses
   """
   _check_list(key)
   data = battle.data_of(doc, CONTEXT_KEY)
   before = names(doc, key)
   after = [str(v) for v in values] if values is not None else (clock_periods(doc) if key == TIMES_KEY else [])
   pair = renamed_pair(before, after)
   _refuse_removed(doc, key, [n for n in before if n not in after and (pair is None or n != pair[0])])
   followed = []

   def change() -> None:
      """!Follows a rename, then writes the list.
      @return None
      """
      if pair is not None:
         followed.extend(_follow(doc, key, pair[0], pair[1], f"Rename {key} {pair[0]}"))
      section = data.get(CONTEXT_KEY) if isinstance(data.get(CONTEXT_KEY), dict) else {}
      if values is None:
         section.pop(key, None)
      else:
         section[key] = [str(v) for v in values]
      if section:
         data[CONTEXT_KEY] = section
      else:
         data.pop(CONTEXT_KEY, None)

   _guarded(doc, change)
   return followed


def rename(doc: Document, key: str, old: str, new: str) -> list[str]:
   """!Renames one of a list's names in its place (times_of_day without a list of its own: the list is written from
   the transformation's periods); the logic and the plugins' data naming it follow, in the same undo step.
   @param doc  any manifest Document of the battle
   @param key  a list key
   @param old  the name
   @param new  its new name
   @return the places rewritten
   @throws DocumentError for a name the list lacks, an empty or taken new name, or data the engine then refuses
   """
   now = names(doc, key)
   new = new.strip() if isinstance(new, str) else ""
   if old not in now:
      raise DocumentError(f"{key} has no {old!r} (names: {', '.join(now) or 'none'})")
   if not new:
      raise DocumentError("names can't be empty")
   if new == old:
      return []
   if new in now:
      raise DocumentError(f"{key} already has {new!r}")
   return set_names(doc, key, [new if n == old else n for n in now])


def world_lists(world: Mapping[str, Any]) -> dict[str, list[str]]:
   """!A world manifest's encounter method names and map kinds.
   @param world  the world manifest (capsule.world/1)
   @return {"encounter_methods": names, "map_kinds": names}
   """
   methods = world.get("encounter_methods")
   kinds = world.get("map_kinds")
   return {"encounter_methods": [str(m[NAME_KEY]) for m in methods if isinstance(m, dict) and NAME_KEY in m]
           if isinstance(methods, list) else [],
           "map_kinds": [str(k) for k in kinds if isinstance(k, str)] if isinstance(kinds, list) else []}


def read_world(path: str | Path) -> JsonDict:
   """!A world manifest from its file (from_world(), check_world()).
   @param path  world.json
   @return the manifest
   @throws DocumentError when it does not read
   """
   try:
      data = json.loads(Path(path).read_text(encoding="utf-8"))
   except (OSError, json.JSONDecodeError) as e:
      raise DocumentError(f"{path}: {e}") from None
   if not isinstance(data, dict):
      raise DocumentError(f"{path}: not a world manifest")
   return data


def from_world(doc: Document, world: Mapping[str, Any]) -> list[str]:
   """!Copies a world's encounter methods and map kinds into the section (a list the world names none of is taken
   out).
   @param doc    any manifest Document of the battle
   @param world  the world manifest
   @return the lists it changed
   """
   found = world_lists(world)
   changed = []
   for key in WORLD_LISTS:
      want = found[key] or None
      have = given(doc).get(key)
      if want != have:
         set_names(doc, key, want)
         changed.append(key)
   return changed


def check_world(doc: Document, world: Mapping[str, Any]) -> list[str]:
   """!Where the section's world lists differ from a world's (the engine's check_world(), which the world's compile
   runs).
   @param doc    any manifest Document of the battle
   @param world  the world manifest
   @return problems ([] when they agree)
   """
   found = world_lists(world)
   out = []
   for key in WORLD_LISTS:
      have = names(doc, key)
      if have and have != found[key]:
         out.append(f"{key}: {', '.join(have)} (the world's: {', '.join(found[key]) or 'none'})")
   return out


def lines(doc: Document) -> list[str]:
   """!The section as text (CLI `context show`).
   @param doc  any manifest Document of the battle
   @return lines
   """
   out = []
   for key in lists():
      shown = ", ".join(names(doc, key)) or "none"
      note = "" if is_given(doc, key) or key != TIMES_KEY or not names(doc, key) else " (the transformation's)"
      out.append(f"{key} ({READS[key]}): {shown}{note}")
   return out
