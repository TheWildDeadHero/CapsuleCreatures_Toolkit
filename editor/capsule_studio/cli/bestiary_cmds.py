"""!`capsule-studio bestiary PROJECT ...`: a game's bestiary (capsule.bestiary/1; core.bestiary), everything the
Bestiary page does. PROJECT is the game's reference/project.json (or its game folder, or a file in the game).

    bestiary PROJECT new [--file data/bestiary.json] [--no-fill]   name a new bestiary in project.json
    bestiary PROJECT show | check                                   outline and habitats / problems (status 1)
    bestiary PROJECT entry list | add KEY [--species S] [--at N] | remove KEY | move KEY up|down
                     | set KEY [--key NEW] [--species S | --species -] | fill
    bestiary PROJECT dex list | add NAME [--entries all|a,b] | remove NAME | rename OLD NEW | move NAME up|down
                     | set NAME all|a,b,c
    bestiary PROJECT param list | add NAME KIND [SETTINGS] | remove NAME | rename OLD NEW | move NAME up|down
                     | set NAME [--kind KIND] [SETTINGS] [--clear-values]
        SETTINGS: --bits N --min N --max N --choices a,b --flags a,b --of KIND --length N --storage rom|save
                  --default VALUE ("-" takes a setting away)
    bestiary PROJECT value ENTRY PARAM VALUE | ENTRY PARAM --clear | ENTRY PARAM --json JSON
    bestiary PROJECT area list | add NAME [--maps a,b] | remove NAME | rename OLD NEW | move NAME up|down
                     | maps NAME [a,b | -] [--add MAP] [--remove MAP]
    bestiary PROJECT habitat ENTRY [--add AREA] [--remove AREA] [--clear AREA] [--hidden on|off]
    bestiary PROJECT habitat-tiers list | add NAME MIN [--at N] | remove NAME | set NAME [--name NEW] [--min MIN]
                     | move NAME up|down | clear                 spawn-rarity tiers (MIN: 20%, 1/5, 0.2 or 0)
    bestiary PROJECT reveal list | add PARAMS WHEN [--at N] | remove N | set N [--params a,b] [--when WHEN]
                     | move N up|down | preview unseen|seen|caught [--counter NAME=N ...] [--entry ENTRY]
        WHEN: seen, caught, COUNTER>=N or research_level>=N, several joined with "," (all must hold); N counts rules
              from 1
    bestiary PROJECT research list | add NAME EVENT COUNTER STEPS POINTS [--move MOVE] [--entries a,b] [--at N]
                     | remove NAME | set NAME [--name NEW] [--event E] [--counter C] [--steps a,b] [--points a,b]
                       [--move MOVE | --move -] [--entries a,b | --entries -] | move NAME up|down
                     | levels a,b,c | - | preview ENTRY [--counter NAME=N ...]
        EVENT: recruited, defeated, transformed, form_changed, move_used, seen; STEPS: the counter's values, a,b;
        POINTS: one number for every step, or one per step
    bestiary PROJECT held [ENTRY]                                    the entries' unowned held items
    bestiary PROJECT function list | add NAME [--kind habitat|reveal|held_items|research] | remove NAME
                     | rename OLD NEW
    bestiary PROJECT import --list | ID FILE [OPTION ...]           a plugin's importer (plugin API 3)

A VALUE is typed for its parameter's kind: a number (decimal or 0x), a text, a choice, a species or an area by name,
flags as "a,b", a list as "1,2" (a list of flags: "a+b,c"). Every change is checked with the engine's compiler
before the files are saved: a change that makes a compiling bestiary stop compiling is refused with its message.
The project's plugins load from PROJECT (their bestiary importers and validators).
"""
from __future__ import annotations

import argparse
import json
from collections.abc import Callable
from typing import Any

from ..core import bestiary as bs
from ..core.document import DocumentError
from .main import CommandError

## `move` directions and their deltas.
MOVES = {"up": -1, "down": 1}
## --hidden's words.
SWITCH = {"on": True, "off": False}
## The word that takes a setting away (param set) or a species from an entry.
REMOVE = bs.NONE_TEXT
## Settings given as whole numbers.
NUMBER_SETTINGS = ("bits", "min", "max", "length")
## Settings given as lists of names.
NAME_SETTINGS = ("choices", "flags")
## Settings given as one word.
WORD_SETTINGS = ("of", "storage")
## Exit status when a check finds errors.
PROBLEMS_STATUS = 1

## A command's body.
CommandRun = Callable[[argparse.Namespace], int | None]


