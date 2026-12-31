"""!Contact lists and call methods of battle data: the structure manifest's "calls" (the engine's
tools/battlec/call.py).

    structure.json  "calls": {"lists": [{"name": "book", "label": "Book", "capacity": 20, "accepts": EXPRESSION}],
                              "methods": [{"name": "ask", "list": "book", "requires": EXPRESSION,
                                           "odds": {"value": EXPRESSION, "out_of": 100}, "fee": {"value": EXPRESSION},
                                           "arrives": {"after": EXPRESSION, "odds": {"value": EXPRESSION}},
                                           "rest": EXPRESSION,
                                           "changes": {"answered": [{"role": "bond", "value": EXPRESSION}]}},
                                          {"name": "knock", "list": "book", "direction": "incoming",
                                           "check": "call_check"}],
                              "scripts": {"ring": "call_rings", "arrive": "call_arrives", "lose": "call_lost"}}

A contact list holds whole creature records outside the party and the boxes; a call method is a rule for reaching one
of them. The engine knows no phones or letters: what they are is the game's. An outgoing call is placed by a script,
an incoming one is drawn on the runs of its check step effect. The expressions read the contact (`callee`), the party
member that calls (`caller`), the call (`calls`, `contacts`, `alike`, `coming`), the context values and the game's
flags and variables; a plain number is one too.

Each editing helper is one change: call it inside one edit() of either manifest. METHOD_ROWS names a method's values
as a page and the command line show them (the odds' two parts and the arrival's are values of their own). The renames
of what the section names follow into it (follow_role(), follow_step_effect(), follow_script(); what the expressions
read: core.structure.combination and field_expressions through value_expressions()), and removals are refused while it
names them. A list's or a method's own rename follows into the methods and the game's scripts (`contact KIND NAME`).
An edit that stops data that compiled from compiling is refused with the engine's message.
"""
from __future__ import annotations

import re
from collections.abc import Callable, Mapping
from typing import Any

from .. import battle, engine, logic
from ..document import Document, DocumentError

## A parsed JSON object.
JsonDict = dict[str, Any]

## The structure's section.
CALLS_KEY = "calls"
## Its parts.
LISTS_KEY, METHODS_KEY, SCRIPTS_KEY = "lists", "methods", "scripts"
## The two kinds of entries.
KINDS = (LISTS_KEY, METHODS_KEY)
## What one entry of a kind is called (messages).
KIND_WORDS = {LISTS_KEY: "contact list", METHODS_KEY: "call method"}
## Keys both kinds have.
NAME_KEY, LABEL_KEY = "name", "label"
## A list's other keys.
CAPACITY_KEY, ACCEPTS_KEY = "capacity", "accepts"
## Every value of a list, in the order the page shows them.
LIST_ROWS = (LABEL_KEY, CAPACITY_KEY, ACCEPTS_KEY)
## A method's keys.
LIST_KEY, DIRECTION_KEY, CHECK_KEY, REQUIRES_KEY = "list", "direction", "check", "requires"
## A method's keys with parts, and its last expression.
ODDS_KEY, FEE_KEY, ARRIVES_KEY, REST_KEY = "odds", "fee", "arrives", "rest"
## A method's changes.
CHANGES_KEY = "changes"
## The parts of the odds, the fee and a change.
VALUE_KEY, OUT_OF_KEY, AFTER_KEY, ROLE_KEY = "value", "out_of", "after", "role"
## A method's values that are parts of an object: {value name: (path to the object, the key there)}.
PARTS = {"odds": ((ODDS_KEY,), VALUE_KEY), "out_of": ((ODDS_KEY,), OUT_OF_KEY), "fee": ((FEE_KEY,), VALUE_KEY),
         "after": ((ARRIVES_KEY,), AFTER_KEY), "arrive_odds": ((ARRIVES_KEY, ODDS_KEY), VALUE_KEY),
         "arrive_out_of": ((ARRIVES_KEY, ODDS_KEY), OUT_OF_KEY)}
## Every value of a method, in the order the page shows them ("arrives": whether an answered contact sets out).
METHOD_ROWS = (LABEL_KEY, LIST_KEY, DIRECTION_KEY, CHECK_KEY, REQUIRES_KEY, "odds", "out_of", "fee", ARRIVES_KEY,
               "after", "arrive_odds", "arrive_out_of", REST_KEY)
