"""!Worlds, regions and subregions: the world manifest's "worlds" tree (capsule.world/1; the engine's
tools/world_tree.py is the authority: its PROPERTIES, GROUPS and checks) and the rules each level gives its maps.

A level is addressed by its kind ("world", "region", "subregion") and its name (unique per kind in the tree).
Every map of a world with a tree is in exactly one subregion; edits here keep that true: a new map goes into a
subregion given, a level is removed only when no map is left in it, a map moves from one subregion to another.
explain() asks the engine for every map's resolved values and where each comes from; level_rows() lists one
level's rules the same way (its own, or inherited from the levels above).

Functions that change a Document must be called inside doc.edit().
"""
from __future__ import annotations

import json
import re
from collections.abc import Sequence
from pathlib import Path
from typing import TYPE_CHECKING, Any

from . import engine

if TYPE_CHECKING:
   from .document import Document
   from .world import Project

## A parsed JSON object (the world manifest, a level).
JsonDict = dict[str, Any]
## The world manifest key of the tree.
TREE_KEY = "worlds"
## A level's key of the name a player sees (the engine's world_tree "label").
LABEL_KEY = "label"
## The world manifest key of the advanced configuration (the engine's display_names.ADVANCED_KEY).
ADVANCED_KEY = "advanced"
## The advanced setting letting shown names repeat (the engine's display_names.DUPLICATES_KEY).
DUPLICATES_KEY = "duplicate_display_names"
## The kinds of level, from the top.
KINDS = ("world", "region", "subregion")
## The list key of each kind's children ("maps" for a subregion).
CHILDREN = {"world": "regions", "region": "subregions", "subregion": "maps"}
## The kind above each kind.
PARENT = {"region": "world", "subregion": "region"}
## A level's name: a letter, then letters, digits or underscores (the engine's world_tree.NAME).
NAME = re.compile(r"[A-Za-z][A-Za-z0-9_]*\Z")
## What a map's own value is called as a source (world_tree.MAP_SOURCE).
MAP_SOURCE = "map"
## The name the converted tree gives maps no group lists.
UNGROUPED = "other"
## A node of map_tree(): ("world" | "region" | "subregion", name, children) or ("map", name).
TreeNode = tuple[Any, ...]
## Index of a level node's children in a map_tree() node.
NODE_CHILDREN = 2
## The first number _unique() adds to a name in use ("park_2").
FIRST_SUFFIX = 2


def tree_of(data: JsonDict) -> list[JsonDict]:
   """!The worlds (the manifest's own objects).
   @param data  world manifest
   @return the list (empty without a tree)
   """
   raw = data.get(TREE_KEY)
   return raw if isinstance(raw, list) else []


def has_tree(data: JsonDict) -> bool:
   """!Whether the world has a worlds tree.
   @param data  world manifest
   @return True when "worlds" is there
   """
   return bool(tree_of(data))


def levels(data: JsonDict, kind: str) -> list[tuple[JsonDict, JsonDict | None]]:
   """!Every level of one kind with its parent, in tree order.
   @param data  world manifest
   @param kind  "world", "region" or "subregion"
   @return [(level, parent level or None)]
   """
   worlds = [(w, None) for w in tree_of(data) if isinstance(w, dict)]
   if kind == "world":
      return worlds
   regions = [(r, w) for w, _ in worlds for r in w.get("regions", []) if isinstance(r, dict)]
   if kind == "region":
      return regions
   return [(s, r) for r, _ in regions for s in r.get("subregions", []) if isinstance(s, dict)]


def find(data: JsonDict, kind: str, name: str) -> JsonDict | None:
   """!A level by kind and name.
   @param data  world manifest
   @param kind  its kind
   @param name  its name
   @return the level object, or None
   """
   return next((lv for lv, _ in levels(data, kind) if lv.get("name") == name), None)


def parent_of(data: JsonDict, kind: str, name: str) -> JsonDict | None:
   """!The level above a level.
   @param data  world manifest
   @param kind  its kind ("region" or "subregion")
   @param name  its name
   @return the parent object, or None
   """
   return next((p for lv, p in levels(data, kind) if lv.get("name") == name), None)