def register(sub: argparse._SubParsersAction) -> None:
   """!Adds the `bestiary` group.
   @param sub  argparse subparsers
   @return None
   """
   p = sub.add_parser("bestiary", help="a game's bestiary: entries, dexes, parameters, areas, the habitat")
   p.add_argument("project", help="the game's reference/project.json (or its folder)")
   a = p.add_subparsers(dest="bestiary_command", metavar="ACTION")
   a.required = True
   q = a.add_parser("new", help="make a bestiary and name it in project.json")
   q.add_argument("--file", default=bs.DEFAULT_FILE, help="relative to the game folder")
   q.add_argument("--no-fill", action="store_true", help="one entry instead of one per species")
   q.set_defaults(run=cmd_new)
   a.add_parser("show", help="the outline and every entry's habitat").set_defaults(run=cmd_show)
   a.add_parser("check", help="the compiler's message and warnings, the plugins' findings").set_defaults(run=cmd_check)
   _register_entries(a)
   _register_dexes(a)
   _register_params(a)
   q = a.add_parser("value", help="an entry's value of a parameter")
   q.add_argument("entry")
   q.add_argument("param")
   q.add_argument("value", nargs="?", help="typed for the parameter's kind")
   q.add_argument("--clear", action="store_true", help="the entry leaves it out (its default)")
   q.add_argument("--json", metavar="JSON", help="the value as JSON")
   q.set_defaults(run=cmd_value)
   _register_areas(a)
   q = a.add_parser("habitat", help="an entry's habitat (computed, override, result); change the override")
   q.add_argument("entry")
   q.add_argument("--add", action="append", default=[], metavar="AREA", help="add an area (gifts, events, roaming)")
   q.add_argument("--remove", action="append", default=[], metavar="AREA", help="take an area out")
   q.add_argument("--clear", action="append", default=[], metavar="AREA", help="the override no longer names it")
   q.add_argument("--hidden", choices=list(SWITCH), help="the game shows the habitat as unknown")
   q.set_defaults(run=cmd_habitat)
   _register_tiers(a)
   _register_reveal(a)
   _register_research(a)
   q = a.add_parser("held", help="an entry's unowned held items (the held_items function: its species' "
                    "unowned_items, edited in the battle data)")
   q.add_argument("entry", nargs="?", help="the entry (default: every entry)")
   q.set_defaults(run=cmd_held)
   _register_functions(a)
   q = a.add_parser("import", help="run an importer a plugin registered")
   q.add_argument("importer", nargs="?", help="its id")
   q.add_argument("source", nargs="?", help="the file it reads")
   q.add_argument("options", nargs="*", help="its own options (key=value)")
   q.add_argument("--list", action="store_true", help="list the importers")
   q.set_defaults(run=cmd_import)


def _register_entries(a: argparse._SubParsersAction) -> None:
   """!Adds `entry ...`.
   @param a  the group's subparsers
   @return None
   """
   e = a.add_parser("entry", help="the entries (numbered 1 to N in their order)").add_subparsers(
      dest="entry_command", metavar="ACTION")
   e.required = True
   e.add_parser("list", help="the entries with their values").set_defaults(run=cmd_entry_list)
   q = e.add_parser("add", help="add an entry")
   q.add_argument("key")
   q.add_argument("--species")
   q.add_argument("--at", type=int, help="position (1 first; default: the end)")
   q.set_defaults(run=cmd_entry_add)
   q = e.add_parser("remove", help="remove an entry (its values and dex places go)")
   q.add_argument("key")
   q.set_defaults(run=cmd_entry_remove)
   q = e.add_parser("move", help="move an entry up or down")
   q.add_argument("key")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_entry_move)
   q = e.add_parser("set", help="rename an entry (dexes and values follow) or set its species (- none)")
   q.add_argument("key")
   q.add_argument("--key", dest="new_key")
   q.add_argument("--species")
   q.set_defaults(run=cmd_entry_set)
   e.add_parser("fill", help="an entry for every battle species no entry has").set_defaults(run=cmd_entry_fill)


def _register_dexes(a: argparse._SubParsersAction) -> None:
   """!Adds `dex ...`.
   @param a  the group's subparsers
   @return None
   """
   d = a.add_parser("dex", help="the dexes (each its own numbering)").add_subparsers(dest="dex_command",
                                                                                     metavar="ACTION")
   d.required = True
   d.add_parser("list", help="the dexes and their entries").set_defaults(run=cmd_dex_list)
   q = d.add_parser("add", help="add a dex")
   q.add_argument("name")
   q.add_argument("--entries", default=bs.ALL, help="all, or entry keys in its order (a,b)")
   q.set_defaults(run=cmd_dex_add)
   q = d.add_parser("remove", help="remove a dex")
   q.add_argument("name")
   q.set_defaults(run=cmd_dex_remove)
   q = d.add_parser("rename", help="rename a dex")
   q.add_argument("old")
   q.add_argument("new")
   q.set_defaults(run=cmd_dex_rename)
   q = d.add_parser("move", help="move a dex up or down")
   q.add_argument("name")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_dex_move)
   q = d.add_parser("set", help="the entries a dex numbers, in order (all, or a,b,c)")
   q.add_argument("name")
   q.add_argument("entries")
   q.set_defaults(run=cmd_dex_set)


def _settings_args(q: argparse.ArgumentParser) -> None:
   """!Adds a parameter's settings.
   @param q  parser
   @return None
   """
   for k in NUMBER_SETTINGS:
      q.add_argument(f"--{k}", metavar="N")
   for k in NAME_SETTINGS:
      q.add_argument(f"--{k}", metavar="a,b")
   q.add_argument("--of", metavar="KIND", help="a list's item kind")
   q.add_argument("--storage", metavar="rom|save")
   q.add_argument("--default", metavar="VALUE", help="typed for the kind")


def _register_params(a: argparse._SubParsersAction) -> None:
   """!Adds `param ...`.
   @param a  the group's subparsers
   @return None
   """
   p = a.add_parser("param", help="the parameters every entry has").add_subparsers(dest="param_command",
                                                                                   metavar="ACTION")
   p.required = True
   p.add_parser("list", help="the declarations").set_defaults(run=cmd_param_list)
   q = p.add_parser("add", help="declare a parameter")
   q.add_argument("name")
   q.add_argument("kind", help=", ".join(_kinds()))
   _settings_args(q)
   q.set_defaults(run=cmd_param_add)
   q = p.add_parser("remove", help="remove a parameter with its values")
   q.add_argument("name")
   q.set_defaults(run=cmd_param_remove)
   q = p.add_parser("rename", help="rename a parameter (its values follow)")
   q.add_argument("old")
   q.add_argument("new")
   q.set_defaults(run=cmd_param_rename)
   q = p.add_parser("move", help="move a parameter up or down")
   q.add_argument("name")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_param_move)
   q = p.add_parser("set", help="change a parameter's kind or settings (- takes one away)")
   q.add_argument("name")
   q.add_argument("--kind")
   _settings_args(q)
   q.add_argument("--clear-values", action="store_true", help="drop every entry's value of it first")
   q.set_defaults(run=cmd_param_set)