## A method's values that are expressions.
EXPRESSION_ROWS = (REQUIRES_KEY, "odds", "fee", "after", "arrive_odds", REST_KEY)
## The odds' second parts, by the value they belong to.
OUT_OF_ROWS = {"out_of": "odds", "arrive_out_of": "arrive_odds"}
## A method's values that need its arrival.
ARRIVAL_ROWS = ("after", "arrive_odds", "arrive_out_of")
## The moments that need it.
ARRIVAL_MOMENTS = ("arrived", "lost")
## The script statements' first word.
SCRIPT_WORD = "contact"
## The capacity of a new list.
NEW_CAPACITY = 20
## Names of new entries.
NEW_NAMES = {LISTS_KEY: "contacts", METHODS_KEY: "call"}
## Level a preview takes for a creature when none is given.
PREVIEW_LEVEL = 10


def _bc() -> Any:
   """!The engine's battle compiler.
   @return module
   """
   return engine.tool("battle_compiler")


def _limit(key: str, targets: list[str] | None) -> int:
   """!A limit of the engine's build settings on every target.
   @param key      its name
   @param targets  platform names (None: every platform)
   @return the smallest
   """
   bs = engine.tool("build_settings")
   return min(int(bs.platform_limits(p)[key]) for p in targets or list(bs.PLATFORMS))


def max_entries(kind: str, targets: list[str] | None = None) -> int:
   """!The most contact lists or call methods on every target.
   @param kind     LISTS_KEY or METHODS_KEY
   @param targets  platform names (None: every platform)
   @return how many
   """
   return _limit({LISTS_KEY: "max_call_lists", METHODS_KEY: "max_call_methods"}[kind], targets)


def max_contacts(targets: list[str] | None = None) -> int:
   """!The most contacts of every list together on every target.
   @param targets  platform names (None: every platform)
   @return how many
   """
   return _limit("max_contacts", targets)


def max_capacity() -> int:
   """!The most contacts of one list (the engine's CALL_MAX_CAPACITY).
   @return how many
   """
   return int(_bc().CALL_MAX_CAPACITY)


def max_label() -> int:
   """!The longest label (the engine's CALL_MAX_LABEL_CHARS).
   @return letters
   """
   return int(_bc().CALL_MAX_LABEL_CHARS)


def default_out_of() -> int:
   """!What odds are out of when they state nothing (the engine's CALL_DEFAULT_OUT_OF).
   @return it
   """
   return int(_bc().CALL_DEFAULT_OUT_OF)


def directions() -> list[str]:
   """!A method's directions, the default first (the engine's CALL_DIRECTIONS).
   @return the words
   """
   return list(_bc().CALL_DIRECTIONS)


def incoming() -> str:
   """!The direction of a call a contact makes (the engine's CALL_INCOMING).
   @return the word
   """
   return str(_bc().CALL_INCOMING)


def moments() -> list[str]:
   """!The moments a method may change a contact at (the engine's CALL_MOMENTS).
   @return the words
   """
   return list(_bc().CALL_MOMENTS)


def events() -> list[str]:
   """!The events that start a script (the engine's CALL_EVENTS).
   @return the words
   """
   return list(_bc().CALL_EVENTS)


def record_words() -> list[str]:
   """!What the expressions call the contact and the caller (the engine's CALL_RECORDS).
   @return the words
   """
   return list(_bc().CALL_RECORDS)


def call_words() -> list[str]:
   """!What the expressions read of the call besides the records (the engine's CALL_PARTS).
   @return the words
   """
   return list(_bc().CALL_PARTS)


# -- reading -----------------------------------------------------------------------------------------------------------

def section_of(d: Mapping[str, Any]) -> JsonDict:
   """!The section of battle data.
   @param d  the battle data (battle.merged())
   @return the live dict ({} without one)
   """
   given = d.get(CALLS_KEY)
   return given if isinstance(given, dict) else {}


def _entries_in(d: Mapping[str, Any], kind: str) -> list[JsonDict]:
   """!The entries of a kind of battle data.
   @param d     the battle data
   @param kind  LISTS_KEY or METHODS_KEY
   @return their live dicts, in order
   """
   lst = section_of(d).get(kind)
   return [e for e in lst if isinstance(e, dict)] if isinstance(lst, list) else []


def entries(doc: Document | None, kind: str) -> list[JsonDict]:
   """!The contact lists or the call methods.
   @param doc   any manifest Document of the battle, or None
   @param kind  LISTS_KEY or METHODS_KEY
   @return their live dicts, in order
   """
   return _entries_in(battle.merged(doc), kind) if doc is not None else []


def names(doc: Document | None, kind: str) -> list[str]:
   """!Their names.
   @param doc   any manifest Document of the battle, or None
   @param kind  LISTS_KEY or METHODS_KEY
   @return names, in order
   """
   return [str(e.get(NAME_KEY)) for e in entries(doc, kind)]


