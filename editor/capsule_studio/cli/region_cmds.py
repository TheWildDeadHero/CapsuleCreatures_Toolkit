"""!`capsule-studio regions ...`: the worlds tree of a world (worlds, regions, subregions, the maps in each) and the
rules each level gives its maps (core.world_regions; the engine's tools/world_tree.py decides).

    regions show WORLD                       the tree with its maps
    regions explain WORLD [MAP]              every map's (or one map's) resolved rules and where each comes from
    regions rules WORLD KIND NAME            one level's rules: its own and those it inherits
    regions add WORLD KIND NAME [--in P]     a new world, region (--in its world) or subregion (--in its region)
    regions rename WORLD KIND NAME NEW
    regions remove WORLD KIND NAME           a level that holds no map
    regions move WORLD MAP SUBREGION         a map into another subregion
    regions set WORLD KIND NAME RULE VALUE   a rule (VALUE is JSON: true, 2, "cave", ["dark"], {"replace": []})
    regions clear WORLD KIND NAME RULE
    regions label WORLD KIND NAME [TEXT]     the name a player sees (no TEXT: none)
    regions from-groups WORLD [--name N]     the tree built from the world's map groups

Advanced configuration (settings most games never need):

    regions advanced WORLD [--duplicate-display-names on|off]
                                             show, or let shown names (labels, location names) repeat
    regions map-set WORLD MAP RULE VALUE     a map's own flight_menu, transition or fade_rules (VALUE is JSON)
    regions map-clear WORLD MAP RULE
"""
from __future__ import annotations

import argparse
import json
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from ..core import world_regions
from ..core.world import Project
from .main import CommandError

if TYPE_CHECKING:
   from ..core.document import Document

## Indent of one tree level in `regions show`.
INDENT = "  "
## The words an on / off option takes.
SWITCH = ("on", "off")


def register(sub: argparse._SubParsersAction) -> None:
   """!Adds the command group.
   @param sub  argparse subparsers
   @return None
   """
   p = sub.add_parser("regions", help="worlds, regions and subregions of a world and the rules they give their maps")
   s = p.add_subparsers(dest="regions_command", metavar="ACTION")
   s.required = True
   q = s.add_parser("show", help="the tree with its maps")
   q.add_argument("world")
   q.set_defaults(run=cmd_show)
   q = s.add_parser("explain", help="the resolved rules of every map (or one) and where each value comes from")
   q.add_argument("world")
   q.add_argument("map", nargs="?")
   q.set_defaults(run=cmd_explain)
   q = s.add_parser("rules", help="one level's rules: its own and the ones it inherits")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.set_defaults(run=cmd_rules)
   q = s.add_parser("add", help="add a world, a region (--in its world) or a subregion (--in its region)")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.add_argument("--in", dest="parent", metavar="PARENT", help="the world of a region, the region of a subregion")
   q.set_defaults(run=cmd_add)
   q = s.add_parser("rename", help="rename a level")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.add_argument("new")
   q.set_defaults(run=cmd_rename)
   q = s.add_parser("remove", help="remove a level that holds no map")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.set_defaults(run=cmd_remove)
   q = s.add_parser("move", help="put a map into a subregion")
   q.add_argument("world")
   q.add_argument("map")
   q.add_argument("subregion")
   q.set_defaults(run=cmd_move)
   q = s.add_parser("set", help="set a level's rule (VALUE is JSON)")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.add_argument("rule")
   q.add_argument("value")
   q.set_defaults(run=cmd_set)
   q = s.add_parser("clear", help="clear a level's rule")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.add_argument("rule")
   q.set_defaults(run=cmd_clear)
   q = s.add_parser("label", help="set (or clear) the name a player sees of a level")
   q.add_argument("world")
   q.add_argument("kind", choices=world_regions.KINDS)
   q.add_argument("name")
   q.add_argument("text", nargs="?", help="the label (left out: the level has none)")
   q.set_defaults(run=cmd_label)
   q = s.add_parser("advanced", help="the world's advanced configuration: show it, or change a setting")
   q.add_argument("world")
   q.add_argument("--duplicate-display-names", choices=SWITCH, dest="duplicates",
                  help="let two locations, or two levels of a kind, show the same name")
   q.set_defaults(run=cmd_advanced)
   q = s.add_parser("map-set", help="advanced: a map's own flight_menu, transition or fade_rules (VALUE is JSON)")
   q.add_argument("world")
   q.add_argument("map")
   q.add_argument("rule")
   q.add_argument("value")
   q.set_defaults(run=cmd_map_set)
   q = s.add_parser("map-clear", help="advanced: clear a map's own flight_menu, transition or fade_rules")
   q.add_argument("world")
   q.add_argument("map")
   q.add_argument("rule")
   q.set_defaults(run=cmd_map_clear)
   q = s.add_parser("from-groups", help="build the tree from the world's map groups")
   q.add_argument("world")
   q.add_argument("--name", help="the world's name (default: the manifest's id)")
   q.set_defaults(run=cmd_from_groups)