def _register_areas(a: argparse._SubParsersAction) -> None:
   """!Adds `area ...`.
   @param a  the group's subparsers
   @return None
   """
   r = a.add_parser("area", help="the areas (groups of the world's maps)").add_subparsers(dest="area_command",
                                                                                         metavar="ACTION")
   r.required = True
   r.add_parser("list", help="the areas, their maps and the maps in none").set_defaults(run=cmd_area_list)
   q = r.add_parser("add", help="add an area")
   q.add_argument("name")
   q.add_argument("--maps", default="", help="map names (a,b)")
   q.set_defaults(run=cmd_area_add)
   q = r.add_parser("remove", help="remove an area (overrides drop it)")
   q.add_argument("name")
   q.set_defaults(run=cmd_area_remove)
   q = r.add_parser("rename", help="rename an area (values and overrides follow)")
   q.add_argument("old")
   q.add_argument("new")
   q.set_defaults(run=cmd_area_rename)
   q = r.add_parser("move", help="move an area up or down")
   q.add_argument("name")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_area_move)
   q = r.add_parser("maps", help="an area's maps: show, set (a,b or -), add or remove one")
   q.add_argument("name")
   q.add_argument("maps", nargs="?")
   q.add_argument("--add", action="append", default=[], metavar="MAP")
   q.add_argument("--remove", action="append", default=[], metavar="MAP")
   q.set_defaults(run=cmd_area_maps)


def _register_functions(a: argparse._SubParsersAction) -> None:
   """!Adds `function ...`.
   @param a  the group's subparsers
   @return None
   """
   f = a.add_parser("function", help="the functions the engine computes (habitat, reveal, held_items, research)")
   f = f.add_subparsers(dest="function_command", metavar="ACTION")
   f.required = True
   f.add_parser("list", help="the functions").set_defaults(run=cmd_function_list)
   q = f.add_parser("add", help="declare a function")
   q.add_argument("name")
   q.add_argument("--kind", default=bs.HABITAT_KIND,
                  help=f"the function kind: {bs.HABITAT_KIND} (default), {bs.REVEAL_KIND}, {bs.HELD_ITEMS_KIND} or "
                  f"{bs.RESEARCH_KIND}")
   q.set_defaults(run=cmd_function_add)
   q = f.add_parser("remove", help="remove a function with its overrides")
   q.add_argument("name")
   q.set_defaults(run=cmd_function_remove)
   q = f.add_parser("rename", help="rename a function (overrides follow)")
   q.add_argument("old")
   q.add_argument("new")
   q.set_defaults(run=cmd_function_rename)


def _register_tiers(a: argparse._SubParsersAction) -> None:
   """!Adds `habitat-tiers ...`.
   @param a  the group's subparsers
   @return None
   """
   t = a.add_parser("habitat-tiers", help="the habitat's spawn-rarity tiers (most common first)").add_subparsers(
      dest="tier_command", metavar="ACTION")
   t.required = True
   t.add_parser("list", help="the tiers and each entry's per area").set_defaults(run=cmd_tier_list)
   q = t.add_parser("add", help="add a tier (its min below the tier before's)")
   q.add_argument("name")
   q.add_argument("min", help="the least share of a table: 20%%, 1/5, 0.2 or 0")
   q.add_argument("--at", type=int, help="position (1 the most common; default: the end)")
   q.set_defaults(run=cmd_tier_add)
   q = t.add_parser("remove", help="remove a tier")
   q.add_argument("name")
   q.set_defaults(run=cmd_tier_remove)
   q = t.add_parser("set", help="rename a tier or change its min")
   q.add_argument("name")
   q.add_argument("--name", dest="new_name", metavar="NEW")
   q.add_argument("--min", dest="minimum", metavar="MIN")
   q.set_defaults(run=cmd_tier_set)
   q = t.add_parser("move", help="move a tier up (more common) or down")
   q.add_argument("name")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_tier_move)
   t.add_parser("clear", help="take every tier away").set_defaults(run=cmd_tier_clear)


def _register_reveal(a: argparse._SubParsersAction) -> None:
   """!Adds `reveal ...`.
   @param a  the group's subparsers
   @return None
   """
   r = a.add_parser("reveal", help="the reveal rules: what an entry shows once seen, caught or counted").add_subparsers(
      dest="reveal_command", metavar="ACTION")
   r.required = True
   r.add_parser("list", help="the rules").set_defaults(run=cmd_reveal_list)
   q = r.add_parser("add", help="add a rule")
   q.add_argument("params", help="what it shows: parameters and functions, a,b")
   q.add_argument("when", help="seen, caught or COUNTER>=N; several joined with ',' (all must hold)")
   q.add_argument("--at", type=int, help="position (1 first; default: the end)")
   q.set_defaults(run=cmd_reveal_add)
   q = r.add_parser("remove", help="remove a rule")
   q.add_argument("number", type=int, help="the rule (1 first)")
   q.set_defaults(run=cmd_reveal_remove)
   q = r.add_parser("set", help="change a rule")
   q.add_argument("number", type=int, help="the rule (1 first)")
   q.add_argument("--params", help="what it shows now, a,b")
   q.add_argument("--when", help="its condition now")
   q.set_defaults(run=cmd_reveal_set)
   q = r.add_parser("move", help="move a rule up or down")
   q.add_argument("number", type=int, help="the rule (1 first)")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_reveal_move)
   q = r.add_parser("preview", help="what an entry in a dex state shows")
   q.add_argument("state", choices=list(bs.DEX_STATES))
   q.add_argument("--counter", action="append", default=[], metavar="NAME=N", help="a save number's value")
   q.add_argument("--entry", help="the entry whose research tasks the counters give a level (default: tasks of "
                  "every entry only)")
   q.set_defaults(run=cmd_reveal_preview)


