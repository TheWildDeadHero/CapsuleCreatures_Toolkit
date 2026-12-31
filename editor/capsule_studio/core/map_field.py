"""!The world's and the maps' field action parts (engine F2, D-27 section 3): what field actions target and the
mechanisms their scripts use.

    world.json  "object_kinds": ["bush"], "map_tags": ["dark"],
                "flight_points": [{"name": "park", "label": "Showcase Park", "map": "showcase", "x": 5, "y": 8,
                                   "facing": "down"}]
                "map_kinds": ["town", "cave"],
                "fade_rules": [{"from": "town", "to": "cave", "out": "white", "in": "white"}]
    map.json    "darkness": 3, "tags": ["dark"], "escape_point": true, "kind": "town"
    objects     {"name": "bush", ..., "kind": "bush"}   (core.objects: the "kind" field)

Object kinds and map tags are the names a battle structure's field_actions target (core.structure.field_actions);
a map's darkness is how dark it is on entering (0 lit to the world's darkest level; scripts' `darkness N;` change it
until the next map, kept across a save), what each level looks like is the world's "darkness_levels" (C8: the lit
box's half size and the brightness outside it; the engine's defaults while it states none), its
tags make menu actions available on it, and escape_point marks it outdoors (a warp from it to a map without
records the escape point scripts' `escape;` returns to). D-36 §3.2 F2: a map's kind is one of the world's map
kinds, and the world's fade rules pick a warp's colours by the kinds of the maps it leaves and enters (the first
that matches; an omitted side matches any kind; black without one). Flight points are the places a flight menu
lists once a script recorded them. Every limit and check is the engine's map compiler (object_kinds(), map_tags(),
compile_flight_points(), map_field_rules(), map_kinds(), map_kind(), fade_rules(), MAX_DARKNESS, MAX_MAP_TAGS,
MAX_OBJECT_KINDS, MAX_FLIGHT_POINTS, MAX_MAP_KINDS, MAX_FADE_RULES, FADE_COLORS, DIRECTIONS).

Each helper is one change: call it inside one edit() of the world (or map) Document. A rename of a kind or tag
follows the maps of the world (their objects' kinds, their tags) and, when the world is saved, the game's battle
field actions targeting it (C8: follow_saved_renames()); a removal is refused while a map or a field action uses
it; an edit the engine refuses is refused with its message.
"""
from __future__ import annotations

import copy
from collections.abc import Callable
from typing import TYPE_CHECKING, Any

from . import engine, manifest_io
from .document import Document, DocumentError

if TYPE_CHECKING:
   from .world import Project

## A parsed JSON object.
JsonDict = dict[str, Any]

## The world's object kinds.
KINDS_KEY = "object_kinds"
## The world's map tags.
TAGS_KEY = "map_tags"
## The world's flight points.
FLIGHTS_KEY = "flight_points"
## A map's darkness level.
DARKNESS_KEY = "darkness"
## C8: the world's darkness levels ([{"lit", "brightness"}]; map_compiler darkness_levels()).
LEVELS_KEY = "darkness_levels"
## A darkness level's fields, in manifest order.
LEVEL_FIELDS = ("lit", "brightness")
## A map's tags.
MAP_TAGS_KEY = "tags"
## A map's escape point flag.
ESCAPE_KEY = "escape_point"
## An object's kind.
OBJECT_KIND_KEY = "kind"
## D-36 §3.2 F2: the world's map kinds (what the fade rules match a warp's maps by).
MAP_KINDS_KEY = "map_kinds"
## The worlds tree's rules naming each list's names (core.world_regions).
TREE_RULES = {TAGS_KEY: ("tags",), MAP_KINDS_KEY: ("kind", "fade_rules")}
## D-36 §3.2 F2: a map's kind (one of the world's map kinds; none when left out).
MAP_KIND_KEY = "kind"
## D-36 §3.2 F2: the world's fade rules ([{"from", "to", "out", "in"}]; the first that matches a warp wins).
RULES_KEY = "fade_rules"
## A fade rule's sides (a map kind each; left out: any kind).
RULE_SIDES = ("from", "to")
## A fade rule's colours (the fade out, the fade in; left out: black).
RULE_COLORS = ("out", "in")
## The battle field actions' target kind of each world list (battlec/field.py TARGET_KINDS).
TARGET_KINDS = {KINDS_KEY: "object", TAGS_KEY: "tag"}
## A flight point's fields, in manifest order.
FLIGHT_FIELDS = ("name", "label", "map", "x", "y", "facing")
## The facing a flight point lands with when it states none (the engine's default).
DEFAULT_FACING = "down"
## Where the map compiler's messages point.
WHERE = "map"