def subregion_of(data: JsonDict, map_name: str) -> str | None:
   """!The subregion a map is in.
   @param data      world manifest
   @param map_name  the map
   @return the subregion's name, or None
   """
   return next((s.get("name") for s, _ in levels(data, "subregion") if map_name in s.get("maps", [])), None)


def chain(data: JsonDict, map_name: str) -> tuple[str | None, str | None, str | None]:
   """!A map's world, region and subregion.
   @param data      world manifest
   @param map_name  the map
   @return (world, region, subregion) names, None where it is in none
   """
   for s, r in levels(data, "subregion"):
      if map_name in s.get("maps", []):
         w = parent_of(data, "region", r.get("name"))
         return (w.get("name") if w else None, r.get("name"), s.get("name"))
   return None, None, None


def _check_new_name(data: JsonDict, kind: str, name: Any, ignore: JsonDict | None = None) -> str:
   """!A new level name, checked: an identifier no other level of its kind has.
   @param data    world manifest
   @param kind    the kind
   @param name    the wanted name
   @param ignore  the level being renamed, or None
   @return the name
   """
   if not isinstance(name, str) or not NAME.match(name):
      raise ValueError(f"a {kind} name is letters, digits and underscores, starting with a letter: {name!r}")
   if any(lv.get("name") == name for lv, _ in levels(data, kind) if lv is not ignore):
      raise ValueError(f"there is already a {kind} named {name!r}")
   return name


def add_level(doc: Document, kind: str, name: str, parent: str | None = None) -> JsonDict:
   """!Adds an empty level (a region needs its world, a subregion its region).
   @param doc     world Document
   @param kind    the kind
   @param name    its name
   @param parent  the parent level's name (None for a world)
   @return the new level object
   """
   if kind not in KINDS:
      raise ValueError(f"the kinds of level are {', '.join(KINDS)}")
   _check_new_name(doc.data, kind, name)
   level: JsonDict = {"name": name}
   if kind == "world":
      doc.data.setdefault(TREE_KEY, []).append(level)
      return level
   above = find(doc.data, PARENT[kind], parent or "")
   if above is None:
      raise ValueError(f"no {PARENT[kind]} {parent!r} to put the {kind} in")
   above.setdefault(CHILDREN[PARENT[kind]], []).append(level)
   return level


def rename_level(doc: Document, kind: str, name: str, new: str) -> None:
   """!Renames a level.
   @param doc   world Document
   @param kind  its kind
   @param name  its name
   @param new   the new name
   @return None
   """
   level = find(doc.data, kind, name)
   if level is None:
      raise ValueError(f"no {kind} {name!r}")
   level["name"] = _check_new_name(doc.data, kind, new, ignore=level)


def _maps_under(level: JsonDict, kind: str) -> list[str]:
   """!The maps in a level and the levels under it.
   @param level  the level object
   @param kind   its kind
   @return map names
   """
   if kind == "subregion":
      return [m for m in level.get("maps", []) if isinstance(m, str)]
   child = KINDS[KINDS.index(kind) + 1]
   return [m for c in level.get(CHILDREN[kind], []) if isinstance(c, dict) for m in _maps_under(c, child)]


def remove_level(doc: Document, kind: str, name: str) -> None:
   """!Removes a level that holds no map (a map is always in a subregion: move them out first); the last world
   removed takes the tree with it.
   @param doc   world Document
   @param kind  its kind
   @param name  its name
   @return None
   """
   level = find(doc.data, kind, name)
   if level is None:
      raise ValueError(f"no {kind} {name!r}")
   held = _maps_under(level, kind)
   if held:
      raise ValueError(f"{kind} {name!r} still holds {', '.join(held)}: move them to another subregion first")
   if kind == "world":
      doc.data[TREE_KEY].remove(level)
   else:
      parent_of(doc.data, kind, name)[CHILDREN[PARENT[kind]]].remove(level)
   if not doc.data.get(TREE_KEY):
      doc.data.pop(TREE_KEY, None)