def entry(doc: Document, kind: str, name: str) -> JsonDict:
   """!A contact list or a call method.
   @param doc   any manifest Document of the battle
   @param kind  LISTS_KEY or METHODS_KEY
   @param name  its name
   @return the live dict
   @throws DocumentError without it
   """
   for e in entries(doc, kind):
      if e.get(NAME_KEY) == name:
         return e
   raise DocumentError(f"no {KIND_WORDS[kind]} {name!r}")


def _shown(value: Any) -> str:
   """!An expression as its field shows it.
   @param value  the manifest's value, or None
   @return the text ("": none)
   """
   return "" if value is None else str(value)


def _part(m: Mapping[str, Any], path: tuple[str, ...]) -> Mapping[str, Any]:
   """!An object inside a method.
   @param m     the method
   @param path  the keys to it
   @return it ({} when a step of the way is missing)
   """
   at: Any = m
   for key in path:
      at = at.get(key) if isinstance(at, dict) else None
   return at if isinstance(at, dict) else {}


def list_row(doc: Document, name: str) -> JsonDict:
   """!A contact list with its defaults filled in.
   @param doc   any manifest Document of the battle
   @param name  its name
   @return {LIST_ROWS: value} (accepts: "" takes every creature)
   """
   e = entry(doc, LISTS_KEY, name)
   return {LABEL_KEY: str(e.get(LABEL_KEY, name[:max_label()])), CAPACITY_KEY: e.get(CAPACITY_KEY, 0),
           ACCEPTS_KEY: _shown(e.get(ACCEPTS_KEY))}


def method_row(doc: Document, name: str) -> JsonDict:
   """!A call method with its defaults filled in.
   @param doc   any manifest Document of the battle
   @param name  its name
   @return {METHOD_ROWS: value} (an expression "": none; check "" for an outgoing one)
   """
   m = entry(doc, METHODS_KEY, name)
   out: JsonDict = {LABEL_KEY: str(m.get(LABEL_KEY, name[:max_label()])), LIST_KEY: str(m.get(LIST_KEY, "")),
                    DIRECTION_KEY: str(m.get(DIRECTION_KEY, directions()[0])), CHECK_KEY: str(m.get(CHECK_KEY, "")),
                    REQUIRES_KEY: _shown(m.get(REQUIRES_KEY)), REST_KEY: _shown(m.get(REST_KEY)),
                    ARRIVES_KEY: isinstance(m.get(ARRIVES_KEY), dict)}
   for row, (path, key) in PARTS.items():
      given = _part(m, path).get(key)
      out[row] = _shown(given) if row in EXPRESSION_ROWS else default_out_of() if given is None else given
   return {row: out[row] for row in METHOD_ROWS}


def changes(doc: Document, name: str) -> list[tuple[str, str, str]]:
   """!What a method's calls write.
   @param doc   any manifest Document of the battle
   @param name  the method
   @return [(moment, role, expression)], moment by moment in the order they are made
   """
   found = _part(entry(doc, METHODS_KEY, name), (CHANGES_KEY,))
   return [(moment, str(row.get(ROLE_KEY, "")), _shown(row.get(VALUE_KEY)))
           for moment in moments() for row in found.get(moment) or [] if isinstance(row, dict)]


def script_of(doc: Document | None, event: str) -> str:
   """!The script an event starts.
   @param doc    any manifest Document of the battle, or None
   @param event  one of events()
   @return its name ("": none)
   """
   scripts = section_of(battle.merged(doc)).get(SCRIPTS_KEY) if doc is not None else None
   return str(scripts.get(event) or "") if isinstance(scripts, dict) else ""


def role_choices(doc: Document) -> list[str]:
   """!The roles a change may write: the stored custom roles of one element.
   @param doc  any manifest Document of the battle
   @return names
   """
   from . import nursery   # local: it imports core.structure
   return nursery.role_choices(doc)


def step_choices(doc: Document) -> list[str]:
   """!The step effects an incoming method's check may name.
   @param doc  any manifest Document of the battle
   @return names
   """
   from . import step_effects   # local: step_effects imports this module
   return step_effects.effect_names(doc)


def script_choices(doc: Document) -> list[str]:
   """!The game's scripts an event may start.
   @param doc  any manifest Document of the battle
   @return names
   """
   from . import step_effects   # local: the same lookup
   return step_effects.script_choices(doc)


# -- editing -----------------------------------------------------------------------------------------------------------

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


def _check_name(doc: Document, kind: str, name: str, current: str | None = None) -> str:
   """!A name, checked (the engine's rule).
   @param doc      any manifest Document of the battle
   @param kind     LISTS_KEY or METHODS_KEY
   @param name     the name
   @param current  the name it has (allowed)
   @return it
   @throws DocumentError for a bad or taken name
   """
   most = int(_bc().CALL_MAX_NAME_CHARS)
   if not isinstance(name, str) or len(name) > most or not engine.tool("battlec.call").NAME.match(name):
      raise DocumentError(f"a {KIND_WORDS[kind]}'s name: 1 to {most} lower-case letters, digits and _ (a letter "
                          "first)")
   if name != current and name in names(doc, kind):
      raise DocumentError(f"there is already a {KIND_WORDS[kind]} {name!r}")
   return name