def _mc() -> Any:
   """!The engine's map compiler.
   @return module
   """
   return engine.tool("map_compiler")


def max_darkness() -> int:
   """!The most darkness levels a world may define (the engine's MAX_DARKNESS).
   @return it
   """
   return int(_mc().MAX_DARKNESS)


def max_lit() -> int:
   """!The widest lit box half size of a darkness level (the engine's MAX_LIT_HALF, pixels).
   @return it
   """
   return int(_mc().MAX_LIT_HALF)


def max_brightness() -> int:
   """!The darkest brightness of a darkness level (the engine's MAX_DARK_BRIGHTNESS).
   @return it
   """
   return int(_mc().MAX_DARK_BRIGHTNESS)


def darkness_levels(world: Document | None) -> list[JsonDict]:
   """!The world's darkness levels (C8: the world's data; the engine's defaults when it states none).
   @param world  world Document, or None
   @return [{"lit", "brightness"}] in level order (level n is entry n - 1); [] when they do not compile
   """
   if world is None:
      return []
   try:
      return _mc().darkness_levels(world.data)
   except Exception:   # the map compiler's ManifestError
      return []


def levels_default(world: Document) -> bool:
   """!Whether the world states no darkness levels (the engine's defaults apply).
   @param world  world Document
   @return True when it states none
   """
   return LEVELS_KEY not in world.data


def darkest(world: Document | None) -> int:
   """!The world's darkest level (a map's darkness and scripts' `darkness N;` go up to it).
   @param world  world Document, or None
   @return it (0: every map lit)
   """
   return len(darkness_levels(world))


def max_tags() -> int:
   """!The most map tags of a world (the engine's MAX_MAP_TAGS).
   @return it
   """
   return int(_mc().MAX_MAP_TAGS)


def max_kinds() -> int:
   """!The most object kinds of a world (the engine's MAX_OBJECT_KINDS).
   @return it
   """
   return int(_mc().MAX_OBJECT_KINDS)


def max_flight_points() -> int:
   """!The most flight points of a world (the engine's MAX_FLIGHT_POINTS).
   @return it
   """
   return int(_mc().MAX_FLIGHT_POINTS)


def max_flight_label() -> int:
   """!The longest flight point label (the engine's MAX_FLIGHT_LABEL, letters).
   @return it
   """
   return int(_mc().MAX_FLIGHT_LABEL)


def coord_range() -> tuple[int, int]:
   """!The cells a flight point may land on (the engine's MIN_COORD and MAX_COORD).
   @return (lowest, highest)
   """
   return int(_mc().MIN_COORD), int(_mc().MAX_COORD)


def directions() -> list[str]:
   """!The facings a flight point may land with (the engine's DIRECTIONS).
   @return names
   """
   return list(_mc().DIRECTIONS)


def object_kinds(world: Document) -> list[str]:
   """!The world's object kinds.
   @param world  world Document
   @return names ([] when it states none or they do not compile)
   """
   try:
      return _mc().object_kinds(world.data)
   except Exception:   # the map compiler's ManifestError
      return []


def map_tags(world: Document) -> list[str]:
   """!The world's map tags.
   @param world  world Document
   @return names ([] when it states none or they do not compile)
   """
   try:
      return _mc().map_tags(world.data)
   except Exception:   # the map compiler's ManifestError
      return []


def has_map_kinds() -> bool:
   """!Whether the engine in use has map kinds and fade rules (D-36 §3.2 F2a).
   @return True when its map compiler reads them
   """
   return hasattr(_mc(), "map_kinds")


def _need_kinds() -> None:
   """!Refuses an edit of the map kinds or the fade rules on an engine without them.
   @return None
   @throws DocumentError before D-36 §3.2 F2a
   """
   if not has_map_kinds():
      raise DocumentError("the engine in use has no map kinds or fade rules (D-36 §3.2 F2a)")