def move_map(doc: Document, map_name: str, subregion: str, index: int | None = None) -> None:
   """!Puts a map into a subregion (out of the one it was in).
   @param doc        world Document
   @param map_name   the map
   @param subregion  the subregion's name
   @param index      its position among the subregion's maps, or None for the end
   @return None
   """
   if map_name not in (doc.data.get("maps") or {}):
      raise ValueError(f"the world has no map {map_name!r}")
   target = find(doc.data, "subregion", subregion)
   if target is None:
      raise ValueError(f"no subregion {subregion!r}")
   for s, _ in levels(doc.data, "subregion"):
      if map_name in s.get("maps", []):
         s["maps"].remove(map_name)
   ms = target.setdefault("maps", [])
   ms.insert(len(ms) if index is None else max(0, min(index, len(ms))), map_name)


def drop_map(doc: Document, map_name: str) -> None:
   """!Takes a map out of the tree (the world removes or renames it).
   @param doc       world Document
   @param map_name  the map
   @return None
   """
   for s, _ in levels(doc.data, "subregion"):
      if map_name in s.get("maps", []):
         s["maps"].remove(map_name)


def rename_map(data: JsonDict, old: str, new: str) -> None:
   """!Follows a map's rename in the tree.
   @param data  world manifest
   @param old   its old name
   @param new   its new name
   @return None
   """
   for s, _ in levels(data, "subregion"):
      ms = s.get("maps", [])
      if old in ms:
         ms[ms.index(old)] = new


def properties() -> dict[str, Any]:
   """!The rules a level may set (the engine's world_tree.PROPERTIES: group, how it combines, the map key).
   @return {rule: Property}
   """
   return engine.tool("world_tree").PROPERTIES


def groups() -> tuple[str, ...]:
   """!The rules groups, in order.
   @return the engine's world_tree.GROUPS
   """
   return engine.tool("world_tree").GROUPS


def rule_of(level: JsonDict, key: str) -> Any:
   """!A level's own value of one rule.
   @param level  the level object
   @param key    the rule
   @return its value, or None
   """
   prop = properties().get(key)
   rules = level.get("rules") if isinstance(level.get("rules"), dict) else {}
   group = rules.get(prop.group) if prop is not None and isinstance(rules.get(prop.group), dict) else {}
   return group.get(key)


def set_rule(doc: Document, kind: str, name: str, key: str, value: Any) -> None:
   """!Sets one rule of a level (None clears it); the engine's checks run on the next validate.
   @param doc    world Document
   @param kind   the level's kind
   @param name   its name
   @param key    the rule
   @param value  its value (JSON), or None to clear it
   @return None
   """
   level = find(doc.data, kind, name)
   if level is None:
      raise ValueError(f"no {kind} {name!r}")
   prop = properties().get(key)
   if prop is None:
      raise ValueError(f"unknown rule {key!r} (the rules: {', '.join(properties())})")
   rules = level.setdefault("rules", {})
   group = rules.setdefault(prop.group, {})
   if value is None:
      group.pop(key, None)
      if not group:
         rules.pop(prop.group)
      if not rules:
         level.pop("rules")
      return
   group[key] = value


def label_of(level: JsonDict) -> str | None:
   """!A level's label (the name a player sees).
   @param level  the level object
   @return the label, or None
   """
   label = level.get(LABEL_KEY)
   return label if isinstance(label, str) else None


def set_label(doc: Document, kind: str, name: str, label: str | None) -> None:
   """!Sets a level's label (None or blank clears it); a label repeated within its kind is refused on validate
   unless the world allows repeated shown names (set_duplicates_allowed()).
   @param doc    world Document
   @param kind   the level's kind
   @param name   its name
   @param label  the name a player sees, or None
   @return None
   """
   level = find(doc.data, kind, name)
   if level is None:
      raise ValueError(f"no {kind} {name!r}")
   if label is None or not label.strip():
      level.pop(LABEL_KEY, None)
      return
   level[LABEL_KEY] = label


