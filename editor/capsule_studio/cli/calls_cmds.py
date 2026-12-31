"""!`capsule-studio battle FILE calls ...`: the structure manifest's contact lists and call methods
(core.structure.calls).

    battle FILE calls show                            the lists, the methods with their changes, the events' scripts
    battle FILE calls add-list NAME [--capacity N]    one more contact list
    battle FILE calls add-method NAME [--list LIST]   one more call method (outgoing, always answered, free)
    battle FILE calls remove-list|remove-method NAME  refused while a method or the game's scripts name it
    battle FILE calls rename-list|rename-method OLD NEW
                                                      the methods and the game's scripts follow
    battle FILE calls move-list|move-method NAME up|down
    battle FILE calls set-list NAME KEY VALUE         label | capacity | accepts ("" leaves an optional one out)
    battle FILE calls set-method NAME KEY VALUE       label | list | direction | check | requires | odds | out_of |
                                                      fee | arrives (on, off) | after | arrive_odds | arrive_out_of |
                                                      rest
    battle FILE calls change add NAME MOMENT ROLE VALUE
                                                      a change: answered | unanswered | arrived | lost
    battle FILE calls change set NAME INDEX VALUE     INDEX: its place as `calls show` counts them
    battle FILE calls change remove NAME INDEX
    battle FILE calls script EVENT [SCRIPT]           ring | arrive | lose; without a script: none
    battle FILE calls preview METHOD SPECIES [--level N] [--role ROLE=N] [--caller SPECIES] [--caller-level N]
                              [--read WORD=N]         a call before any draw (WORD: calls, contacts, alike, coming, a
                                                      context value, flag.NAME or var.NAME)

Editing actions save only when the result compiles (battle_cmds.save_if_valid).
"""
from __future__ import annotations

import argparse

from ..core.structure import calls
from .battle_cmds import open_project, save_if_valid
from .main import CommandError

## `on` / `off` words.
ON_OFF = {"on": True, "off": False}
## `move` directions and their deltas.
MOVES = {"up": -1, "down": 1}
## The kinds by the word their actions end with.
KINDS = {"list": calls.LISTS_KEY, "method": calls.METHODS_KEY}
## The values holding whole numbers.
NUMBER_KEYS = (calls.CAPACITY_KEY, *calls.OUT_OF_ROWS)
## What starts the game's own values of a preview.
GAME_PREFIXES = ("flag.", "var.")
## The values each action of `change` takes after the method's name.
CHANGE_WORDS = {"add": ("MOMENT", "ROLE", "VALUE"), "set": ("INDEX", "VALUE"), "remove": ("INDEX",)}


def register_actions(s: argparse._SubParsersAction) -> None:
   """!Adds the calls actions to the battle group.
   @param s  the battle group's subparsers
   @return None
   """
   q = s.add_parser("calls", help="contact lists and call methods: show | add-list | add-method | remove-... | "
                                  "rename-... | move-... | set-... | change | script | preview")
   a = q.add_subparsers(dest="calls_command", metavar="ACTION")
   a.required = True
   a.add_parser("show", help="the lists, the methods and the events' scripts").set_defaults(run=cmd_show)
   r = a.add_parser("add-list", help="one more contact list")
   r.add_argument("name")
   r.add_argument("--capacity", type=int, default=calls.NEW_CAPACITY, help="the contacts it holds")
   r.set_defaults(run=cmd_add_list)
   r = a.add_parser("add-method", help="one more call method")
   r.add_argument("name")
   r.add_argument("--list", dest="list_name", metavar="LIST", help="the list it reaches (default: the first)")
   r.set_defaults(run=cmd_add_method)
   for word, kind in KINDS.items():
      what = calls.KIND_WORDS[kind]
      r = a.add_parser(f"remove-{word}", help=f"remove a {what}")
      r.add_argument("name")
      r.set_defaults(run=cmd_remove, kind=kind)
      r = a.add_parser(f"rename-{word}", help=f"rename a {what} (the game's scripts follow)")
      r.add_argument("old")
      r.add_argument("new")
      r.set_defaults(run=cmd_rename, kind=kind)
      r = a.add_parser(f"move-{word}", help=f"move a {what} up or down")
      r.add_argument("name")
      r.add_argument("direction", choices=list(MOVES))
      r.set_defaults(run=cmd_move, kind=kind)
      r = a.add_parser(f"set-{word}", help=f"a value of a {what}")
      r.add_argument("name")
      r.add_argument("key", choices=calls.LIST_ROWS if kind == calls.LISTS_KEY else calls.METHOD_ROWS)
      r.add_argument("value")
      r.set_defaults(run=cmd_set, kind=kind)
   r = a.add_parser("change", help="what a method's calls write: add NAME MOMENT ROLE VALUE | set NAME INDEX VALUE | "
                                   "remove NAME INDEX")
   r.add_argument("action", choices=list(CHANGE_WORDS))
   r.add_argument("name")
   r.add_argument("values", nargs="+")
   r.set_defaults(run=cmd_change)
   r = a.add_parser("script", help="the script an event starts")
   r.add_argument("event", choices=calls.events())
   r.add_argument("script", nargs="?", help="the script (left out: none)")
   r.set_defaults(run=cmd_script)
   r = a.add_parser("preview", help="a call before any draw")
   r.add_argument("name", help="the method")
   r.add_argument("species", help="the contact's species")
   r.add_argument("--level", type=int, default=calls.PREVIEW_LEVEL)
   r.add_argument("--role", action="append", default=[], metavar="ROLE=N", help="a custom role of the contact")
   r.add_argument("--caller", metavar="SPECIES", help="the party member that calls")
   r.add_argument("--caller-level", type=int, default=calls.PREVIEW_LEVEL)
   r.add_argument("--read", action="append", default=[], metavar="WORD=N", help="another value the expressions read")
   r.set_defaults(run=cmd_preview)