def max_map_kinds() -> int:
   """!The most map kinds of a world (the engine's MAX_MAP_KINDS).
   @return it
   """
   return int(_mc().MAX_MAP_KINDS)


def max_fade_rules() -> int:
   """!The most fade rules of a world (the engine's MAX_FADE_RULES).
   @return it
   """
   return int(_mc().MAX_FADE_RULES)


def fade_colors() -> list[str]:
   """!A fade rule's colours (the engine's FADE_COLORS; the first is the default).
   @return names
   """
   return list(_mc().FADE_COLORS)


def map_kinds(world: Document) -> list[str]:
   """!The world's map kinds.
   @param world  world Document
   @return names ([] when it states none or they do not compile)
   """
   if not has_map_kinds():
      return []
   try:
      return _mc().map_kinds(world.data)
   except Exception:   # the map compiler's ManifestError
      return []


def check(world: Document) -> str | None:
   """!What the engine's map compiler says about the world's F2 lists.
   @param world  world Document
   @return the message, or None when they compile
   """
   mc = _mc()
   try:
      mc.object_kinds(copy.deepcopy(world.data))
      mc.map_tags(copy.deepcopy(world.data))
      if has_map_kinds():
         mc.fade_rules(copy.deepcopy(world.data))
      mc.darkness_levels(copy.deepcopy(world.data))
      mc.compile_flight_points(copy.deepcopy(world.data), list((world.data.get("maps") or {}).keys()))
   except Exception as e:   # ManifestError, type errors in odd data
      return str(e)
   return None


def _guarded(world: Document, change: Callable[[], Any]) -> Any:
   """!Runs a change; refuses it with the engine's message when the lists compiled before and do not after.
   @param world   world Document
   @param change  the change
   @return what change() returned
   @throws DocumentError with the engine's message
   """
   before = check(world)
   result = change()
   if before is None:
      error = check(world)
      if error is not None:
         raise DocumentError(error)
   return result


def _names_live(world: Document, key: str) -> list[str]:
   """!A name list of the world for editing (written when it states none).
   @param world  world Document
   @param key    KINDS_KEY, TAGS_KEY or MAP_KINDS_KEY
   @return the live list
   """
   if not isinstance(world.data.get(key), list):
      world.data[key] = []
   return world.data[key]


def _maps(project: Project) -> list[tuple[str, Document]]:
   """!The world's maps as Documents.
   @param project  the world's Project
   @return (name, Document) pairs, world order (unreadable maps are left out)
   """
   out = []
   for name in (project.world.data.get("maps") or {}):
      try:
         out.append((name, project.map(name)))
      except (DocumentError, OSError, ValueError, KeyError):
         continue
   return out


def kind_users(project: Project, kind: str) -> list[str]:
   """!The maps' objects of a kind.
   @param project  the world's Project
   @param kind     the kind
   @return "MAP: OBJECT" strings
   """
   return [f"{n}: {o.get('name')}" for n, doc in _maps(project) for o in doc.data.get("objects") or []
           if isinstance(o, dict) and o.get(OBJECT_KIND_KEY) == kind]


def tag_users(project: Project, tag: str) -> list[str]:
   """!The maps carrying a tag.
   @param project  the world's Project
   @param tag      the tag
   @return map names
   """
   return [n for n, doc in _maps(project) if tag in (doc.data.get(MAP_TAGS_KEY) or [])]


def map_kind_users(project: Project, kind: str) -> list[str]:
   """!The maps of a map kind, and the fade rules naming it.
   @param project  the world's Project
   @param kind     the map kind
   @return map names, then "fade rule N" strings
   """
   maps = [n for n, doc in _maps(project) if doc.data.get(MAP_KIND_KEY) == kind]
   own = [f"{n} fade rules" for n, doc in _maps(project) if _own_fades_name(doc.data, kind)]
   return maps + own + [f"fade rule {i + 1}" for i, r in enumerate(fade_rules(project.world))
                        if kind in (r.get(s) for s in RULE_SIDES)]


def _own_fades_name(data: JsonDict, kind: str) -> bool:
   """!Whether a map's own fade rules (advanced configuration of a world with a worlds tree) name a map kind.
   @param data  the map manifest
   @param kind  the map kind
   @return True when one of its rules names it on either side
   """
   own = data.get(RULES_KEY)
   return isinstance(own, list) and any(isinstance(r, dict) and kind in (r.get(s) for s in RULE_SIDES) for r in own)