def _register_research(a: argparse._SubParsersAction) -> None:
   """!D-52: adds `research ...`.
   @param a  the group's subparsers
   @return None
   """
   r = a.add_parser("research", help="the research tasks (counters events raise, steps giving points) and levels")
   s = r.add_subparsers(dest="research_command", metavar="ACTION")
   s.required = True
   s.add_parser("list", help="the tasks and the levels").set_defaults(run=cmd_research_list)
   q = s.add_parser("add", help="add a task")
   q.add_argument("name")
   q.add_argument("event", help="recruited, defeated, transformed, form_changed, move_used or seen")
   q.add_argument("counter", help="a save number parameter of the entry")
   q.add_argument("steps", help="the counter's values, rising: a,b")
   q.add_argument("points", help="one number for every step, or one per step: a,b")
   q.add_argument("--move", help="move_used: the move it counts (default: every move)")
   q.add_argument("--entries", help="the entries it is one of, a,b (default: every entry)")
   q.add_argument("--at", type=int, help="position (1 first; default: the end)")
   q.set_defaults(run=cmd_research_add)
   q = s.add_parser("remove", help="remove a task (its counter stays)")
   q.add_argument("name")
   q.set_defaults(run=cmd_research_remove)
   q = s.add_parser("set", help="change a task (--move - / --entries - take one away)")
   q.add_argument("name")
   q.add_argument("--name", dest="new_name", help="its new name")
   q.add_argument("--event")
   q.add_argument("--counter")
   q.add_argument("--steps", help="a,b")
   q.add_argument("--points", help="a or a,b")
   q.add_argument("--move")
   q.add_argument("--entries", help="a,b")
   q.set_defaults(run=cmd_research_set)
   q = s.add_parser("move", help="move a task up or down")
   q.add_argument("name")
   q.add_argument("direction", choices=list(MOVES))
   q.set_defaults(run=cmd_research_move)
   q = s.add_parser("levels", help="the points each research level needs, rising: a,b,c (- none)")
   q.add_argument("levels")
   q.set_defaults(run=cmd_research_levels)
   q = s.add_parser("preview", help="an entry's tasks, points and level at some counter values")
   q.add_argument("entry")
   q.add_argument("--counter", action="append", default=[], metavar="NAME=N", help="a save number's value")
   q.set_defaults(run=cmd_research_preview)


def _kinds() -> list[str]:
   """!The parameter kinds, or a placeholder when the engine is not found yet (help text only).
   @return names
   """
   try:
      return bs.kinds()
   except Exception:   # the engine is looked up when a command runs; --help works without it
      return ["see the engine's docs/DATA_FORMATS.md"]


# -- helpers --------------------------------------------------------------------------------------------------------

def _open(args: argparse.Namespace) -> bs.Bestiary:
   """!The bestiary PROJECT names.
   @param args  parsed arguments
   @return Bestiary
   """
   return bs.Bestiary.open(args.project)


def _names(text: str) -> list[str]:
   """!"a,b" to names ("-" and "" to none).
   @param text  text
   @return names
   """
   return bs.split_names(text)


def _registry(args: argparse.Namespace) -> Any:
   """!The studio's extensions with the plugins PROJECT lists.
   @param args  parsed arguments
   @return plugins.Registry
   """
   from ..core import codepage
   from .main import plugin_registry
   found = codepage.find_project(args.project)
   reg = plugin_registry(found) if found is not None else plugin_registry()
   for _where, msg in reg.errors:
      print(f"capsule-studio: plugin not loaded: {msg}")
   return reg


def _change(args: argparse.Namespace, fn: Callable[[bs.Bestiary], object]) -> bs.Bestiary:
   """!Runs a change and saves.
   @param args  parsed arguments
   @param fn    callable(Bestiary)
   @return the Bestiary
   """
   b = _open(args)
   try:
      fn(b)
   except DocumentError as e:
      raise CommandError(str(e)) from None
   b.save()
   return b


def _print_held(b: bs.Bestiary, key: str) -> None:
   """!Prints an entry's unowned held items.
   @param b    Bestiary
   @param key  the entry
   @return None
   """
   items = b.held_items(key)
   if items is None:
      print(f"{key}: no held items ({b.error() or 'the bestiary declares no held_items function'})")
      return
   shown = ", ".join(f"{h.item} {h.chance}" for h in items) or "nothing"
   print(f"{key} holds: {shown}")


def cmd_held(args: argparse.Namespace) -> int:
   """!bestiary held.
   @param args  parsed arguments
   @return status (1 when the bestiary declares no held_items function or does not compile)
   """
   b = _open(args)
   if b.held_items_name() is None or b.error() is not None:
      print(f"no held items ({b.error() or 'the bestiary declares no held_items function'}; add one: "
            f"bestiary PROJECT function add {bs.DEFAULT_HELD_ITEMS_NAME} --kind {bs.HELD_ITEMS_KIND})")
      return PROBLEMS_STATUS
   for k in [args.entry] if args.entry is not None else b.entry_keys():
      try:
         _print_held(b, k)
      except DocumentError as e:
         raise CommandError(str(e)) from None
   return 0