def _edit(args: argparse.Namespace, label: str, fn: Callable[[Project, Document], Any]) -> None:
   """!Runs a change on the world, checks it with the engine and saves.
   @param args   parsed arguments (args.world)
   @param label  undo label
   @param fn     fn(project, world document)
   @return None
   """
   p = Project.open(args.world)
   try:
      with p.world.edit(label):
         fn(p, p.world)
   except ValueError as e:
      raise CommandError(str(e))
   error = p.validate()
   if error:
      raise CommandError(error)
   p.save_all()


def cmd_show(args: argparse.Namespace) -> None:
   """!regions show. @param args  parsed arguments
   @return None
   """
   p = Project.open(args.world)
   if not world_regions.has_tree(p.world.data):
      print("no worlds tree (`regions from-groups` builds one from the map groups, `regions add` starts one)")
      return

   def show(nodes: list[tuple[Any, ...]], depth: int) -> None:
      """!Prints tree nodes: levels with their kind, maps by name."""
      for n in nodes:
         if n[0] == "map":
            print(INDENT * depth + n[1])
         else:
            level = world_regions.find(p.world.data, n[0], n[1]) or {}
            label = world_regions.label_of(level)
            print(INDENT * depth + f"{n[0]} {n[1]}" + (f" ({label!r})" if label else ""))
            show(n[world_regions.NODE_CHILDREN], depth + 1)
   show(world_regions.map_tree(p.world.data, p.map_names()), 0)


def _rows(rows: list[tuple[str, str, Any, str]]) -> None:
   """!Prints rule rows: group.rule = value (source); a rule nothing gives is left out.
   @param rows  (group, rule, value or None, source)
   @return None
   """
   for group, key, value, src in rows:
      if value is None:
         continue
      print(f"  {group}.{key} = {world_regions.shown_value(key, value)}   ({src})")


def cmd_explain(args: argparse.Namespace) -> None:
   """!regions explain. @param args  parsed arguments
   @return None
   """
   p = Project.open(args.world)
   if args.map is not None and args.map not in p.map_names():
      raise CommandError(f"the world has no map {args.map!r}")
   try:
      info = world_regions.explain(p)
   except ValueError as e:
      raise CommandError(str(e))
   if info["tree"] is None:
      raise CommandError("the world has no worlds tree")
   for name in p.map_names():
      if args.map is not None and name != args.map:
         continue
      m = info["maps"][name]
      print(f"{name}: {m['world']} / {m['region']} / {m['subregion']}")
      _rows(world_regions.map_rows(p, name))


def cmd_rules(args: argparse.Namespace) -> None:
   """!regions rules. @param args  parsed arguments
   @return None
   """
   p = Project.open(args.world)
   try:
      rows = world_regions.level_rows(p.world.data, args.kind, args.name)
   except ValueError as e:
      raise CommandError(str(e))
   print(f"{args.kind} {args.name}:")
   for group, key, value, src in rows:
      if value is not None:
         print(f"  {group}.{key} = {json.dumps(value)}   ({src})")