def _users(project: Project, key: str, name: str) -> list[str]:
   """!What uses a name of a world list.
   @param project  the world's Project
   @param key      KINDS_KEY, TAGS_KEY or MAP_KINDS_KEY
   @param name     the name
   @return the users' descriptions
   """
   from . import world_regions   # the worlds tree's rules name tags and map kinds too
   if key == MAP_KINDS_KEY:
      return map_kind_users(project, name) + world_regions.rule_users(project.world.data, TREE_RULES[key], name)
   users = kind_users(project, name) if key == KINDS_KEY else tag_users(project, name)
   users += world_regions.rule_users(project.world.data, TREE_RULES.get(key, ()), name)
   # C8: the game's battle field actions targeting it count too
   from .structure import field_actions   # local: core.structure imports core modules
   return users + field_actions.world_target_users(project.world.path, TARGET_KINDS[key], name)


def add_name(project: Project, key: str, name: str) -> None:
   """!Adds an object kind, a map tag or a map kind.
   @param project  the world's Project
   @param key      KINDS_KEY, TAGS_KEY or MAP_KINDS_KEY
   @param name     the new name
   @return None
   """
   name = name.strip() if isinstance(name, str) else ""
   if key == MAP_KINDS_KEY:
      _need_kinds()
   if not name:
      raise DocumentError("a name is needed")
   live = _names_live(project.world, key)
   if name in live:
      raise DocumentError(f"there is already {name!r} in {key}")
   _guarded(project.world, lambda: live.append(name))


def remove_name(project: Project, key: str, name: str) -> None:
   """!Removes an object kind, a map tag or a map kind (refused while a map, a battle field action or a fade rule
   uses it).
   @param project  the world's Project
   @param key      KINDS_KEY, TAGS_KEY or MAP_KINDS_KEY
   @param name     the name
   @return None
   """
   live = _names_live(project.world, key)
   if name not in live:
      raise DocumentError(f"no {name!r} in {key}")
   users = _users(project, key, name)
   if users:
      raise DocumentError(f"{name!r} is used by {', '.join(users)}")
   _guarded(project.world, lambda: live.remove(name))


def rename_name(project: Project, key: str, old: str, new: str) -> list[str]:
   """!Renames an object kind, a map tag or a map kind; the maps using it follow (one undo step with the world's),
   and so do the world's fade rules naming a map kind. C8: the game's battle field actions targeting a kind or a
   tag follow when the world is saved (core.world.Project's saves: follow_saved_renames()), so the battle data on
   disk always names what the world on disk names.
   @param project  the world's Project
   @param key      KINDS_KEY, TAGS_KEY or MAP_KINDS_KEY
   @param old      the name
   @param new      the new name
   @return the maps changed
   """
   new = new.strip() if isinstance(new, str) else ""
   live = _names_live(project.world, key)
   if old not in live:
      raise DocumentError(f"no {old!r} in {key}")
   if not new or (new != old and new in live):
      raise DocumentError(f"{new!r} is empty or taken")

   def change() -> None:
      """!The world's list, and its fade rules naming a map kind."""
      live[live.index(old)] = new
      from . import world_regions   # the worlds tree's rules follow
      world_regions.rename_in_rules(project.world.data, TREE_RULES.get(key, ()), old, new)
      rules = project.world.data.get(RULES_KEY)
      if key == MAP_KINDS_KEY and isinstance(rules, list):
         for rule in (r for r in rules if isinstance(r, dict)):
            for side in RULE_SIDES:
               if rule.get(side) == old:
                  rule[side] = new
   _guarded(project.world, change)
   changed = []
   for name, doc in _maps(project):
      if key == MAP_KINDS_KEY:
         if doc.data.get(MAP_KIND_KEY) == old or _own_fades_name(doc.data, old):
            with doc.edit("Rename map kind"):
               if doc.data.get(MAP_KIND_KEY) == old:
                  doc.data[MAP_KIND_KEY] = new
               for rule in doc.data.get(RULES_KEY) if _own_fades_name(doc.data, old) else []:
                  for side in RULE_SIDES:   # the map's own fade rules (advanced configuration) follow
                     if isinstance(rule, dict) and rule.get(side) == old:
                        rule[side] = new
            changed.append(name)
      elif key == KINDS_KEY:
         hits = [o for o in doc.data.get("objects") or [] if isinstance(o, dict) and o.get(OBJECT_KIND_KEY) == old]
         if hits:
            with doc.edit("Rename object kind"):
               for o in hits:
                  o[OBJECT_KIND_KEY] = new
            changed.append(name)
      elif old in (doc.data.get(MAP_TAGS_KEY) or []):
         with doc.edit("Rename map tag"):
            tags = doc.data[MAP_TAGS_KEY]
            tags[tags.index(old)] = new
         changed.append(name)
   return changed