def _print_habitat(b: bs.Bestiary, key: str, full: bool) -> None:
   """!Prints an entry's habitat.
   @param b     Bestiary
   @param key   the entry
   @param full  also the computed habitat and the override
   @return None
   """
   view = b.habitat(key)
   if view is None:
      print(f"{key}: no habitat ({b.error() or 'the bestiary declares no habitat function'})")
      return

   def line(records: list[bs.HabitatRecord]) -> str:
      """!Records as text.
      @param records  HabitatRecords
      @return text
      """
      parts = []
      for r in records:
         # each method with its tier (and, in full, its share of the area's tables)
         how = ", ".join(m + (f": {r.tiers[k]}" if r.tiers else "") +
                         (f" {bs.percent(r.shares[k])}" if full and r.shares else "")
                         for k, m in enumerate(r.methods)) or "added"
         need = f"; requires {', '.join(r.conditions)}" if r.conditions else ""
         parts.append(f"{r.area} ({how}{need})")
      return ", ".join(parts) or "none"

   if not full:
      print(f"{key}: {'hidden' if view.hidden else line(view.records)}")
      return
   print(f"computed: {line(view.computed)}")
   print(f"override: add {', '.join(view.added) or '-'}; remove {', '.join(view.removed) or '-'}; "
         f"hidden {'on' if view.hidden else 'off'}")
   print(f"habitat: {'hidden' if view.hidden else line(view.records)}")
   levels = b.habitat_levels(key)   # the world's worlds tree: where it lives, by level
   if levels:
      lives = [f"{kind} {name}" for kind, name, there, _areas in levels if there]
      print(f"lives in: {', '.join(lives) or 'none'}")


def _decl_text(decl: dict[str, Any]) -> str:
   """!A parameter declaration as one line.
   @param decl  the declaration
   @return text
   """
   rest = ", ".join(f"{k} {json.dumps(v)}" for k, v in decl.items() if k not in bs.DECLARATION_KEYS)
   return f"{decl.get('name')}: {decl.get('kind')}" + (f" ({rest})" if rest else "")


def _settings(args: argparse.Namespace, kind: str, of: str | None, removable: bool) -> dict[str, Any]:
   """!The settings given on the command line.
   @param args       parsed arguments
   @param kind       the parameter's kind (for --default)
   @param of         a list's item kind (for --default)
   @param removable  "-" takes a setting away (None)
   @return {key: value or None}
   """
   out: dict[str, Any] = {}
   for k in NUMBER_SETTINGS + NAME_SETTINGS + WORD_SETTINGS + ("default",):
      text = getattr(args, k)
      if text is None:
         continue
      if removable and text == REMOVE:
         out[k] = None
      elif k in NUMBER_SETTINGS:
         try:
            out[k] = int(text, 0)
         except ValueError:
            raise CommandError(f"--{k}: a whole number, got {text!r}") from None
      elif k in NAME_SETTINGS:
         out[k] = _names(text)
      elif k == "default":
         out[k] = bs.parse_value({"kind": kind, "of": out.get("of", of)}, text)
      else:
         out[k] = text
   return out


# -- commands --------------------------------------------------------------------------------------------------------

def cmd_new(args: argparse.Namespace) -> None:
   """!bestiary new.
   @param args  parsed arguments
   @return None
   """
   try:
      b = bs.create(args.project, rel=args.file, fill=not args.no_fill)
   except DocumentError as e:
      raise CommandError(str(e)) from None
   b.save()
   print(f"{b.path.name}: {len(b.entries())} entries")


def cmd_show(args: argparse.Namespace) -> int:
   """!bestiary show.
   @param args  parsed arguments
   @return status (1 when it does not compile)
   """
   b = _open(args)
   print(f"bestiary: {b.path.name} ({len(b.entries())} entries; species from "
         f"{b.battle_path().name if b.battle_path() else '(none)'})")
   for d in b.dexes():
      listed = d.get("entries", bs.ALL)
      print(f"dex {d.get('name')}: " + ("all" if listed == bs.ALL else f"{len(listed)} entries"))
   for p in b.params():
      print(f"param {_decl_text(p)}")
   for a in b.areas():
      print(f"area {a.get('name')}: {', '.join(a.get('maps', [])) or '(no maps)'}")
   for f in b.functions():
      print(f"function {f.get('name')}: {f.get('kind')}")
   if b.tiers():
      print("tiers: " + ", ".join(f"{t.get('name')} {bs.format_share(t.get(bs.TIER_MIN))}" for t in b.tiers()))
   for k, r in enumerate(b.reveal_rules(), 1):
      print(f"reveal {k}: {_rule_text(r)}")
   for x in b.research_tasks():   # D-52
      print(f"research task {_task_text(x)}")
   if b.research_function() is not None:
      print(f"research levels: {bs.format_numbers(b.research_levels()) or '-'}")
   error = b.error()
   if error:
      print(f"error: {error}")
      return PROBLEMS_STATUS
   for w in b.warnings():
      print(w)
   if b.habitat_name() is not None:
      for k in b.entry_keys():
         _print_habitat(b, k, False)
   if b.held_items_name() is not None:
      for k in b.entry_keys():
         _print_held(b, k)
   return 0


def cmd_check(args: argparse.Namespace) -> int:
   """!bestiary check.
   @param args  parsed arguments
   @return status (1 on errors)
   """
   b = _open(args)
   found = b.diagnostics(_registry(args))
   for d in found:
      print(f"{d.level}: {d.message}" + (f" [{d.plugin}]" if d.plugin else ""))
   if not found:
      print("ok: the bestiary compiles")
   return PROBLEMS_STATUS if any(d.level == "error" for d in found) else 0


def cmd_entry_list(args: argparse.Namespace) -> None:
   """!bestiary entry list.
   @param args  parsed arguments
   @return None
   """
   b = _open(args)
   params = [p.get("name") for p in b.params()]
   for n, e in enumerate(b.entries(), 1):
      vals = "; ".join(f"{p} {bs.shown_value(b, e.get('key'), p)}" for p in params
                       if bs.shown_value(b, e.get("key"), p))
      print(f"{n:>4} {e.get('key')}: {e.get('species') or '(no species)'}" + (f"  [{vals}]" if vals else ""))


def cmd_entry_add(args: argparse.Namespace) -> None:
   """!bestiary entry add.
   @param args  parsed arguments
   @return None
   """
   at = None if args.at is None else args.at - 1
   _change(args, lambda b: print(f"entry {bs.add_entry(b, args.key, args.species, at) + 1}"))