def new_name(doc: Document, kind: str) -> str:
   """!A free name for a new entry.
   @param doc   any manifest Document of the battle
   @param kind  LISTS_KEY or METHODS_KEY
   @return contacts, contacts_2, ... or call, call_2, ...
   """
   taken, k = names(doc, kind), 1
   name = NEW_NAMES[kind]
   while name in taken:
      k += 1
      name = f"{NEW_NAMES[kind]}_{k}"
   return name


def _add(doc: Document, kind: str, made: JsonDict) -> None:
   """!Adds an entry after the others (the section and the list are made when they are missing).
   @param doc   any manifest Document of the battle
   @param kind  LISTS_KEY or METHODS_KEY
   @param made  the entry (its name checked here)
   @return None
   """
   _check_name(doc, kind, made[NAME_KEY])
   if len(entries(doc, kind)) >= max_entries(kind):
      raise DocumentError(f"at most {max_entries(kind)} {KIND_WORDS[kind]}s")

   def change() -> None:
      """!Writes it."""
      section = battle.data_of(doc, CALLS_KEY).setdefault(CALLS_KEY, {LISTS_KEY: []})
      section.setdefault(kind, []).append(made)
   _guarded(doc, change)


def add_list(doc: Document, name: str, capacity: int = NEW_CAPACITY) -> None:
   """!Adds a contact list.
   @param doc       any manifest Document of the battle
   @param name      its name
   @param capacity  the contacts it holds
   @return None
   """
   _add(doc, LISTS_KEY, {NAME_KEY: name, CAPACITY_KEY: _whole(capacity, CAPACITY_KEY)})


def add_method(doc: Document, name: str, list_name: str | None = None) -> None:
   """!Adds a call method: outgoing, always answered, free.
   @param doc        any manifest Document of the battle
   @param name       its name
   @param list_name  the contact list it reaches, or None: the first one
   @return None
   """
   lists = names(doc, LISTS_KEY)
   if not lists:
      raise DocumentError("a call method needs a contact list: add one first")
   _add(doc, METHODS_KEY, {NAME_KEY: name, LIST_KEY: _choice(list_name or lists[0], lists, LIST_KEY)})


def remove(doc: Document, kind: str, name: str) -> None:
   """!Removes a contact list or a call method (refused while a method or the game's scripts name it). The section goes
   with its last list.
   @param doc   any manifest Document of the battle
   @param kind  LISTS_KEY or METHODS_KEY
   @param name  its name
   @return None
   """
   e = entry(doc, kind, name)
   used = [f"call method {m.get(NAME_KEY)!r}" for m in entries(doc, METHODS_KEY)
           if kind == LISTS_KEY and m.get(LIST_KEY) == name] + script_users(doc, kind, name)
   if used:
      raise DocumentError(f"{KIND_WORDS[kind]} {name!r} is used by {', '.join(used)}")

   def change() -> None:
      """!Takes it out."""
      data = battle.data_of(doc, CALLS_KEY)
      live = data[CALLS_KEY][kind]
      live.remove(e)
      if live:
         return
      if kind == LISTS_KEY:
         data.pop(CALLS_KEY)
      else:
         data[CALLS_KEY].pop(kind)
   _guarded(doc, change)


def rename(doc: Document, kind: str, old: str, new: str, follow: bool = True) -> list[str]:
   """!Renames a contact list or a call method; the methods of a list and the game's scripts follow. Saves find both by
   their names: the contacts an older save has in a renamed list move to free places.
   @param doc     any manifest Document of the battle
   @param kind    LISTS_KEY or METHODS_KEY
   @param old     its name
   @param new     the new name
   @param follow  False to leave the scripts to follow_scripts() (the CLI follows them after a save)
   @return the script places rewritten
   """
   e = entry(doc, kind, old)
   new = _check_name(doc, kind, new, old)

   def change() -> None:
      """!Renames it and what the methods name."""
      e[NAME_KEY] = new
      for m in entries(doc, METHODS_KEY) if kind == LISTS_KEY else []:
         if m.get(LIST_KEY) == old:
            m[LIST_KEY] = new
   _guarded(doc, change)
   return follow_scripts(doc, kind, old, new) if follow else []