def saved_names(world: Document) -> dict[str, list[str]]:
   """!The object kinds and map tags of the world file on disk (before a save: what the battle data names).
   @param world  world Document
   @return {KINDS_KEY: names, TAGS_KEY: names} ({} lists when the file does not read)
   """
   try:
      data = manifest_io.load(world.path) if world.path is not None and world.path.is_file() else {}
   except (OSError, ValueError):
      data = {}
   out = {}
   for key in TARGET_KINDS:
      raw = data.get(key) if isinstance(data, dict) else None
      out[key] = [n for n in raw if isinstance(n, str)] if isinstance(raw, list) else []
   return out


def saved_renames(before: dict[str, list[str]], after: dict[str, list[str]]) -> list[tuple[str, str, str]]:
   """!The renames between two saves of the world's object kinds and map tags: a rename keeps its place in the list
   (rename_name()), so a name at a place whose old name is gone and whose new name is new is one (additions and
   removals move places and match nothing; a removal is refused while a field action targets it).
   @param before  saved_names() before the save
   @param after   saved_names() after it
   @return (KINDS_KEY or TAGS_KEY, old, new) per rename
   """
   out = []
   for key in TARGET_KINDS:
      old, new = before.get(key, []), after.get(key, [])
      if len(old) != len(new):
         continue
      out += [(key, a, b) for a, b in zip(old, new) if a != b and a not in new and b not in old]
   return out


def follow_saved_renames(project: Project, before: dict[str, list[str]]) -> list[str]:
   """!C8 (F2's open item): after the world file is saved, the game's battle field actions follow the object kinds
   and map tags it renamed (core.structure.field_actions.follow_world_rename(): the battle data saved).
   @param project  the world's Project
   @param before   saved_names() before the save
   @return "field action NAME: OLD -> NEW" per record rewritten
   """
   from .structure import field_actions   # local: core.structure imports core modules
   out = []
   for key, old, new in saved_renames(before, saved_names(project.world)):
      out += [f"{place}: {old} -> {new}"
              for place in field_actions.follow_world_rename(project.world.path, TARGET_KINDS[key], old, new)]
   return out


# -- a map's darkness, tags and escape point -------------------------------------------------------------------------

def map_rules(map_doc: Document, world: Document) -> tuple[int, list[str], bool]:
   """!A map's F2 properties as the page shows them.
   @param map_doc  map Document
   @param world    its world Document
   @return (darkness, tag names, escape point)
   """
   d = map_doc.data
   darkness = d.get(DARKNESS_KEY, 0)
   tags = d.get(MAP_TAGS_KEY)
   return (darkness if isinstance(darkness, int) else 0, [t for t in tags if isinstance(t, str)]
           if isinstance(tags, list) else [], d.get(ESCAPE_KEY) is True)


def _map_guarded(map_doc: Document, world: Document, change: Callable[[], None]) -> None:
   """!Runs a change to a map's F2 properties; refused with the engine's message (map_field_rules()).
   @param map_doc  map Document
   @param world    its world Document
   @param change   the change
   @return None
   """
   change()
   try:
      _mc().map_field_rules(map_doc.data, map_tags(world), WHERE, darkest(world))
   except Exception as e:   # ManifestError
      raise DocumentError(str(e)) from None


def set_darkness(map_doc: Document, world: Document, level: int) -> None:
   """!Sets how dark a map is on entering (0: lit, the key goes).
   @param map_doc  map Document
   @param world    its world Document
   @param level    0 to darkest(world)
   @return None
   """
   def change() -> None:
      """!Writes it."""
      if level == 0:
         map_doc.data.pop(DARKNESS_KEY, None)
      else:
         map_doc.data[DARKNESS_KEY] = level
   _map_guarded(map_doc, world, change)