def advanced_of(data: JsonDict) -> JsonDict:
   """!The world's advanced configuration (the manifest's object, or an empty one).
   @param data  world manifest
   @return {setting: value}
   """
   raw = data.get(ADVANCED_KEY)
   return raw if isinstance(raw, dict) else {}


def duplicates_allowed(data: JsonDict) -> bool:
   """!Whether the world lets shown names (locations' names, levels' labels) repeat.
   @param data  world manifest
   @return the advanced configuration's duplicate_display_names
   """
   return advanced_of(data).get(DUPLICATES_KEY) is True


def set_duplicates_allowed(doc: Document, on: bool) -> None:
   """!Lets shown names repeat, or not (off drops the setting, and an emptied advanced configuration goes too).
   @param doc  world Document
   @param on   True to allow repeats
   @return None
   """
   if on:
      doc.data.setdefault(ADVANCED_KEY, {})[DUPLICATES_KEY] = True
      return
   advanced = doc.data.get(ADVANCED_KEY)
   if isinstance(advanced, dict):
      advanced.pop(DUPLICATES_KEY, None)
      if not advanced:
         doc.data.pop(ADVANCED_KEY)


def advanced_map_rules() -> list[str]:
   """!The rules a map may give itself only as advanced configuration (the engine's Property.advanced:
   flight_menu, transition, fade_rules).
   @return rule names, in the rules' order
   """
   return [key for key, prop in properties().items() if getattr(prop, "advanced", False)]


def map_rule_of(map_data: JsonDict, key: str) -> Any:
   """!A map's own value of a rule.
   @param map_data  the map manifest
   @param key       the rule
   @return its value, or None
   """
   prop = properties().get(key)
   return map_data.get(prop.map_key) if prop is not None and prop.map_key else None


def set_map_rule(map_doc: Document, key: str, value: Any) -> None:
   """!Sets (None: clears) a map's own value of an advanced rule (advanced_map_rules()); the engine's checks run on
   the next validate (a world without a tree refuses these keys).
   @param map_doc  the map's Document
   @param key      the rule
   @param value    its value (JSON), or None to clear it
   @return None
   """
   if key not in advanced_map_rules():
      raise ValueError(f"a map gives itself {key!r} on its own tabs; the advanced rules here are "
                       f"{', '.join(advanced_map_rules())}")
   map_key = properties()[key].map_key
   if value is None:
      map_doc.data.pop(map_key, None)
   else:
      map_doc.data[map_key] = value


def _named_in(value: Any, key: str, name: str) -> bool:
   """!Whether a rule's value names a name.
   @param value  the value
   @param key    the rule
   @param name   the name (a tag, a map kind, a location)
   @return True when it does
   """
   if key == "fade_rules":
      return isinstance(value, list) and any(isinstance(r, dict) and name in (r.get("from"), r.get("to"))
                                             for r in value)
   items = value.get("replace") if isinstance(value, dict) else value
   return name in items if isinstance(items, list) else value == name


def rule_users(data: JsonDict, keys: Sequence[str], name: str) -> list[str]:
   """!The levels whose rules name a name (a tag, a map kind or a location: refused removals list them).
   @param data  world manifest
   @param keys  the rules that may name it ("tags"; "kind", "fade_rules"; "location")
   @param name  the name
   @return "kind 'name' rule" strings
   """
   return [f"{kind} {lv.get('name')!r} {key}" for kind in KINDS for lv, _ in levels(data, kind) for key in keys
           if rule_of(lv, key) is not None and _named_in(rule_of(lv, key), key, name)]


def rename_in_rules(data: JsonDict, keys: Sequence[str], old: str, new: str) -> int:
   """!Follows a renamed tag, map kind or location into the levels' rules (call inside the world's edit()).
   @param data  world manifest
   @param keys  the rules that may name it
   @param old   the old name
   @param new   the new name
   @return the rules changed
   """
   changed = 0
   for kind in KINDS:
      for lv, _ in levels(data, kind):
         for key in keys:
            value = rule_of(lv, key)
            if value is None or not _named_in(value, key, old):
               continue
            changed += 1
            group = lv["rules"][properties()[key].group]
            if key == "fade_rules":
               for r in value:
                  for side in ("from", "to"):
                     if isinstance(r, dict) and r.get(side) == old:
                        r[side] = new
            elif isinstance(value, (list, dict)):
               items = value["replace"] if isinstance(value, dict) else value
               items[items.index(old)] = new
            else:
               group[key] = new
   return changed