def cmd_entry_remove(args: argparse.Namespace) -> None:
   """!bestiary entry remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.remove_entry(b, args.key))


def cmd_entry_move(args: argparse.Namespace) -> None:
   """!bestiary entry move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"entry {bs.move_entry(b, args.key, MOVES[args.direction]) + 1}"))


def cmd_entry_set(args: argparse.Namespace) -> None:
   """!bestiary entry set.
   @param args  parsed arguments
   @return None
   """
   if args.new_key is None and args.species is None:
      raise CommandError("give --key or --species")
   clear = args.species == REMOVE
   _change(args, lambda b: bs.set_entry(b, args.key, args.new_key, None if clear else args.species, clear))


def cmd_entry_fill(args: argparse.Namespace) -> None:
   """!bestiary entry fill.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"added: {', '.join(bs.fill_entries(b)) or 'nothing (every species has one)'}"))


def cmd_dex_list(args: argparse.Namespace) -> None:
   """!bestiary dex list.
   @param args  parsed arguments
   @return None
   """
   b = _open(args)
   for d in b.dexes():
      name = d.get("name")
      shown = "all" if d.get("entries", bs.ALL) == bs.ALL else ", ".join(b.dex_entries(name))
      print(f"{name}: {shown}")


def _entries_arg(text: str) -> list[str] | str:
   """!"all" or entry keys.
   @param text  text
   @return "all" or keys
   """
   return bs.ALL if text == bs.ALL else _names(text)


def cmd_dex_add(args: argparse.Namespace) -> None:
   """!bestiary dex add.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.add_dex(b, args.name, _entries_arg(args.entries)))


def cmd_dex_remove(args: argparse.Namespace) -> None:
   """!bestiary dex remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.remove_dex(b, args.name))


def cmd_dex_rename(args: argparse.Namespace) -> None:
   """!bestiary dex rename.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.rename_dex(b, args.old, args.new))


def cmd_dex_move(args: argparse.Namespace) -> None:
   """!bestiary dex move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.move_dex(b, args.name, MOVES[args.direction]))


def cmd_dex_set(args: argparse.Namespace) -> None:
   """!bestiary dex set.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.set_dex(b, args.name, _entries_arg(args.entries)))


def cmd_param_list(args: argparse.Namespace) -> None:
   """!bestiary param list.
   @param args  parsed arguments
   @return None
   """
   for p in _open(args).params():
      print(_decl_text(p))


def cmd_param_add(args: argparse.Namespace) -> None:
   """!bestiary param add.
   @param args  parsed arguments
   @return None
   """
   settings = _settings(args, args.kind, None, False)
   _change(args, lambda b: bs.add_param(b, args.name, args.kind, settings))


def cmd_param_remove(args: argparse.Namespace) -> None:
   """!bestiary param remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"{bs.remove_param(b, args.name)} value(s) removed"))


def cmd_param_rename(args: argparse.Namespace) -> None:
   """!bestiary param rename.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"{bs.rename_param(b, args.old, args.new)} value(s) followed"))


def cmd_param_move(args: argparse.Namespace) -> None:
   """!bestiary param move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.move_param(b, args.name, MOVES[args.direction]))


def cmd_param_set(args: argparse.Namespace) -> None:
   """!bestiary param set.
   @param args  parsed arguments
   @return None
   """
   def run(b: bs.Bestiary) -> None:
      """!The change.
      @param b  Bestiary
      @return None
      """
      decl = b.param(args.name)
      settings = _settings(args, args.kind or decl.get("kind"), decl.get("of"), True)
      dropped = bs.set_param(b, args.name, args.kind, settings, args.clear_values)
      if dropped:
         print(f"{dropped} value(s) removed")

   _change(args, run)


def cmd_value(args: argparse.Namespace) -> None:
   """!bestiary value.
   @param args  parsed arguments
   @return None
   """
   def run(b: bs.Bestiary) -> None:
      """!The change.
      @param b  Bestiary
      @return None
      """
      if args.clear:
         value = None
      elif args.json is not None:
         try:
            value = json.loads(args.json)
         except json.JSONDecodeError as e:
            raise CommandError(f"--json: {e}") from None
      elif args.value is None:
         print(f"{args.entry} {args.param}: {bs.shown_value(b, args.entry, args.param) or '(default)'}")
         return
      else:
         value = bs.parse_value(b.param(args.param), args.value)
      bs.set_value(b, args.entry, args.param, value)

   _change(args, run)


def cmd_area_list(args: argparse.Namespace) -> None:
   """!bestiary area list.
   @param args  parsed arguments
   @return None
   """
   b = _open(args)
   for a in b.areas():
      print(f"{a.get('name')}: {', '.join(a.get('maps', [])) or '(no maps)'}")
   unplaced = b.unplaced_maps()
   if unplaced:
      print(f"maps with encounter tables in no area: {', '.join(unplaced)}")


def cmd_area_add(args: argparse.Namespace) -> None:
   """!bestiary area add.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.add_area(b, args.name, _names(args.maps)))


def cmd_area_remove(args: argparse.Namespace) -> None:
   """!bestiary area remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.remove_area(b, args.name))


def cmd_area_rename(args: argparse.Namespace) -> None:
   """!bestiary area rename.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"{bs.rename_area(b, args.old, args.new)} place(s) followed"))