def move(doc: Document, kind: str, name: str, delta: int) -> None:
   """!Moves a contact list or a call method up or down (the CALL_LIST_ and CALL_METHOD_ ids follow the order).
   @param doc    any manifest Document of the battle
   @param kind   LISTS_KEY or METHODS_KEY
   @param name   its name
   @param delta  -1 up, +1 down
   @return None
   """
   entry(doc, kind, name)
   k = names(doc, kind).index(name)
   to = k + delta
   if not 0 <= to < len(entries(doc, kind)):
      return

   def change() -> None:
      """!Swaps it with its neighbour."""
      live = battle.data_of(doc, CALLS_KEY)[CALLS_KEY][kind]
      live[k], live[to] = live[to], live[k]
   _guarded(doc, change)


def _whole(value: Any, what: str) -> int:
   """!A whole number of 1 or more.
   @param value  the value
   @param what   what it is (messages)
   @return it
   @throws DocumentError for anything else
   """
   if not isinstance(value, int) or isinstance(value, bool) or value < 1:
      raise DocumentError(f"{what}: a whole number 1 or more (got {value!r})")
   return value


def _choice(value: Any, choices: list[str], what: str) -> str:
   """!A name out of a list.
   @param value    the value
   @param choices  the names
   @param what     what it is (messages)
   @return it
   @throws DocumentError for another one
   """
   if value not in choices:
      raise DocumentError(f"{what}: one of {', '.join(choices) or 'none there yet'} (got {value!r})")
   return str(value)


def _expression(value: Any) -> str | int | None:
   """!An expression as the manifest holds it.
   @param value  the text, a number, or None
   @return the text, a number for a plain one, or None for an empty one
   """
   text = _shown(value).strip()
   return int(text) if text.isdecimal() else text or None


def _write(holder: JsonDict, key: str, value: Any) -> None:
   """!Writes a value, or leaves its key out.
   @param holder  the dict
   @param key     the key
   @param value   the value (None: left out)
   @return None
   """
   if value is None:
      holder.pop(key, None)
   else:
      holder[key] = value


def set_list(doc: Document, name: str, key: str, value: Any) -> None:
   """!Sets a value of a contact list.
   @param doc    any manifest Document of the battle
   @param name   its name
   @param key    one of LIST_ROWS
   @param value  the value (label, accepts: empty for none)
   @return None
   """
   e = entry(doc, LISTS_KEY, name)
   _choice(key, list(LIST_ROWS), "a contact list's value")
   given = _whole(value, key) if key == CAPACITY_KEY else _expression(value) if key == ACCEPTS_KEY else \
      _shown(value).strip() or None
   _guarded(doc, lambda: _write(e, key, given))


def set_method(doc: Document, name: str, key: str, value: Any) -> None:
   """!Sets a value of a call method. Turning a call round takes along what only the other direction has: an incoming
   one gets a check and loses its fee, an outgoing one loses its check.
   @param doc    any manifest Document of the battle
   @param name   its name
   @param key    one of METHOD_ROWS
   @param value  the value (an expression: empty for none; arrives: a flag)
   @return None
   """
   m = entry(doc, METHODS_KEY, name)
   _choice(key, list(METHOD_ROWS), "a call method's value")
   if key in ARRIVAL_ROWS and not isinstance(m.get(ARRIVES_KEY), dict):
      raise DocumentError(f"{key}: call method {name!r} has no arrival (set arrives first)")
   if key == LIST_KEY:
      _choice(value, names(doc, LISTS_KEY), key)
   if key == CHECK_KEY:
      _choice(value, step_choices(doc), key)
   if key == DIRECTION_KEY:
      change = _turn(doc, m, _choice(value, directions(), key))
   elif key == ARRIVES_KEY:
      change = _set_arrives(m, bool(value))
   elif key in PARTS:
      change = _set_part(m, key, value)
   else:
      given = _expression(value) if key in EXPRESSION_ROWS else _shown(value).strip() or None

      def change() -> None:
         """!Writes it."""
         _write(m, key, given)
   _guarded(doc, change)


def _turn(doc: Document, m: JsonDict, direction: str) -> Callable[[], None]:
   """!The change of a method's direction.
   @param doc        any manifest Document of the battle
   @param m          the method
   @param direction  the new direction
   @return the change
   @throws DocumentError when an incoming one has no step effect to be checked by
   """
   check = m.get(CHECK_KEY)
   if direction == incoming() and check is None:
      steps = step_choices(doc)
      if not steps:
         raise DocumentError("an incoming call needs a step effect for its check (Structure > Step effects)")
      check = next((s for s in steps if "call" in s), steps[0])

   def change() -> None:
      """!Writes it with what goes along."""
      _write(m, DIRECTION_KEY, None if direction == directions()[0] else direction)
      _write(m, CHECK_KEY, check if direction == incoming() else None)
      if direction == incoming():
         m.pop(FEE_KEY, None)
   return change