def map_tree(data: JsonDict, map_names: Sequence[str]) -> list[TreeNode]:
   """!The world's maps by the tree, for map lists: worlds, their regions, their subregions, their maps; maps in no
   subregion after them.
   @param data       world manifest
   @param map_names  the world's map names, in order
   @return nodes
   """
   listed: set[str] = set()

   def subs(region: JsonDict) -> list[TreeNode]:
      """!A region's subregion nodes."""
      out = []
      for s in region.get("subregions", []):
         if not isinstance(s, dict):
            continue
         ms = [m for m in s.get("maps", []) if m in map_names and m not in listed]
         listed.update(ms)
         out.append(("subregion", s.get("name"), [("map", m) for m in ms]))
      return out

   out = [("world", w.get("name"), [("region", r.get("name"), subs(r)) for r in w.get("regions", [])
                                    if isinstance(r, dict)]) for w, _ in levels(data, "world")]
   out += [("map", m) for m in map_names if m not in listed]
   return out


def _unique(name: str, taken: set[str]) -> str:
   """!A level name made from any text: an identifier, with a number when taken.
   @param name   the text (a group's name)
   @param taken  names in use (the result is added)
   @return the name
   """
   base = re.sub(r"[^A-Za-z0-9_]", "_", name.strip()) or "level"
   if not base[0].isalpha():
      base = "level_" + base
   out, n = base, FIRST_SUFFIX
   while out in taken:
      out = f"{base}_{n}"
      n += 1
   taken.add(out)
   return out


def from_map_groups(doc: Document, world_name: str | None = None) -> JsonDict:
   """!Builds the worlds tree from the map groups: one world; each top-level group a region, its own maps a
   subregion of the group's name and each of its subgroups (with everything under it) a subregion; maps in no group
   go to a region and subregion "other". The map groups stay (editors still show them as folders).
   @param doc         world Document
   @param world_name  the world's name (default: the manifest's id, else "world")
   @return the new world object
   """
   if has_tree(doc.data):
      raise ValueError("the world has a worlds tree already")
   from . import mapgroups
   names = list(doc.data.get("maps") or {})
   if not names:
      raise ValueError("the world has no maps to place")
   taken = {"region": set(), "subregion": set()}
   world = {"name": _unique(world_name or str(doc.data.get("id") or "world"), set()), "regions": []}
   placed: set[str] = set()

   def maps_in(group: JsonDict) -> list[str]:
      """!A group's maps and its subgroups', depth first, each once."""
      out = [m for m in group.get("maps", []) if m in names and m not in placed]
      placed.update(out)
      for g in group.get("groups", []):
         out += maps_in(g)
      return out

   for group in mapgroups.groups_of(doc.data):
      region = {"name": _unique(str(group.get("name")), taken["region"]), "subregions": []}
      own = [m for m in group.get("maps", []) if m in names and m not in placed]
      placed.update(own)
      if own:
         region["subregions"].append({"name": _unique(str(group.get("name")), taken["subregion"]), "maps": own})
      for sub in group.get("groups", []):
         ms = maps_in(sub)
         region["subregions"].append({"name": _unique(str(sub.get("name")), taken["subregion"]), "maps": ms})
      if region["subregions"]:
         world["regions"].append(region)
   rest = [m for m in names if m not in placed]
   if rest or not world["regions"]:
      world["regions"].append({"name": _unique(UNGROUPED, taken["region"]),
                               "subregions": [{"name": _unique(UNGROUPED, taken["subregion"]), "maps": rest}]})
   doc.data[TREE_KEY] = [world]
   return world