def cmd_area_move(args: argparse.Namespace) -> None:
   """!bestiary area move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.move_area(b, args.name, MOVES[args.direction]))


def cmd_area_maps(args: argparse.Namespace) -> None:
   """!bestiary area maps.
   @param args  parsed arguments
   @return None
   """
   def run(b: bs.Bestiary) -> None:
      """!The change (or the listing).
      @param b  Bestiary
      @return None
      """
      maps = list(b.area(args.name).get("maps", []))
      if args.maps is None and not args.add and not args.remove:
         print(f"{args.name}: {', '.join(maps) or '(no maps)'}")
         return
      if args.maps is not None:
         maps = _names(args.maps)
      maps += [m for m in args.add if m not in maps]
      maps = [m for m in maps if m not in args.remove]
      bs.set_area_maps(b, args.name, maps)

   _change(args, run)


def cmd_habitat(args: argparse.Namespace) -> None:
   """!bestiary habitat.
   @param args  parsed arguments
   @return None
   """
   hidden = None if args.hidden is None else SWITCH[args.hidden]
   if args.add or args.remove or args.clear or hidden is not None:
      b = _change(args, lambda b: bs.set_override(b, args.entry, args.add, args.remove, args.clear, hidden))
   else:
      b = _open(args)
      b.entry(args.entry)
   _print_habitat(b, args.entry, True)


def cmd_function_list(args: argparse.Namespace) -> None:
   """!bestiary function list.
   @param args  parsed arguments
   @return None
   """
   for f in _open(args).functions():
      print(f"{f.get('name')}: {f.get('kind')}")


def cmd_function_add(args: argparse.Namespace) -> None:
   """!bestiary function add.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.add_function(b, args.name, args.kind))


def cmd_function_remove(args: argparse.Namespace) -> None:
   """!bestiary function remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"{bs.remove_function(b, args.name)} override(s) removed"))


def cmd_function_rename(args: argparse.Namespace) -> None:
   """!bestiary function rename.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.rename_function(b, args.old, args.new))


def _rule_text(rule: dict[str, Any]) -> str:
   """!A reveal rule as one line.
   @param rule  the rule
   @return "a, b when caught, met>=2"
   """
   return f"{', '.join(map(str, rule.get(bs.RULE_PARAMS) or []))} when {bs.format_when(rule.get(bs.RULE_WHEN))}"


def cmd_tier_list(args: argparse.Namespace) -> None:
   """!bestiary habitat-tiers list.
   @param args  parsed arguments
   @return None
   """
   b = _open(args)
   tiers = b.tiers()
   for k, t in enumerate(tiers, 1):
      print(f"{k}. {t.get('name')}: from {bs.format_share(t.get(bs.TIER_MIN))}")
   if not tiers:
      print("no tiers (bestiary PROJECT habitat-tiers add NAME MIN)")
      return
   names = [t.get("name") for t in tiers]
   for key in b.entry_keys():
      areas = b.area_tiers(key)
      if areas:
         print(f"{key}: " + ", ".join(f"{a} {names[t] if t is not None else '(added)'}" for a, t in areas.items()))


def cmd_tier_add(args: argparse.Namespace) -> None:
   """!bestiary habitat-tiers add.
   @param args  parsed arguments
   @return None
   """
   at = args.at - 1 if args.at is not None else None
   _change(args, lambda b: bs.add_tier(b, args.name, bs.parse_share(args.min), at))


def cmd_tier_remove(args: argparse.Namespace) -> None:
   """!bestiary habitat-tiers remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.remove_tier(b, args.name))


def cmd_tier_set(args: argparse.Namespace) -> None:
   """!bestiary habitat-tiers set.
   @param args  parsed arguments
   @return None
   """
   minimum = bs.parse_share(args.minimum) if args.minimum is not None else None
   _change(args, lambda b: bs.set_tier(b, args.name, args.new_name, minimum))


def cmd_tier_move(args: argparse.Namespace) -> None:
   """!bestiary habitat-tiers move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"{args.name} is tier {bs.move_tier(b, args.name, MOVES[args.direction]) + 1}"))


def cmd_tier_clear(args: argparse.Namespace) -> None:
   """!bestiary habitat-tiers clear.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"{bs.clear_tiers(b)} tier(s) removed"))


def cmd_reveal_list(args: argparse.Namespace) -> None:
   """!bestiary reveal list.
   @param args  parsed arguments
   @return None
   """
   b = _open(args)
   if b.reveal_function() is None:
      print("no reveal function (bestiary PROJECT function add reveal --kind reveal)")
      return
   rules = b.reveal_rules()
   for k, r in enumerate(rules, 1):
      print(f"{k}. {_rule_text(r)}")
   if not rules:
      print("no rules: every parameter shows")


def _when(text: str) -> Any:
   """!A WHEN argument.
   @param text  the text
   @return the manifest's "when"
   """
   try:
      return bs.parse_when(text)
   except DocumentError as e:
      raise CommandError(str(e)) from None


def cmd_reveal_add(args: argparse.Namespace) -> None:
   """!bestiary reveal add.
   @param args  parsed arguments
   @return None
   """
   when = _when(args.when)
   at = args.at - 1 if args.at is not None else None
   _change(args, lambda b: print(f"rule {bs.add_rule(b, _names(args.params), when, at) + 1}"))


def cmd_reveal_remove(args: argparse.Namespace) -> None:
   """!bestiary reveal remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.remove_rule(b, args.number - 1))


def cmd_reveal_set(args: argparse.Namespace) -> None:
   """!bestiary reveal set.
   @param args  parsed arguments
   @return None
   """
   when = _when(args.when) if args.when is not None else None
   params = _names(args.params) if args.params is not None else None
   _change(args, lambda b: bs.set_rule(b, args.number - 1, params, when))