def cmd_add(args: argparse.Namespace) -> None:
   """!regions add. @param args  parsed arguments
   @return None
   """
   if args.kind != "world" and not args.parent:
      raise CommandError(f"a {args.kind} needs --in (its {world_regions.PARENT[args.kind]})")
   p = Project.open(args.world)
   try:
      with p.world.edit(f"Add {args.kind}"):
         world_regions.add_level(p.world, args.kind, args.name, args.parent)
   except ValueError as e:
      raise CommandError(str(e))
   # a new level holds no map yet, so the world may not compile until one moves in: saved without the check
   p.save_all()
   print(f"added {args.kind} {args.name}")


def cmd_rename(args: argparse.Namespace) -> None:
   """!regions rename. @param args  parsed arguments
   @return None
   """
   _edit(args, f"Rename {args.kind}", lambda p, w: world_regions.rename_level(w, args.kind, args.name, args.new))


def cmd_remove(args: argparse.Namespace) -> None:
   """!regions remove. @param args  parsed arguments
   @return None
   """
   _edit(args, f"Remove {args.kind}", lambda p, w: world_regions.remove_level(w, args.kind, args.name))


def cmd_move(args: argparse.Namespace) -> None:
   """!regions move. @param args  parsed arguments
   @return None
   """
   _edit(args, "Move map", lambda p, w: world_regions.move_map(w, args.map, args.subregion))


def cmd_set(args: argparse.Namespace) -> None:
   """!regions set. @param args  parsed arguments
   @return None
   """
   value = _value(args.value)
   _edit(args, "Set rule", lambda p, w: world_regions.set_rule(w, args.kind, args.name, args.rule, value))


def cmd_clear(args: argparse.Namespace) -> None:
   """!regions clear. @param args  parsed arguments
   @return None
   """
   _edit(args, "Clear rule", lambda p, w: world_regions.set_rule(w, args.kind, args.name, args.rule, None))


def _value(text: str) -> Any:
   """!A rule's value from the command line.
   @param text  JSON, or a bare word (a name)
   @return the value
   """
   try:
      return json.loads(text)
   except json.JSONDecodeError:
      return text   # a bare word is a name: "cave", fade


def cmd_label(args: argparse.Namespace) -> None:
   """!regions label. @param args  parsed arguments
   @return None
   """
   _edit(args, "Set label", lambda p, w: world_regions.set_label(w, args.kind, args.name, args.text))


def cmd_advanced(args: argparse.Namespace) -> None:
   """!regions advanced. @param args  parsed arguments
   @return None
   """
   if args.duplicates is not None:
      on = args.duplicates == SWITCH[0]
      _edit(args, "Advanced configuration", lambda p, w: world_regions.set_duplicates_allowed(w, on))
   p = Project.open(args.world)
   state = SWITCH[0] if world_regions.duplicates_allowed(p.world.data) else SWITCH[1]
   print(f"{world_regions.DUPLICATES_KEY}: {state}")


def _edit_map(args: argparse.Namespace, value: Any) -> None:
   """!Sets or clears a map's own advanced rule, checks the world with the engine and saves.
   @param args   parsed arguments (world, map, rule)
   @param value  the value, or None to clear
   @return None
   """
   p = Project.open(args.world)
   if args.map not in p.map_names():
      raise CommandError(f"the world has no map {args.map!r}")
   doc = p.map(args.map)
   try:
      with doc.edit("Set map rule" if value is not None else "Clear map rule"):
         world_regions.set_map_rule(doc, args.rule, value)
   except ValueError as e:
      raise CommandError(str(e))
   error = p.validate()
   if error:
      raise CommandError(error)
   p.save_all()


def cmd_map_set(args: argparse.Namespace) -> None:
   """!regions map-set. @param args  parsed arguments
   @return None
   """
   _edit_map(args, _value(args.value))


def cmd_map_clear(args: argparse.Namespace) -> None:
   """!regions map-clear. @param args  parsed arguments
   @return None
   """
   _edit_map(args, None)


def cmd_from_groups(args: argparse.Namespace) -> None:
   """!regions from-groups. @param args  parsed arguments
   @return None
   """
   _edit(args, "Worlds tree from map groups", lambda p, w: world_regions.from_map_groups(w, args.name))
   print(f"built the worlds tree of {args.world}")