def _set_arrives(m: JsonDict, on: bool) -> Callable[[], None]:
   """!The change of whether an answered contact sets out (without it its two moments' changes go).
   @param m   the method
   @param on  True: it does
   @return the change
   """
   def change() -> None:
      """!Writes it."""
      if on:
         m.setdefault(ARRIVES_KEY, {})
         return
      m.pop(ARRIVES_KEY, None)
      found = m.get(CHANGES_KEY)
      for moment in ARRIVAL_MOMENTS if isinstance(found, dict) else ():
         found.pop(moment, None)
      if not found:
         m.pop(CHANGES_KEY, None)
   return change


def _set_part(m: JsonDict, key: str, value: Any) -> Callable[[], None]:
   """!The change of a value that is part of an object: the object is made for it and goes with it.
   @param m      the method
   @param key    one of PARTS
   @param value  the value
   @return the change
   @throws DocumentError for odds out of something without a value
   """
   path, own = PARTS[key]
   if key in OUT_OF_ROWS:
      if _part(m, path).get(VALUE_KEY) is None:
         raise DocumentError(f"{key}: set {OUT_OF_ROWS[key]} first")
      given: Any = None if _whole(value, key) == default_out_of() else value
   else:
      given = _expression(value)

   def change() -> None:
      """!Writes it; odds and a fee without a value are none."""
      holder = m
      for step in path[:-1]:
         holder = holder[step]
      last = path[-1]
      if given is None and own == VALUE_KEY:
         holder.pop(last, None)
      else:
         _write(holder.setdefault(last, {}), own, given)
   return change


def add_change(doc: Document, name: str, moment: str, role: str, value: Any) -> None:
   """!Adds a change after the moment's others.
   @param doc     any manifest Document of the battle
   @param name    the method
   @param moment  one of moments()
   @param role    one of role_choices()
   @param value   the role's new value, an expression
   @return None
   """
   m = entry(doc, METHODS_KEY, name)
   _choice(moment, moments(), "moment")
   _choice(role, role_choices(doc), ROLE_KEY)
   given = _expression(value)
   if given is None:
      raise DocumentError("a change needs a value: a number or an expression")
   _guarded(doc, lambda: m.setdefault(CHANGES_KEY, {}).setdefault(moment, []).append({ROLE_KEY: role,
                                                                                     VALUE_KEY: given}))


def _change_at(doc: Document, name: str, index: int) -> tuple[JsonDict, str, int]:
   """!A change by its place in changes().
   @param doc    any manifest Document of the battle
   @param name   the method
   @param index  the place
   @return (the method's changes, live; the moment; the place among the moment's)
   @throws DocumentError past the last one
   """
   rows = changes(doc, name)
   if not 0 <= index < len(rows):
      raise DocumentError(f"call method {name!r} has no change {index} ({len(rows)} changes, counted from 0)")
   moment = rows[index][0]
   first = next(k for k, row in enumerate(rows) if row[0] == moment)
   return entry(doc, METHODS_KEY, name)[CHANGES_KEY], moment, index - first


def set_change(doc: Document, name: str, index: int, value: Any) -> None:
   """!Sets a change's value.
   @param doc    any manifest Document of the battle
   @param name   the method
   @param index  its place in changes()
   @param value  the role's new value, an expression
   @return None
   """
   live, moment, k = _change_at(doc, name, index)
   given = _expression(value)
   if given is None:
      raise DocumentError("a change needs a value: a number or an expression")
   _guarded(doc, lambda: live[moment][k].__setitem__(VALUE_KEY, given))


def remove_change(doc: Document, name: str, index: int) -> None:
   """!Removes a change.
   @param doc    any manifest Document of the battle
   @param name   the method
   @param index  its place in changes()
   @return None
   """
   live, moment, k = _change_at(doc, name, index)
   m = entry(doc, METHODS_KEY, name)

   def change() -> None:
      """!Takes it out; an empty moment and empty changes go too."""
      live[moment].pop(k)
      if not live[moment]:
         live.pop(moment)
      if not live:
         m.pop(CHANGES_KEY)
   _guarded(doc, change)


def set_script(doc: Document, event: str, script: str | None) -> None:
   """!Sets the script an event starts.
   @param doc     any manifest Document of the battle
   @param event   one of events()
   @param script  one of script_choices(), or None: none
   @return None
   """
   _choice(event, events(), "event")
   if not entries(doc, LISTS_KEY):
      raise DocumentError("the structure has no contact lists: add one first")
   if script:
      _choice(script, script_choices(doc), "script")

   def change() -> None:
      """!Writes it (in the engine's order; no scripts at all: the key goes)."""
      section = battle.data_of(doc, CALLS_KEY)[CALLS_KEY]
      now = {**(section.get(SCRIPTS_KEY) or {}), event: script}
      kept = {e: now[e] for e in events() if now.get(e)}
      _write(section, SCRIPTS_KEY, kept or None)
   _guarded(doc, change)