# -- the world's darkness levels (C8) ----------------------------------------------------------------------------------

def _levels_live(world: Document) -> list[JsonDict]:
   """!The world's darkness levels for editing (the defaults written out when it states none).
   @param world  world Document
   @return the live list
   """
   if not isinstance(world.data.get(LEVELS_KEY), list):
      world.data[LEVELS_KEY] = copy.deepcopy(darkness_levels(world))
   return world.data[LEVELS_KEY]


def level_users(project: Project, level: int) -> list[str]:
   """!The maps at a darkness level or darker (a level the world drops would leave them too dark to compile).
   @param project  the world's Project
   @param level    1 up
   @return map names
   """
   return [n for n, doc in _maps(project) if map_rules(doc, project.world)[0] >= level]


def add_darkness_level(world: Document, lit: int, brightness: int) -> int:
   """!Adds a darkest level after the others.
   @param world       world Document
   @param lit         the lit box's half size, pixels
   @param brightness  how dark the rest goes (0-16)
   @return its level number
   """
   live = _levels_live(world)
   _guarded(world, lambda: live.append({"lit": lit, "brightness": brightness}))
   return len(live)


def set_darkness_level(world: Document, level: int, key: str, value: int) -> None:
   """!Changes one field of a darkness level.
   @param world  world Document
   @param level  1 up
   @param key    one of LEVEL_FIELDS
   @param value  the value (the engine checks its range)
   @return None
   """
   if key not in LEVEL_FIELDS:
      raise DocumentError(f"a darkness level has {', '.join(LEVEL_FIELDS)}")
   live = _levels_live(world)
   if not 1 <= level <= len(live):
      raise DocumentError(f"no darkness level {level} (1 to {len(live)})")
   _guarded(world, lambda: live[level - 1].__setitem__(key, value))


def remove_darkness_level(project: Project) -> None:
   """!Removes the darkest level (refused while a map is that dark).
   @param project  the world's Project
   @return None
   """
   live = _levels_live(project.world)
   if not live:
      raise DocumentError("the world has no darkness levels")
   users = level_users(project, len(live))
   if users:
      raise DocumentError(f"darkness level {len(live)} is used by {', '.join(users)}")
   _guarded(project.world, live.pop)


def set_tags(map_doc: Document, world: Document, tags: list[str]) -> None:
   """!Sets the tags a map carries (none: the key goes).
   @param map_doc  map Document
   @param world    its world Document
   @param tags     names of map_tags()
   @return None
   """
   def change() -> None:
      """!Writes them."""
      if tags:
         map_doc.data[MAP_TAGS_KEY] = list(tags)
      else:
         map_doc.data.pop(MAP_TAGS_KEY, None)
   _map_guarded(map_doc, world, change)


def set_escape_point(map_doc: Document, world: Document, on: bool) -> None:
   """!Sets whether a map is an escape point (outdoors).
   @param map_doc  map Document
   @param world    its world Document
   @param on       on or off (off: the key goes)
   @return None
   """
   def change() -> None:
      """!Writes it."""
      if on:
         map_doc.data[ESCAPE_KEY] = True
      else:
         map_doc.data.pop(ESCAPE_KEY, None)
   _map_guarded(map_doc, world, change)


def map_kind(map_doc: Document) -> str | None:
   """!A map's kind (D-36 §3.2 F2).
   @param map_doc  map Document
   @return its name, or None without one
   """
   raw = map_doc.data.get(MAP_KIND_KEY)
   return raw if isinstance(raw, str) else None


def set_map_kind(map_doc: Document, world: Document, kind: str | None) -> None:
   """!Sets a map's kind (none: the key goes); refused with the engine's message for a kind the world lacks.
   @param map_doc  map Document
   @param world    its world Document
   @param kind     a name of map_kinds(), or None
   @return None
   """
   _need_kinds()
   if kind:
      map_doc.data[MAP_KIND_KEY] = kind
   else:
      map_doc.data.pop(MAP_KIND_KEY, None)
   try:
      _mc().map_kind(map_doc.data, map_kinds(world), WHERE)
   except Exception as e:   # ManifestError
      raise DocumentError(str(e)) from None


