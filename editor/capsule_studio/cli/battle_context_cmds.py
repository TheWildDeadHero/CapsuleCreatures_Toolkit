"""!`capsule-studio battle FILE context ...` (engine D-51): the structure manifest's battle context, the names effect
logic compares what a battle is about with (core.structure.battle_context; the Structure > Battle context page).

    battle FILE context show                      every list (times_of_day: its default when not given)
    battle FILE context set LIST [NAME ...]       a list's names in order (none given: an empty list; one name
                                                  changed in its place is a rename, as with rename)
    battle FILE context rename LIST OLD NEW       renames a name: the effect logic and the plugins' data follow
    battle FILE context uses LIST NAME            where a name is used (the logic, the plugins' data)
    battle FILE context clear LIST                takes a list out (times_of_day: back to the transformation's)
    battle FILE context from-world WORLD          the world's encounter methods and map kinds, in its order
    battle FILE context check WORLD               where the world lists differ from a world's (exit 1)

LIST is one of the engine's (encounter_methods, map_kinds, battle_kinds, times_of_day). Editing actions save only
when the result compiles (battle_cmds.save_if_valid); taking out a name the logic or a plugin's data still uses is
refused (the message names where). With --project, renames follow into the game's plugins' data too.
"""
from __future__ import annotations

import argparse

from ..core.structure import battle_context
from .battle_cmds import open_project, save_if_valid


def register_actions(s: argparse._SubParsersAction) -> None:
   """!Adds the context action to the battle group.
   @param s  the battle group's subparsers
   @return None
   """
   q = s.add_parser("context", help="the battle context's names: show | set | rename | uses | clear | from-world | "
                                    "check")
   a = q.add_subparsers(dest="context_command", metavar="ACTION")
   a.required = True
   a.add_parser("show", help="every list").set_defaults(run=cmd_show)
   r = a.add_parser("set", help="a list's names in order")
   r.add_argument("list", choices=battle_context.lists())
   r.add_argument("names", nargs="*", metavar="NAME")
   r.set_defaults(run=cmd_set)
   r = a.add_parser("rename", help="rename a name (the logic and the plugins' data follow)")
   r.add_argument("list", choices=battle_context.lists())
   r.add_argument("old")
   r.add_argument("new")
   r.set_defaults(run=cmd_rename)
   r = a.add_parser("uses", help="where a name is used")
   r.add_argument("list", choices=battle_context.lists())
   r.add_argument("name")
   r.set_defaults(run=cmd_uses)
   r = a.add_parser("clear", help="take a list out")
   r.add_argument("list", choices=battle_context.lists())
   r.set_defaults(run=cmd_clear)
   r = a.add_parser("from-world", help="copy the world's encounter methods and map kinds")
   r.add_argument("world", help="the world manifest (world.json)")
   r.set_defaults(run=cmd_from_world)
   r = a.add_parser("check", help="compare the world lists with a world's")
   r.add_argument("world", help="the world manifest (world.json)")
   r.set_defaults(run=cmd_check)


def cmd_show(args: argparse.Namespace) -> int:
   """!Prints every list.
   @param args  parsed arguments
   @return 0
   """
   p = open_project(args)
   for line in battle_context.lines(p.structure):
      print(line)
   return 0


def cmd_set(args: argparse.Namespace) -> int:
   """!Sets a list.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Battle context {args.list}"):
      battle_context.set_names(p.structure, args.list, args.names)
   return save_if_valid(p)


def cmd_rename(args: argparse.Namespace) -> int:
   """!Renames a name and what names it.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Rename {args.list} {args.old}"):
      followed = battle_context.rename(p.structure, args.list, args.old, args.new)
   for where in followed:
      print(f"followed: {where}")
   print(f"renamed {args.old} to {args.new} ({len(followed)} place(s) followed)")
   if args.list in battle_context.WORLD_LISTS:
      print("note: the world names its own list: rename it there too (context check WORLD)")
   return save_if_valid(p)


def cmd_uses(args: argparse.Namespace) -> int:
   """!Prints where a name is used.
   @param args  parsed arguments
   @return 0
   """
   p = open_project(args)
   found = battle_context.uses(p.structure, args.list, args.name)
   for where in found:
      print(where)
   if not found:
      print(f"nothing uses {args.list} {args.name}")
   return 0


def cmd_clear(args: argparse.Namespace) -> int:
   """!Takes a list out.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   with p.structure.edit(f"Clear battle context {args.list}"):
      battle_context.set_names(p.structure, args.list, None)
   return save_if_valid(p)


def cmd_from_world(args: argparse.Namespace) -> int:
   """!Copies a world's lists.
   @param args  parsed arguments
   @return 0 or 1
   """
   p = open_project(args)
   world = battle_context.read_world(args.world)
   with p.structure.edit("Battle context from the world"):
      changed = battle_context.from_world(p.structure, world)
   print(f"changed: {', '.join(changed) or 'nothing'}")
   return save_if_valid(p) if changed else 0


def cmd_check(args: argparse.Namespace) -> int:
   """!Compares the world lists with a world's.
   @param args  parsed arguments
   @return 0 when they agree, 1 otherwise
   """
   p = open_project(args)
   problems = battle_context.check_world(p.structure, battle_context.read_world(args.world))
   for line in problems:
      print(line)
   if not problems:
      print("the battle context agrees with the world")
   return 1 if problems else 0