def explain(project: Project) -> JsonDict:
   """!Every map's place and resolved rules with their sources, unsaved documents included (the engine's
   world_tree.explain()).
   @param project  the world's Project
   @return {"tree": the engine's Tree or None, "maps": {map: {"world", "region", "subregion", "rules": {rule:
           (value, source)}}}}
   @throws ValueError with the engine's message when the tree is not valid
   """
   wt = engine.tool("world_tree")
   mc = engine.tool("map_compiler")
   sources, _images = project._sources()
   try:
      return wt.explain(project.world.path, sources)
   except (wt.TreeError, mc.ManifestError) as e:
      raise ValueError(str(e)) from None


def shown_value(key: str, value: Any) -> str:
   """!A resolved value as the studio shows it.
   @param key    the rule
   @param value  its value (fade_rules: [(rule, source)])
   @return text
   """
   if key == "fade_rules":
      return ", ".join(r["text"] + (" (white out)" if r["white_out"] else "") + (" (white in)" if r["white_in"] else "")
                       for r, _s in value)
   return json.dumps(value)


def level_rows(data: JsonDict, kind: str, name: str) -> list[tuple[str, str, Any, str]]:
   """!One level's rules as it sees them: its own, else the nearest value of the levels above (SET / LIST rules
   joined world first, as the engine resolves a map's).
   @param data  world manifest
   @param kind  the level's kind
   @param name  its name
   @return [(group, rule, value or None, source: "here", a level's "kind 'name'", or "")], in the rules' order
   """
   level = find(data, kind, name)
   if level is None:
      raise ValueError(f"no {kind} {name!r}")
   path = [level]
   at_kind, at_name = kind, name
   while at_kind in PARENT:
      above = parent_of(data, at_kind, at_name)
      at_kind = PARENT[at_kind]
      at_name = above.get("name")
      path.append(above)
   kinds = list(reversed(KINDS[:KINDS.index(kind) + 1]))
   rows = []
   for key, prop in properties().items():
      found = [(rule_of(lv, key), "here" if k == kind else f"{k} {lv.get('name')!r}")
               for lv, k in zip(path, kinds) if rule_of(lv, key) is not None]
      if not found:
         rows.append((prop.group, key, None, ""))
      elif prop.combine in ("set", "list"):
         names: list[Any] = []
         for value, _src in reversed(found):
            items = value.get("replace", []) if isinstance(value, dict) else value
            if isinstance(value, dict):
               names = []
            names += [n for n in items if n not in names]
         rows.append((prop.group, key, names, ", ".join(src for _v, src in reversed(found))))
      else:
         rows.append((prop.group, key, found[0][0], found[0][1]))
   return rows


def map_rows(project: Project, map_name: str) -> list[tuple[str, str, Any, str]]:
   """!One map's resolved rules with their sources (explain()).
   @param project   the world's Project
   @param map_name  the map
   @return [(group, rule, value or None, source: "map", a level's "kind 'name'", or "")], in the rules' order
   """
   info = explain(project)["maps"].get(map_name)
   resolved = info["rules"] if info else {}
   return [(prop.group, key) + (resolved[key] if key in resolved else (None, "")) for key, prop in properties().items()]


def resolved_map_data(project: Project, map_name: str, data: JsonDict) -> JsonDict:
   """!A map manifest as the engine's compilers read it in this world (the tree's values filled in); the manifest
   itself without a tree.
   @param project   the world's Project
   @param map_name  the map
   @param data      its manifest (unsaved edits included)
   @return the manifest to compile
   """
   w = project.world.data
   if not has_tree(w):
      return data
   wt = engine.tool("world_tree")
   m = dict(data)
   try:
      tree = wt.load_tree(w, project.map_names())
      mods = wt.map_modules(m, f"map {map_name!r}")
   except wt.TreeError:
      return data   # the whole world's validate reports it
   if tree is None or map_name not in tree.subregion_of:
      return data
   if mods is not None:
      m["rule_modules"] = mods
   path = Path(project.map_path(map_name)).resolve()
   try:   # the map's own advanced values are checked here; a bad one is the whole world's validate's to report
      return wt.resolved_map(tree, map_name, m, path, Path(project.world.path).resolve())
   except wt.TreeError:
      return data