# -- the world's fade rules (D-36 §3.2 F2) ---------------------------------------------------------------------------

def fade_rules(world: Document) -> list[JsonDict]:
   """!The world's fade rules as the page shows them.
   @param world  world Document
   @return copies, in order ([] when it states none)
   """
   raw = world.data.get(RULES_KEY)
   return [dict(r) for r in raw if isinstance(r, dict)] if isinstance(raw, list) else []


def _rules_live(world: Document) -> list[JsonDict]:
   """!The world's fade rules for editing (written when it states none).
   @param world  world Document
   @return the live list
   """
   if not isinstance(world.data.get(RULES_KEY), list):
      world.data[RULES_KEY] = []
   return world.data[RULES_KEY]


def _tidy_rules(world: Document) -> None:
   """!Drops an empty rule list (no rules: every warp's fade is black).
   @param world  world Document
   @return None
   """
   if world.data.get(RULES_KEY) == []:
      del world.data[RULES_KEY]


def _rule(world: Document, index: int) -> JsonDict:
   """!One fade rule for editing.
   @param world  world Document
   @param index  its place (0 first)
   @return the live rule
   """
   _need_kinds()
   live = _rules_live(world)
   if not 0 <= index < len(live) or not isinstance(live[index], dict):
      raise DocumentError(f"no fade rule {index + 1}")
   return live[index]


def add_fade_rule(world: Document) -> int:
   """!Adds a fade rule at the end: any kind to any kind, white out and in (a black rule would change nothing).
   @param world  world Document
   @return its place
   """
   _need_kinds()
   live = _rules_live(world)
   if len(live) >= max_fade_rules():
      raise DocumentError(f"a world has at most {max_fade_rules()} fade rules")
   white = fade_colors()[-1]
   _guarded(world, lambda: live.append({RULE_COLORS[0]: white, RULE_COLORS[1]: white}))
   return len(live) - 1


def set_fade_rule(world: Document, index: int, key: str, value: str | None) -> None:
   """!Sets one side or colour of a fade rule.
   @param world  world Document
   @param index  its place
   @param key    a side of RULE_SIDES (a map kind, None for any) or a colour of RULE_COLORS (None: black)
   @param value  the value
   @return None
   """
   if key not in RULE_SIDES + RULE_COLORS:
      raise DocumentError(f"a fade rule has no {key!r}")
   rule = _rule(world, index)   # refused before F2a
   default = None if key in RULE_SIDES else fade_colors()[0]

   def change() -> None:
      """!Writes it (a default value is left out)."""
      if value is None or value == default:
         rule.pop(key, None)
      else:
         rule[key] = value
   _guarded(world, change)


def remove_fade_rule(world: Document, index: int) -> None:
   """!Removes a fade rule.
   @param world  world Document
   @param index  its place
   @return None
   """
   _rule(world, index)
   _guarded(world, lambda: _rules_live(world).pop(index))
   _tidy_rules(world)


def move_fade_rule(world: Document, index: int, step: int) -> int:
   """!Moves a fade rule one place up or down (the first that matches wins, so order matters).
   @param world  world Document
   @param index  its place
   @param step   -1 up, 1 down
   @return its new place (the same at either end)
   """
   _rule(world, index)
   live = _rules_live(world)
   other = index + step
   if not 0 <= other < len(live):
      return index
   live[index], live[other] = live[other], live[index]
   return other


# -- flight points ---------------------------------------------------------------------------------------------------

def flight_points(world: Document) -> list[JsonDict]:
   """!The world's flight points with the engine's defaults filled in.
   @param world  world Document
   @return records {"name", "label", "map", "x", "y", "facing"} ([] when they do not compile)
   """
   mc = _mc()
   try:
      rows = mc.compile_flight_points(copy.deepcopy(world.data), list((world.data.get("maps") or {}).keys()))
   except Exception:   # ManifestError
      return []
   dirs = directions()
   return [{**r, "facing": dirs[r["facing"]]} for r in rows]


def _flights_live(world: Document) -> list[JsonDict]:
   """!The flight point list for editing.
   @param world  world Document
   @return the live list
   """
   if not isinstance(world.data.get(FLIGHTS_KEY), list):
      world.data[FLIGHTS_KEY] = []
   return world.data[FLIGHTS_KEY]