# -- the game's scripts ------------------------------------------------------------------------------------------------

def _statement_kinds(kind: str) -> list[str]:
   """!The words of the script statements that name an entry of a kind.
   @param kind  LISTS_KEY or METHODS_KEY
   @return the words
   """
   sc = engine.tool("script_compiler")
   return [k for k in sc.CONTACT_KINDS if (k in sc.CONTACT_METHOD_KINDS) == (kind == METHODS_KEY)]


def script_users(doc: Document, kind: str, name: str) -> list[str]:
   """!The game's scripts naming a contact list or a call method (`contact KIND NAME`).
   @param doc   any manifest Document of the battle
   @param kind  LISTS_KEY or METHODS_KEY
   @param name  its name
   @return "FILE: line N" strings
   """
   project = logic.project_of(doc)
   manifest = project.scripts_manifest() if project is not None else None
   if manifest is None:
      return []
   pattern = re.compile(rf"\b{SCRIPT_WORD}\s+({'|'.join(_statement_kinds(kind))})\s+{re.escape(name)}\b")
   out = []
   for path in sorted(manifest.parent.rglob("*.cscript")):
      try:
         text = path.read_text(encoding="utf-8")
      except OSError:
         continue
      out += [f"{path.relative_to(manifest.parent).as_posix()}: line {k}"
              for k, line in enumerate(text.splitlines(), 1) if pattern.search(line.split("//")[0])]
   return out


def follow_scripts(doc: Document, kind: str, old: str, new: str) -> list[str]:
   """!The game's scripts follow a rename (saved at once, undone with the edit group).
   @param doc   any manifest Document of the battle
   @param kind  LISTS_KEY or METHODS_KEY
   @param old   the old name
   @param new   the new name
   @return "scripts: ..." places
   """
   from .. import scripts
   project = logic.project_of(doc)
   manifest = project.scripts_manifest() if project is not None else None
   return [f"scripts: {p}" for p in scripts.follow_rename(manifest, SCRIPT_WORD, _statement_kinds(kind), old, new, [])]


# -- what the section names --------------------------------------------------------------------------------------------

def value_expressions(d: Mapping[str, Any]) -> list[tuple[JsonDict, str, str]]:
   """!The section's expressions (the renames and removal checks of what they read: core.structure.combination and
   field_expressions).
   @param d  the battle data (battle.merged(): its sections live)
   @return (dict holding it, its key, "where" string) per expression
   """
   out = []
   for one in _entries_in(d, LISTS_KEY):
      out.append((one, ACCEPTS_KEY, f"{KIND_WORDS[LISTS_KEY]} {one.get(NAME_KEY)}: {ACCEPTS_KEY}"))
   for m in _entries_in(d, METHODS_KEY):
      where = f"{KIND_WORDS[METHODS_KEY]} {m.get(NAME_KEY)}"
      for row in EXPRESSION_ROWS:
         path, key = PARTS.get(row, ((), row))
         out.append((_part(m, path), key, f"{where}: {row}"))
      for moment, rows in _part(m, (CHANGES_KEY,)).items():
         out += [(row, VALUE_KEY, f"{where}: {moment} {row.get(ROLE_KEY)}") for row in rows if isinstance(row, dict)]
   return [(holder, key, place) for holder, key, place in out if isinstance(holder.get(key), str)]


def _follow(holders: list[tuple[JsonDict, str, str]], old: str, new: str | None) -> list[str]:
   """!Finds (and renames) a name some keys state.
   @param holders  (dict, its key, "where" string) per key
   @param old      the name
   @param new      its new name, or None to only look
   @return "where" strings
   """
   found = [(holder, key, where) for holder, key, where in holders if holder.get(key) == old]
   for holder, key, _where in found if new is not None else []:
      holder[key] = new
   return [where for _holder, _key, where in found]


def follow_role(d: JsonDict, old: str, new: str | None) -> list[str]:
   """!A custom role's rename (or its users): the roles the changes write.
   @param d    the battle data (battle.merged())
   @param old  the role
   @param new  its new name, or None to only look
   @return "where" strings
   """
   rows = [(row, ROLE_KEY, f"{KIND_WORDS[METHODS_KEY]} {m.get(NAME_KEY)}: {CHANGES_KEY}.{moment}")
           for m in _entries_in(d, METHODS_KEY) for moment, lst in _part(m, (CHANGES_KEY,)).items()
           for row in lst if isinstance(row, dict)]
   return _follow(rows, old, new)