def cmd_reveal_move(args: argparse.Namespace) -> None:
   """!bestiary reveal move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"rule {bs.move_rule(b, args.number - 1, MOVES[args.direction]) + 1}"))


def cmd_reveal_preview(args: argparse.Namespace) -> int:
   """!bestiary reveal preview.
   @param args  parsed arguments
   @return status (1 when the bestiary does not compile)
   """
   b = _open(args)
   counters = _counters(args.counter)
   try:
      shown = b.reveal_preview(args.state, counters, args.entry)
   except DocumentError as e:
      raise CommandError(str(e)) from None
   if b.error():
      print(f"error: {b.error()}")
      return PROBLEMS_STATUS
   print(f"shown: {', '.join(n for n, on in shown if on) or '-'}")
   print(f"hidden: {', '.join(n for n, on in shown if not on) or '-'}")
   return 0


def _counters(given: list[str]) -> dict[str, int]:
   """!--counter NAME=N arguments.
   @param given  the arguments
   @return {name: value}
   """
   counters: dict[str, int] = {}
   for c in given:
      name, _, n = c.partition("=")
      try:
         counters[name.strip()] = int(n, 0)
      except ValueError:
         raise CommandError(f"--counter {c!r}: NAME=N with a whole number") from None
   return counters


def _task_text(task: dict[str, Any]) -> str:
   """!D-52: a research task as one line.
   @param task  the task
   @return "sightings: seen raises met; steps 1, 2, 5; points 10 [move Strike] [entries a, b]"
   """
   text = (f"{task.get('name')}: {task.get(bs.TASK_EVENT)} raises {task.get(bs.TASK_COUNTER)}; steps "
           f"{bs.format_numbers(task.get(bs.TASK_STEPS))}; points {bs.format_numbers(task.get(bs.TASK_POINTS))}")
   if task.get(bs.TASK_MOVE):
      text += f"; move {task.get(bs.TASK_MOVE)}"
   if task.get(bs.TASK_ENTRIES):
      text += f"; entries {', '.join(map(str, task.get(bs.TASK_ENTRIES)))}"
   return text


def _numbers(text: str, what: str) -> list[int]:
   """!D-52: a,b whole numbers.
   @param text  the argument
   @param what  what they are
   @return numbers
   """
   try:
      return bs.parse_numbers(text, what)
   except DocumentError as e:
      raise CommandError(str(e)) from None


def _points(text: str) -> int | list[int]:
   """!D-52: a POINTS argument.
   @param text  the argument
   @return a number or one per step
   """
   try:
      return bs.parse_points(text)
   except DocumentError as e:
      raise CommandError(str(e)) from None


def cmd_research_list(args: argparse.Namespace) -> None:
   """!bestiary research list.
   @param args  parsed arguments
   @return None
   """
   b = _open(args)
   if b.research_function() is None:
      print("no research function (bestiary PROJECT function add research --kind research)")
      return
   for k, x in enumerate(b.research_tasks(), 1):
      print(f"{k}. {_task_text(x)}")
   if not b.research_tasks():
      print("no tasks")
   print(f"levels: {bs.format_numbers(b.research_levels()) or '-'}")


def cmd_research_add(args: argparse.Namespace) -> None:
   """!bestiary research add.
   @param args  parsed arguments
   @return None
   """
   steps, points = _numbers(args.steps, "steps"), _points(args.points)
   entries = _names(args.entries) if args.entries is not None else None
   at = args.at - 1 if args.at is not None else None

   def add(b: bs.Bestiary) -> None:
      """!Adds the task and prints its number.
      @param b  Bestiary
      @return None
      """
      print(f"task {bs.add_task(b, args.name, args.event, args.counter, steps, points, args.move, entries, at) + 1}")
   _change(args, add)


def cmd_research_remove(args: argparse.Namespace) -> None:
   """!bestiary research remove.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: bs.remove_task(b, args.name))


def cmd_research_set(args: argparse.Namespace) -> None:
   """!bestiary research set.
   @param args  parsed arguments
   @return None
   """
   steps = _numbers(args.steps, "steps") if args.steps is not None else None
   points = _points(args.points) if args.points is not None else None
   move = "" if args.move == REMOVE else args.move
   entries = None if args.entries is None else [] if args.entries == REMOVE else _names(args.entries)
   _change(args, lambda b: bs.set_task(b, args.name, args.new_name, args.event, args.counter, steps, points, move,
                                       entries))


def cmd_research_move(args: argparse.Namespace) -> None:
   """!bestiary research move.
   @param args  parsed arguments
   @return None
   """
   _change(args, lambda b: print(f"task {bs.move_task(b, args.name, MOVES[args.direction]) + 1}"))


def cmd_research_levels(args: argparse.Namespace) -> None:
   """!bestiary research levels.
   @param args  parsed arguments
   @return None
   """
   levels = [] if args.levels == REMOVE else _numbers(args.levels, "levels")
   _change(args, lambda b: bs.set_levels(b, levels))


def cmd_research_preview(args: argparse.Namespace) -> int:
   """!bestiary research preview.
   @param args  parsed arguments
   @return status (1 when the bestiary does not compile or declares no research function)
   """
   b = _open(args)
   try:
      view = b.research_preview(args.entry, _counters(args.counter))
   except DocumentError as e:
      raise CommandError(str(e)) from None
   if view is None:
      print(f"no research ({b.error() or 'the bestiary declares no research function'})")
      return PROBLEMS_STATUS
   for x in view.tasks:
      print(f"{x.task}: {x.counter} {x.value}, steps {x.reached}/{x.steps}, {x.points} points")
   print(f"{view.entry}: {view.points} points, level {view.level} of {len(view.levels)}")
   return 0


def cmd_import(args: argparse.Namespace) -> None:
   """!bestiary import.
   @param args  parsed arguments
   @return None
   """
   reg = _registry(args)
   if args.list or args.importer is None:
      found = reg.bestiary_importers()
      for imp in found:
         print(f"{imp.id}: {imp.title}" + (f" ({imp.description})" if imp.description else ""))
      if not found:
         print("no bestiary importer is registered (a plugin the project lists adds them)")
      return
   if args.source is None:
      raise CommandError("give the importer's FILE")
   _change(args, lambda b: [print(line) for line in bs.run_importer(b, reg, args.importer, args.source,
                                                                     args.options)])