def _flight(world: Document, name: str) -> JsonDict:
   """!One flight point (live).
   @param world  world Document
   @param name   its name
   @return the record
   @throws DocumentError when there is none
   """
   for f in _flights_live(world):
      if isinstance(f, dict) and f.get("name") == name:
         return f
   raise DocumentError(f"no flight point {name!r}")


def add_flight_point(world: Document, name: str, map_name: str, x: int, y: int, label: str | None = None,
                     facing: str = DEFAULT_FACING) -> None:
   """!Adds a flight point.
   @param world     world Document
   @param name      its name (an identifier; the script compiler gives it the flag flight_NAME)
   @param map_name  the map it lands on
   @param x         landing column
   @param y         landing row
   @param label     what the flight menu shows (None: the name)
   @param facing    one of directions()
   @return None
   """
   live = _flights_live(world)
   if any(isinstance(f, dict) and f.get("name") == name for f in live):
      raise DocumentError(f"there is already a flight point {name!r}")
   if len(live) >= max_flight_points():
      raise DocumentError(f"at most {max_flight_points()} flight points")
   rec: JsonDict = {"name": name}
   if label and label != name:
      rec["label"] = label
   rec.update({"map": map_name, "x": x, "y": y})
   if facing != DEFAULT_FACING:
      rec["facing"] = facing
   _guarded(world, lambda: live.append(rec))
   if check(world) is not None:
      error = check(world)
      live.remove(rec)
      raise DocumentError(error or "refused")


def set_flight_point(world: Document, name: str, key: str, value: Any) -> None:
   """!Changes one field of a flight point.
   @param world  world Document
   @param name   its name
   @param key    label, map, x, y or facing
   @param value  the value (label None / the name, facing the default: the key goes)
   @return None
   """
   if key not in FLIGHT_FIELDS or key == "name":
      raise DocumentError(f"a flight point's fields are {', '.join(FLIGHT_FIELDS[1:])}")
   f = _flight(world, name)
   before = copy.deepcopy(f)

   def change() -> None:
      """!Writes it."""
      if (key == "label" and value in (None, "", name)) or (key == "facing" and value == DEFAULT_FACING):
         f.pop(key, None)
      else:
         f[key] = value
   _guarded(world, change)
   error = check(world)
   if error is not None:
      f.clear()
      f.update(before)
      raise DocumentError(error)


def remove_flight_point(world: Document, name: str) -> None:
   """!Removes a flight point (the game's scripts naming it stop compiling: their compile names them).
   @param world  world Document
   @param name   its name
   @return None
   """
   f = _flight(world, name)
   _guarded(world, lambda: _flights_live(world).remove(f))


def lines(project: Project) -> list[str]:
   """!The world's F2 parts as text (the CLI's list).
   @param project  the world's Project
   @return lines
   """
   w = project.world
   out = [f"object kinds: {', '.join(object_kinds(w)) or 'none'}", f"map tags: {', '.join(map_tags(w)) or 'none'}"]
   levels = ", ".join(f"{k + 1}: lit {lv['lit']} brightness {lv['brightness']}"
                      for k, lv in enumerate(darkness_levels(w)))
   out.append(f"darkness levels{' (defaults)' if levels_default(w) else ''}: {levels or 'none'}")
   if has_map_kinds():
      out.append(f"map kinds: {', '.join(map_kinds(w)) or 'none'}")
   for i, r in enumerate(fade_rules(w) if has_map_kinds() else []):
      colors = [r.get(c, fade_colors()[0]) for c in RULE_COLORS]
      out.append(f"fade rule {i + 1}: {r.get(RULE_SIDES[0], 'any')} -> {r.get(RULE_SIDES[1], 'any')}, "
                 f"out {colors[0]}, in {colors[1]}")
   for f in flight_points(w):
      out.append(f"flight point {f['name']} ({f['label']}): {f['map']} {f['x']},{f['y']} facing {f['facing']}")
   for name, doc in _maps(project):
      darkness, tags, escape = map_rules(doc, w)
      kind = map_kind(doc)
      if darkness or tags or escape or kind:
         out.append(f"map {name}: darkness {darkness}, tags {', '.join(tags) or 'none'}"
                    f"{', escape point' if escape else ''}{f', kind {kind}' if kind else ''}")
   return out