def follow_step_effect(d: JsonDict, old: str, new: str | None) -> list[str]:
   """!A step effect's rename (or its users): the incoming methods' checks.
   @param d    the battle data
   @param old  the effect
   @param new  its new name, or None to only look
   @return "where" strings
   """
   return _follow([(m, CHECK_KEY, f"{KIND_WORDS[METHODS_KEY]} {m.get(NAME_KEY)}: {CHECK_KEY}")
                   for m in _entries_in(d, METHODS_KEY)], old, new)


def follow_script(d: JsonDict, old: str, new: str | None) -> list[str]:
   """!A game script's rename (or its users): the events' scripts.
   @param d    the battle data
   @param old  the script
   @param new  its new name, or None to only look
   @return "where" strings
   """
   scripts = section_of(d).get(SCRIPTS_KEY)
   return _follow([(scripts, e, f"{CALLS_KEY}.{SCRIPTS_KEY}.{e}") for e in scripts], old, new) \
      if isinstance(scripts, dict) else []


# -- previews ----------------------------------------------------------------------------------------------------------

def test_record(doc: Document, species: str, level: int, roles: Mapping[str, int] | None = None) -> JsonDict:
   """!A creature as the engine's mirrors read it, its custom roles as a new one has them.
   @param doc      any manifest Document of the battle
   @param species  its species
   @param level    its level
   @param roles    custom roles to set
   @return the record dict
   """
   layout = battle.merged(doc).get("monster_layout")
   listed = layout.get("roles") if isinstance(layout, dict) else None
   fresh = {r["custom"]: r["default"] for r in listed or [] if isinstance(r, dict) and "custom" in r and "default" in r}
   return {"species": species, "level": level, **fresh, **(roles or {})}


def preview(doc: Document, name: str, callee: Mapping[str, Any], caller: Mapping[str, Any] | None = None,
            parts: Mapping[str, int] | None = None, context: Mapping[str, Any] | None = None,
            game: Mapping[str, int] | None = None) -> JsonDict | None:
   """!What a call would be before any draw (the engine's call_preview mirror).
   @param doc      any manifest Document of the battle
   @param name     the method
   @param callee   the contact (test_record())
   @param caller   the party member that calls, or None
   @param parts    the values of call_words()
   @param context  context values
   @param game     "flag.NAME" / "var.NAME" values
   @return the mirror's dict, or None when the data does not compile
   """
   project = logic.project_of(doc)
   compiled = project.compile()[0] if project is not None else None
   return None if compiled is None else dict(_bc().call_preview(compiled, name, callee, caller, parts, context, game))


def preview_text(p: Mapping[str, Any]) -> str:
   """!A preview as one line.
   @param p  preview()
   @return the text
   """
   def odds(value: int | None, out_of: int) -> str:
      """!A chance's words."""
      return "always" if value is None else f"{min(value, out_of)} in {out_of}"
   out = [] if p["requires"] else ["the condition does not hold"]
   out += [f"odds {odds(p['odds'], p['out_of'])}", f"fee {p['fee']}", f"rest {p['rest']} steps"]
   if p[AFTER_KEY] is not None:
      out.append(f"arrives after {p[AFTER_KEY]} steps, {odds(p['arrive_odds'], p['arrive_out_of'])}")
   out += [f"{moment}: " + ", ".join(f"{role} {value}" for role, value in made.items())
           for moment, made in p[CHANGES_KEY].items() if made]
   return "; ".join(out)


def lines(doc: Document) -> list[str]:
   """!The section as text (the CLI's `calls show`).
   @param doc  any manifest Document of the battle
   @return lines
   """
   def text(row: Mapping[str, Any]) -> str:
      """!The values that are there."""
      return ", ".join(f"{k} {str(v).lower() if isinstance(v, bool) else v}" for k, v in row.items() if v != "")
   if not entries(doc, LISTS_KEY):
      return ["calls: none"]
   out = [f"list {n}: {text(list_row(doc, n))}" for n in names(doc, LISTS_KEY)]
   for n in names(doc, METHODS_KEY):
      row = method_row(doc, n)
      # what a method has no use for is not worth reading
      hidden = [k for k in ARRIVAL_ROWS if not row[ARRIVES_KEY]] + [k for k, odds in OUT_OF_ROWS.items()
                                                                    if row[odds] == ""]
      out.append(f"method {n}: {text({k: v for k, v in row.items() if k not in hidden})}")
      out += [f"   {k}: {moment}: {role} = {value}" for k, (moment, role, value) in enumerate(changes(doc, n))]
   return out + ["scripts: " + (", ".join(f"{e} {script_of(doc, e)}" for e in events() if script_of(doc, e)) or "none")]