def _whole(text: str, what: str) -> int:
   """!A whole number.
   @param text  the argument
   @param what  what it is (messages)
   @return it
   @throws CommandError for anything else
   """
   try:
      return int(text)
   except ValueError:
      raise CommandError(f"{what}: a whole number (got {text!r})") from None


def _values(given: list[str]) -> dict[str, int]:
   """!NAME=N arguments.
   @param given  the arguments
   @return {name: value}
   @throws CommandError for one without a number
   """
   out = {}
   for text in given:
      name, _sign, value = text.partition("=")
      out[name] = _whole(value, name)
   return out


def cmd_show(args: argparse.Namespace) -> int:
   """!Prints the section.
   @param args  parsed arguments
   @return 0
   """
   p = open_project(args)   # held: the Documents name their project weakly
   for line in calls.lines(p.structure):
      print(line)
   return 0


def cmd_add_list(args: argparse.Namespace) -> int:
   """!Adds a contact list.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit("Add contact list"):
      calls.add_list(p.structure, args.name, args.capacity)
   return save_if_valid(p)


def cmd_add_method(args: argparse.Namespace) -> int:
   """!Adds a call method.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit("Add call method"):
      calls.add_method(p.structure, args.name, args.list_name)
   return save_if_valid(p)


def cmd_remove(args: argparse.Namespace) -> int:
   """!Removes a contact list or a call method.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Remove {calls.KIND_WORDS[args.kind]}"):
      calls.remove(p.structure, args.kind, args.name)
   return save_if_valid(p)


def cmd_rename(args: argparse.Namespace) -> int:
   """!Renames a contact list or a call method; the scripts follow once the renamed data compiled and was saved.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Rename {calls.KIND_WORDS[args.kind]}"):
      calls.rename(p.structure, args.kind, args.old, args.new, follow=False)
   status = save_if_valid(p)
   if status == 0:
      for place in calls.follow_scripts(p.structure, args.kind, args.old, args.new):
         print(place)
   return status


def cmd_move(args: argparse.Namespace) -> int:
   """!Moves a contact list or a call method up or down.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Move {calls.KIND_WORDS[args.kind]}"):
      calls.move(p.structure, args.kind, args.name, MOVES[args.direction])
   return save_if_valid(p)


def cmd_set(args: argparse.Namespace) -> int:
   """!Sets a value of a contact list or a call method.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   value: object = args.value
   if args.key in NUMBER_KEYS:
      value = _whole(args.value, args.key)
   elif args.key == calls.ARRIVES_KEY:
      if args.value not in ON_OFF:
         raise CommandError(f"{args.key}: on or off (got {args.value!r})")
      value = ON_OFF[args.value]
   setter = calls.set_list if args.kind == calls.LISTS_KEY else calls.set_method
   with p.structure.edit(f"{calls.KIND_WORDS[args.kind].capitalize()} {args.key}"):
      setter(p.structure, args.name, args.key, value)
   return save_if_valid(p)


def cmd_change(args: argparse.Namespace) -> int:
   """!Adds, sets or removes a change of a method.
   @param args  parsed arguments
   @return 0 or 1
   """
   words = CHANGE_WORDS[args.action]
   if len(args.values) != len(words):
      raise CommandError(f"change {args.action} NAME {' '.join(words)}")
   p = open_project(args)
   doc = p.structure
   with doc.edit(f"Call change {args.action}"):
      if args.action == "add":
         calls.add_change(doc, args.name, *args.values)
      elif args.action == "set":
         calls.set_change(doc, args.name, _whole(args.values[0], words[0]), args.values[1])
      else:
         calls.remove_change(doc, args.name, _whole(args.values[0], words[0]))
   return save_if_valid(p)


def cmd_script(args: argparse.Namespace) -> int:
   """!Sets the script an event starts.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Calls {args.event} script"):
      calls.set_script(p.structure, args.event, args.script)
   return save_if_valid(p)


def cmd_preview(args: argparse.Namespace) -> int:
   """!Prints what a call would be.
   @param args  parsed arguments
   @return 0
   """
   p = open_project(args)   # held: the Documents name their project weakly
   doc = p.structure
   calls.entry(doc, calls.METHODS_KEY, args.name)
   read = _values(args.read)
   game = {k: v for k, v in read.items() if k.startswith(GAME_PREFIXES)}
   parts = {k: v for k, v in read.items() if k in calls.call_words()}
   context = {k: v for k, v in read.items() if k not in game and k not in parts}
   caller = calls.test_record(doc, args.caller, args.caller_level) if args.caller is not None else None
   made = calls.preview(doc, args.name, calls.test_record(doc, args.species, args.level, _values(args.role)), caller,
                        parts, context, game)
   if made is None:
      raise CommandError("the battle data does not compile")
   print(calls.preview_text(made))
   return 0
