"""!A game's bestiary (capsule.bestiary/1, the engine's capsule::bestiary module): its entries, the dexes that
number them, the parameters the game declares for every entry, the areas (named groups of the world's maps), the
functions the engine computes (the habitat, with its spawn-rarity tiers, and the reveal rules; the held items, each
entry's unowned held items from its species; D-52 the research tasks and levels) and the entries' values and habitat
overrides.

The engine's tools/bestiary_compiler.py is the one authority: what a manifest may hold, every check and the
habitat computed from the world's encounter tables come from its load() and compile_bestiary(); this module only
edits the manifest. The bestiary is project data: the game's reference/project.json names it ("bestiary",
relative to the game folder), and it reads the project's world ("maps": the maps the areas group, the encounter
tables the habitat comes from) and battle manifest ("battle", else the world's: the species entries name).

Every change runs through Bestiary.change() (one undo step of the bestiary Document): data that compiled before a
change and does not after it is refused, the change rolled back, with the compiler's message. Data that did not
compile before may be changed step by step until it does.

The Documents are the world Project's when a world is open (Project._doc()): the map editor, the Studio's World
page and the command line save, undo and count them unsaved with the world's other files. A species rename in the
battle data follows into the bestiary (follow_species(): the bestiary opened as one of the battle project's
followers, edited in the rename's undo step and saved with the battle data); a removed species that an entry or a
value names is refused there as a use. The bestiary names no encounter method or condition (the habitat records
their bits, computed at build time) and the toolkit has no map rename, so nothing else outside follows.
Areas renamed here follow into the values of area parameters and the habitat overrides; parameters and functions
renamed or removed here follow into the reveal rules that name them. D-52: the research function's tasks (an event
raising a save counter of the entry, steps giving points) and levels: parameter renames follow into the tasks'
counters, entry renames and removals into their entries, and a battle move rename into their moves
(follow_moves(), as species renames follow).

Qt-free: the Bestiary page (capsule_studio/extensions/bestiary) and `capsule-studio bestiary` use it.
"""
from __future__ import annotations

import copy
import json
import re
from collections.abc import Callable, Iterator, Sequence
from contextlib import contextmanager
from dataclasses import dataclass, field
from fractions import Fraction
from pathlib import Path
from types import ModuleType
from typing import TYPE_CHECKING, Any

from . import codepage, engine, paths
from . import project as project_core
from .document import Document, DocumentError, group

if TYPE_CHECKING:
   from ..plugins.registry import Diagnostic, Registry
   from .battle import BattleProject
   from .world import Project

## Bestiary manifest schema (the compiler's SCHEMA).
SCHEMA = "capsule.bestiary/1"
## The project manifest's key naming the bestiary (relative to the game folder).
PROJECT_KEY = "bestiary"
## Where a new bestiary is written, relative to the game folder.
DEFAULT_FILE = "data/bestiary.json"
## Name of a new bestiary's dex (numbering every entry in order).
DEFAULT_DEX_NAME = "national"
## Name of a new bestiary's habitat function.
DEFAULT_HABITAT_NAME = "habitat"
## A dex's entries when it numbers every entry in order (the compiler's ALL_ENTRIES).
ALL = "all"
## The habitat function's kind (the compiler's FUNCTION_KINDS[0]).
HABITAT_KIND = "habitat"
## The reveal function's kind (the compiler's REVEAL_KIND): which parameters an entry shows, by its dex state.
REVEAL_KIND = "reveal"
## Name of a new bestiary's reveal function.
DEFAULT_REVEAL_NAME = "reveal"
## The habitat function's key of its spawn-rarity tiers.
TIERS_KEY = "tiers"
## A tier's key of its least share of a table.
TIER_MIN = "min"
## The reveal function's key of its rules.
RULES_KEY = "rules"
## A rule's key of the parameters and functions it shows.
RULE_PARAMS = "params"
## A rule's key of its condition(s).
RULE_WHEN = "when"
## A counter condition's keys: the save parameter and its least value.
COUNTER_PARAM = "param"
## A counter condition's least value.
COUNTER_AT_LEAST = "at_least"
## The conditions given as words (the compiler's REVEAL_WHENS but the counter).
WHEN_WORDS = ("seen", "caught")
## How a counter condition is written in text fields and on the command line ("defeated>=3").
AT_LEAST_MARK = ">="
## A preview's dex states: unseen, seen, caught.
DEX_STATES = ("unseen", "seen", "caught")
## The held items function's kind (the compiler's HELD_ITEMS_KIND: each entry's unowned held items).
HELD_ITEMS_KIND = "held_items"
## Name of a held items function the page adds.
DEFAULT_HELD_ITEMS_NAME = "held_items"
## D-52: the research function kind (the compiler's RESEARCH_KIND): tasks whose counters events raise, and levels.
RESEARCH_KIND = "research"
## D-52: name of a research function the page adds.
DEFAULT_RESEARCH_NAME = "research"
## D-52: the research function's task list.
TASKS_KEY = "tasks"
## D-52: its level list (the points each level needs).
LEVELS_KEY = "levels"
## D-52: a task's event.
TASK_EVENT = "event"
## D-52: a task's counter (a save number parameter).
TASK_COUNTER = "counter"
## D-52: a task's steps (the counter's values).
TASK_STEPS = "steps"
## D-52: a task's points (per step, or one per step).
TASK_POINTS = "points"
## D-52: a move_used task's move (optional).
TASK_MOVE = "move"
## D-52: the entries a task is one of (optional: every entry).
TASK_ENTRIES = "entries"
## D-52: the reveal condition asking the entry's research level ({"research_level": N}; "research_level>=N" in text).
RESEARCH_LEVEL = "research_level"
## Key of a new entry without a species.
NEW_ENTRY_KEY = "entry"
## The keys of a habitat override.
OVERRIDE_ADD = "add"
## Areas an override takes out of the computed habitat.
OVERRIDE_REMOVE = "remove"
## An override that hides the habitat.
OVERRIDE_HIDDEN = "hidden"
## Parameter keys that are not settings (every kind has them).
DECLARATION_KEYS = ("name", "kind")
## Settings a kind change keeps (the others mean something else, or nothing, in another kind).
KEPT_SETTINGS = ("storage",)
## Compiler KEYS entry of the area kind (its own name there).
AREA_KEYS_ENTRY = "area_param"
## Separator of names on the command line and in text fields ("a, b").
LIST_SEPARATOR = ","
## Separator of the flags in one item of a list of flags ("a+b, c").
FLAG_ITEM_SEPARATOR = "+"
## Text of "no species" / "no area" on the command line and in the table.
NONE_TEXT = "-"
## Characters a key made from a species name keeps (anything else becomes "_").
KEY_CHARACTERS = re.compile(r"[^0-9a-z]+")
## Highest suffix tried for a unique key (key_2, key_3, ...).
MAX_KEY_SUFFIX = 0xFFFF
## First suffix of a repeated key.
FIRST_KEY_SUFFIX = 2

## A share's percentage scale.
PERCENT = 100
## Decimals a share's percentage shows.
PERCENT_DIGITS = 1

## How the compiler's warnings name their level ("FILE: warning: ...").
WARNING_MARK = ": warning: "

## A JSON object.
JsonDict = dict[str, Any]
## compile_bestiary()'s result.
Compiled = dict[str, Any]
## A bestiary validator (plugins): callable(Bestiary) -> Diagnostics (or None).
BestiaryValidator = Callable[["Bestiary"], Any]


def compiler() -> ModuleType:
   """!The engine's bestiary compiler.
   @return module
   """
   return engine.tool("bestiary_compiler")


def kinds() -> list[str]:
   """!The parameter kinds, as the compiler names them (its KINDS and LIST_KIND).
   @return names
   """
   bc = compiler()
   return list(bc.KINDS) + [bc.LIST_KIND]


def item_kinds() -> list[str]:
   """!The kinds a list's items may be (every scalar kind but text).
   @return names
   """
   return [k for k in compiler().KINDS if k != "text"]


def storages() -> list[str]:
   """!Where a parameter's values live ("rom", "save").
   @return names
   """
   return list(compiler().STORAGES)


def function_kinds() -> list[str]:
   """!The function kinds the engine computes.
   @return names
   """
   return list(compiler().FUNCTION_KINDS)


def setting_keys(kind: str) -> list[str]:
   """!The settings a parameter of a kind may give (the compiler's KEYS without name and kind).
   @param kind  parameter kind
   @return keys
   """
   keys = compiler().KEYS
   entry = AREA_KEYS_ENTRY if kind == "area" else kind
   if entry not in keys:
      raise DocumentError(f"unknown parameter kind {kind!r} (kinds: {', '.join(kinds())})")
   return sorted(k for k in keys[entry] if k not in DECLARATION_KEYS)


# -- the bestiary of a project ---------------------------------------------------------------------------------------

@dataclass
class HabitatRecord:
   """!One area of an entry's habitat, with names."""
   ## The area's name.
   area: str
   ## Names of the methods the species appears by there.
   methods: list[str]
   ## Names of the conditions every appearance there requires.
   conditions: list[str]
   ## The spawn-rarity tier of each method (its name; empty without tiers or for an added area).
   tiers: list[str] = field(default_factory=list)
   ## The species' best share of the area's tables by each method (0 to 1; empty for an added area).
   shares: list[Fraction] = field(default_factory=list)


@dataclass
class HeldItem:
   """!One of an entry's unowned held items, with names (the held_items function's record)."""
   ## The item's name.
   item: str
   ## Its chance as text ("50%", "1/3").
   chance: str
   ## Its share of the battle's draw.
   share: int
   ## The draw's outcomes.
   out_of: int


@dataclass
class TaskProgress:
   """!D-52: one research task of an entry at some counter values (the Research tab's preview)."""
   ## The task's name.
   task: str
   ## Its counter's name.
   counter: str
   ## The counter's value.
   value: int
   ## The steps it has reached.
   reached: int
   ## Its steps.
   steps: int
   ## The points the reached steps give.
   points: int


@dataclass
class ResearchView:
   """!D-52: an entry's research at some counter values (the engine's research_points() and research_level())."""
   ## The entry's key.
   entry: str
   ## Its tasks (those of the research's that are the entry's), in the manifest's order.
   tasks: list[TaskProgress] = field(default_factory=list)
   ## Its research points.
   points: int = 0
   ## Its research level (0: none reached).
   level: int = 0
   ## The points each level needs.
   levels: list[int] = field(default_factory=list)


@dataclass
class HabitatView:
   """!An entry's habitat as the Habitat tab shows it (from the compiler's result)."""
   ## The entry's key.
   entry: str
   ## The habitat the world's tables give.
   computed: list[HabitatRecord] = field(default_factory=list)
   ## The habitat after the override (what the game reads).
   records: list[HabitatRecord] = field(default_factory=list)
   ## Areas the override adds.
   added: list[str] = field(default_factory=list)
   ## Areas the override takes out.
   removed: list[str] = field(default_factory=list)
   ## The override hides the habitat (the game shows it as unknown).
   hidden: bool = False


class Bestiary:
   """!A game's bestiary manifest being edited, with the project, world and battle data it reads."""

   def __init__(self, project_doc: Document, doc: Document, world: Project | None) -> None:
      """!Wraps the Documents.
      @param project_doc  the game's project manifest
      @param doc          the bestiary manifest (capsule.bestiary/1)
      @param world        the project's world, or None (no "maps")
      """
      ## The game's reference/project.json.
      self.project_doc = project_doc
      ## The bestiary manifest.
      self.doc = doc
      ## The project's world (core.world.Project), or None.
      self.world = world
      ## Last compile: (key, (compile_bestiary() result or None, error or None)), or None before the first.
      self._cache = None

   # -- opening ---------------------------------------------------------------------------------------------------

   @classmethod
   def open(cls, project: str | Path, world: Project | None = None) -> Bestiary:
      """!Opens the bestiary a project names.
      @param project  the game's reference/project.json, its game folder or a file in the game
      @param world    the project's world when it is open already (a world window), or None to open it
      @return Bestiary
      @throws DocumentError when the project names no bestiary
      """
      project_doc, world = _project_and_world(project, world)
      path = bestiary_path(project_doc)
      if path is None:
         raise DocumentError(f"{project_doc.path.name} names no bestiary (`capsule-studio bestiary PROJECT new` "
                             "makes one)")
      if not path.is_file() and (world is None or path not in world._docs):
         raise DocumentError(f"{project_doc.path.name}: the bestiary {path.name} does not exist")
      return cls(project_doc, _document(world, path, SCHEMA), world)

   @classmethod
   def for_world(cls, world: Project) -> Bestiary | None:
      """!The bestiary of the game a world belongs to (the world window's Bestiary page).
      @param world  the open world
      @return Bestiary, or None when the world is in no game or its game names no bestiary
      """
      from ..plugins import project as plugin_project   # local: the plugin package imports the core
      found, _game = plugin_project.find_project(world.world.path)
      if found is None:
         return None
      return cls.open(found, world) if bestiary_path(_document(world, found, project_core.SCHEMA)) else None

   @property
   def path(self) -> Path:
      """!The bestiary file.
      @return Path
      """
      return self.doc.path

   def documents(self) -> list[Document]:
      """!The Documents a change may touch: the bestiary and the project manifest.
      @return Documents
      """
      return [self.doc, self.project_doc]

   def save(self) -> None:
      """!Saves the changed Documents (through the world when there is one: its save_all()).
      @return None
      """
      if self.world is not None:
         self.world.save_all()
         return
      for d in self.documents():
         if d.dirty:
            d.save()

   # -- what the bestiary reads -----------------------------------------------------------------------------------

   @property
   def data(self) -> JsonDict:
      """!The manifest (change it only inside change()).
      @return dict
      """
      return self.doc.data

   def battle_path(self) -> Path | None:
      """!The battle manifest species come from: the project's "battle", else the world's.
      @return Path, or None
      """
      files = project_core.game_files(self.project_doc)
      if "battle" in files:
         return files["battle"]
      if self.world is not None:
         rel = self.world.world.data.get("battle")
         if isinstance(rel, str):
            return (self.world.base / rel).resolve()
      return None

   def map_names(self) -> list[str]:
      """!The world's maps, in its order.
      @return names ([] without a world)
      """
      return self.world.map_names() if self.world is not None else []

   def encounter_maps(self) -> list[str]:
      """!The world's maps with encounter tables (their species count in the habitat only inside an area).
      @return names
      """
      if self.world is None:
         return []
      return [n for n in self.world.map_names() if isinstance(self.world.map_head(n).get("encounters"), str)]

   def unplaced_maps(self) -> list[str]:
      """!Maps with encounter tables in no area (the compiler's warning).
      @return names
      """
      placed = {m for a in self.areas() for m in a.get("maps", [])}
      return [n for n in self.encounter_maps() if n not in placed]

   def species_names(self) -> list[str]:
      """!The battle manifest's species, in its order.
      @return names ([] when there is no battle manifest)
      @throws DocumentError when it cannot be read
      """
      path = self.battle_path()
      if path is None:
         return []
      ec = engine.tool("encounter_compiler")
      try:
         return list(ec.load_species(path, None, self._sources()).names)
      except ec.ManifestError as e:
         raise DocumentError(str(e)) from None

   def entries(self) -> list[JsonDict]:
      """!The entries, in number order.
      @return the manifest's list (live)
      """
      out = self.data.get("entries")
      return out if isinstance(out, list) else []

   def entry_keys(self) -> list[str]:
      """!The entries' keys, in number order.
      @return keys
      """
      return [e.get("key") for e in self.entries() if isinstance(e, dict)]

   def entry(self, key: str) -> JsonDict:
      """!An entry.
      @param key  its key
      @return the entry (live)
      @throws DocumentError when there is none
      """
      for e in self.entries():
         if isinstance(e, dict) and e.get("key") == key:
            return e
      raise DocumentError(f"no entry {key!r} (entries: {', '.join(self.entry_keys()) or 'none'})")

   def dexes(self) -> list[JsonDict]:
      """!The dexes (a bestiary without "dexes" has the compiler's default one, which is not listed here).
      @return the manifest's list (live)
      """
      out = self.data.get("dexes")
      return out if isinstance(out, list) else []

   def dex(self, name: str) -> JsonDict:
      """!A dex.
      @param name  its name
      @return the dex (live)
      """
      for d in self.dexes():
         if isinstance(d, dict) and d.get("name") == name:
            return d
      raise DocumentError(f"no dex {name!r} (dexes: {', '.join(d.get('name', '?') for d in self.dexes()) or 'none'})")

   def dex_entries(self, name: str) -> list[str]:
      """!The entries a dex numbers, in its order.
      @param name  the dex
      @return entry keys (every entry for "all")
      """
      listed = self.dex(name).get("entries", ALL)
      return self.entry_keys() if listed == ALL else list(listed)

   def params(self) -> list[JsonDict]:
      """!The parameter declarations.
      @return the manifest's list (live)
      """
      out = self.data.get("parameters")
      return out if isinstance(out, list) else []

   def param(self, name: str) -> JsonDict:
      """!A parameter's declaration.
      @param name  its name
      @return the declaration (live)
      """
      for p in self.params():
         if isinstance(p, dict) and p.get("name") == name:
            return p
      raise DocumentError(f"no parameter {name!r} (parameters: "
                          f"{', '.join(p.get('name', '?') for p in self.params()) or 'none'})")

   def areas(self) -> list[JsonDict]:
      """!The areas.
      @return the manifest's list (live)
      """
      out = self.data.get("areas")
      return out if isinstance(out, list) else []

   def area_names(self) -> list[str]:
      """!The areas' names, in index order.
      @return names
      """
      return [a.get("name") for a in self.areas() if isinstance(a, dict)]

   def area(self, name: str) -> JsonDict:
      """!An area.
      @param name  its name
      @return the area (live)
      """
      for a in self.areas():
         if isinstance(a, dict) and a.get("name") == name:
            return a
      raise DocumentError(f"no area {name!r} (areas: {', '.join(self.area_names()) or 'none'})")

   def functions(self) -> list[JsonDict]:
      """!The functions.
      @return the manifest's list (live)
      """
      out = self.data.get("functions")
      return out if isinstance(out, list) else []

   def habitat_name(self) -> str | None:
      """!The habitat function's name.
      @return its name, or None when the bestiary declares none
      """
      return next((f.get("name") for f in self.functions() if isinstance(f, dict) and f.get("kind") == HABITAT_KIND),
                  None)

   def habitat_function(self) -> JsonDict | None:
      """!The habitat function's declaration.
      @return it (live), or None when the bestiary declares none
      """
      return next((f for f in self.functions() if isinstance(f, dict) and f.get("kind") == HABITAT_KIND), None)

   def tiers(self) -> list[JsonDict]:
      """!The habitat's spawn-rarity tiers, most common first.
      @return [{"name", "min"}] as the manifest gives them (a copy; [] without tiers or a habitat function)
      """
      f = self.habitat_function()
      out = f.get(TIERS_KEY) if f is not None else None
      return copy.deepcopy(out) if isinstance(out, list) else []

   def reveal_function(self) -> JsonDict | None:
      """!The reveal function's declaration.
      @return it (live), or None when the bestiary declares none
      """
      return next((f for f in self.functions() if isinstance(f, dict) and f.get("kind") == REVEAL_KIND), None)

   def reveal_rules(self) -> list[JsonDict]:
      """!The reveal function's rules.
      @return [{"params", "when"}] as the manifest gives them (a copy; [] without a reveal function)
      """
      f = self.reveal_function()
      out = f.get(RULES_KEY) if f is not None else None
      return copy.deepcopy(out) if isinstance(out, list) else []

   def subjects(self) -> list[str]:
      """!What a reveal rule may show: the parameters, then the functions but the reveal itself.
      @return names
      """
      return [p.get("name") for p in self.params()] + \
         [f.get("name") for f in self.functions() if isinstance(f, dict) and f.get("kind") != REVEAL_KIND]

   def counters(self) -> list[str]:
      """!The parameters a reveal condition may count: the save number parameters.
      @return names
      """
      return [p.get("name") for p in self.params() if p.get("storage") == "save" and p.get("kind") == "number"]

   def research_function(self) -> JsonDict | None:
      """!D-52: the research function's declaration.
      @return it (live), or None when the bestiary declares none
      """
      return next((f for f in self.functions() if isinstance(f, dict) and f.get("kind") == RESEARCH_KIND), None)

   def research_tasks(self) -> list[JsonDict]:
      """!D-52: the research function's tasks.
      @return the tasks as the manifest gives them (a copy; [] without a research function)
      """
      f = self.research_function()
      out = f.get(TASKS_KEY) if f is not None else None
      return copy.deepcopy(out) if isinstance(out, list) else []

   def research_levels(self) -> list[int]:
      """!D-52: the points each research level needs.
      @return the manifest's levels (a copy; [] without a research function)
      """
      f = self.research_function()
      out = f.get(LEVELS_KEY) if f is not None else None
      return list(out) if isinstance(out, list) else []

   def task_names(self) -> list[str]:
      """!D-52: the research tasks' names.
      @return names
      """
      return [x.get("name") for x in self.research_tasks() if isinstance(x, dict)]

   def task(self, name: str) -> JsonDict:
      """!D-52: one research task.
      @param name  its name
      @return it (live)
      @throws DocumentError when there is none
      """
      f = self.research_function()
      for x in (f.get(TASKS_KEY) or []) if f is not None else []:
         if isinstance(x, dict) and x.get("name") == name:
            return x
      raise DocumentError(f"no research task {name!r} (tasks: {', '.join(self.task_names()) or 'none'})")

   def research_preview(self, key: str, counters: dict[str, int] | None = None) -> ResearchView | None:
      """!D-52: an entry's research at some counter values (as the engine counts it).
      @param key       the entry
      @param counters  its save number values by parameter name (absent: 0), or None
      @return ResearchView, or None when the bestiary does not compile or declares no research function
      """
      result = self.compile()[0]
      if result is None or result.get("research") is None:
         return None
      keys = [e["key"] for e in result["entries"]]
      if key not in keys:
         raise DocumentError(f"no entry {key!r}")
      bc = compiler()
      k = keys.index(key)
      values = self._counter_values(result, counters)
      r = result["research"]
      view = ResearchView(key, levels=list(r["levels"]))
      for i, x in enumerate(r["tasks"]):
         if x["entries"] is not None and k not in x["entries"]:
            continue
         reached = bc.task_steps(r, i, k, values)
         view.tasks.append(TaskProgress(x["name"], x["counter_name"], values.get(x["counter"], 0), reached,
                                        len(x["steps"]), sum(points for _n, points in x["steps"][:reached])))
      view.points = bc.research_points(r, k, values)
      view.level = bc.research_level(r, view.points)
      return view

   def _counter_values(self, result: Compiled, counters: dict[str, int] | None) -> dict[int, int]:
      """!D-52: counter values by parameter name as the compiler's helpers take them.
      @param result    compile_bestiary() result
      @param counters  {parameter name: value}, or None
      @return {parameter index: value}
      @throws DocumentError naming a parameter the bestiary does not declare
      """
      params = [p["name"] for p in result["params"]]
      unknown = sorted(set(counters or {}) - set(params))
      if unknown:
         raise DocumentError(f"no parameter {', '.join(map(repr, unknown))}")
      return {params.index(n): v for n, v in (counters or {}).items()}

   def held_items_name(self) -> str | None:
      """!The held items function's name.
      @return its name, or None when the bestiary declares none
      """
      return next((f.get("name") for f in self.functions()
                   if isinstance(f, dict) and f.get("kind") == HELD_ITEMS_KIND), None)

   def values(self, key: str) -> JsonDict:
      """!An entry's values as the manifest gives them.
      @param key  the entry
      @return {parameter or function name: value} (a copy; {} when it gives none)
      """
      given = (self.data.get("values") or {}).get(key)
      return copy.deepcopy(given) if isinstance(given, dict) else {}

   def value(self, key: str, param: str) -> Any:
      """!An entry's value of a parameter, as the manifest gives it.
      @param key    the entry
      @param param  the parameter
      @return the value, or None when the entry leaves it out (its default)
      """
      return self.values(key).get(param)

   # -- compiling ---------------------------------------------------------------------------------------------------

   def _sources(self) -> dict[Path, Any]:
      """!The open Documents the compiler reads in place of their files.
      @return {resolved Path: data}
      """
      out: dict[Path, Any] = {}
      if self.world is not None:
         out.update(self.world._sources()[0])
      out[self.doc.path] = self.doc.data
      return out

   def _key(self) -> Any:
      """!What a compile depends on: the Documents' revisions and the battle manifest's file time.
      @return comparable value
      """
      docs = self.world.documents() if self.world is not None else []
      battle = self.battle_path()
      try:
         battle_time = battle.stat().st_mtime_ns if battle is not None else None
      except OSError:
         battle_time = None
      return (tuple((id(d), d.revision) for d in docs), id(self.doc), self.doc.revision,
              self.project_doc.revision, battle_time)

   def _compile_now(self) -> tuple[Compiled | None, str | None]:
      """!Compiles the manifest as it is now (no cache).
      @return (result or None, error or None)
      """
      bc = compiler()
      try:
         page = codepage.load(self.project_doc)
      except DocumentError as e:
         return None, str(e)
      dex = self.project_doc.data.get("dex")
      dex_entries = dex.get("entries") if isinstance(dex, dict) else None
      world = self.world.world.path if self.world is not None else _world_file(self.project_doc)
      try:
         return bc.compile_bestiary(self.doc.path, world, self.battle_path(), page, dex_entries,
                                    self._sources()), None
      except bc.ManifestError as e:
         return None, str(e)
      except (OSError, ValueError, KeyError, TypeError) as e:   # a manifest of the wrong shape
         return None, f"{self.doc.path.name}: {e}"

   def compile(self) -> tuple[Compiled | None, str | None]:
      """!Compiles with the engine's compiler (cached until a Document changes).
      @return (compile_bestiary() result or None, error or None)
      """
      key = self._key()
      if self._cache is not None and self._cache[0] == key:
         return self._cache[1]
      self._cache = (key, self._compile_now())
      return self._cache[1]

   def error(self) -> str | None:
      """!The compiler's message, or None when the bestiary compiles.
      @return text, or None
      """
      return self.compile()[1]

   def warnings(self) -> list[str]:
      """!The compiler's warnings (maps with encounter tables in no area).
      @return messages
      """
      result = self.compile()[0]
      return list(result["warnings"]) if result is not None else []

   @contextmanager
   def change(self, label: str) -> Iterator[JsonDict]:
      """!One undo step of the bestiary: the block changes the manifest; data that compiled before and does not after
      is refused (the change rolled back) with the compiler's message.
      @param label  undo label
      @return a context manager giving the manifest
      """
      compiled_before = self.error() is None
      with self.doc.edit(label) as data:
         yield data
         if compiled_before:
            _result, error = self._compile_now()
            if error is not None:
               raise DocumentError(error)

   def diagnostics(self, registry: Registry | None = None) -> list[Diagnostic]:
      """!What is wrong: the compiler's error and warnings, and the findings of the validators plugins register.
      @param registry  plugins.Registry whose bestiary validators run, or None
      @return Diagnostics
      """
      from ..plugins.registry import Diagnostic   # local: the plugin package imports the core
      result, error = self.compile()
      out = [Diagnostic("error", error)] if error else []
      # the compiler's warnings say "FILE: warning: ..." (the level is the Diagnostic's)
      out += [Diagnostic("warning", w.replace(WARNING_MARK, ": ", 1))
              for w in (result["warnings"] if result is not None else [])]
      if registry is not None:
         out += registry.validate_bestiary(self)
      return out

   # -- the computed habitat ----------------------------------------------------------------------------------------

   def habitat(self, key: str) -> HabitatView | None:
      """!An entry's habitat: computed from the world's encounter tables, the override, and the result.
      @param key  the entry
      @return HabitatView, or None when the bestiary does not compile or declares no habitat function
      """
      result = self.compile()[0]
      if result is None or result["habitat"] is None:
         return None
      keys = [e["key"] for e in result["entries"]]
      if key not in keys:
         raise DocumentError(f"no entry {key!r}")
      k = keys.index(key)
      h = result["habitat"]
      areas = [a["name"] for a in result["areas"]]

      def named(records: Sequence[tuple[int, int, int]], tiers: Sequence[Sequence[int]],
                shares: Sequence[Sequence[Fraction]]) -> list[HabitatRecord]:
         """!Records with names.
         @param records  (area, methods, conditions) index records
         @param tiers    their tiers per method
         @param shares   their shares per method
         @return HabitatRecords
         """
         return [HabitatRecord(areas[a], _bits(h["methods"], m), _bits(h["conditions"], c),
                               [h["tier_names"][t] for t in ts], list(xs))
                 for (a, m, c), ts, xs in zip(records, tiers, shares)]

      o = h["overrides"][k]
      return HabitatView(key, named(h["computed"][k], h["computed_tiers"][k], h["computed_shares"][k]),
                         named(h["records"][k], h["tiers"][k], h["shares"][k]),
                         [areas[a] for a in o["add"]] if o is not None else [],
                         [areas[a] for a in o["remove"]] if o is not None else [], h["hidden"][k])

   def habitat_levels(self, key: str) -> list[tuple[str, str, bool, list[str]]]:
      """!An entry's habitat rolled up by the world's worlds tree: every world, region and subregion, the areas that
      sit under it (an area spanning subregions sits under their region) and whether the entry lives there (an
      area of its habitat, after its override, sits under it).
      @param key  the entry
      @return [(kind, name, lives, areas)], worlds first, then regions, then subregions; [] without a tree, a habitat
              or a compiled bestiary
      """
      result = self.compile()[0]
      view = self.habitat(key)
      if result is None or view is None or result.get("places") is None:
         return []
      places = result["places"]
      areas = [a["name"] for a in result["areas"]]
      lived = {r.area for r in view.records} if not view.hidden else set()
      out = []
      for kind in ("world", "region", "subregion"):
         for index, name in enumerate(places["names"][kind]):
            under = [areas[a] for a, p in enumerate(places["areas"]) if p is not None and p[kind] == index]
            out.append((kind, name, any(a in lived for a in under), under))
      return out

   def area_places(self) -> dict[str, str]:
      """!Where each area sits in the world's worlds tree.
      @return {area: "subregion 'x'" / "region 'y'" / "world 'z'"}; empty without a tree; an area without maps left out
      """
      result = self.compile()[0]
      if result is None or result.get("places") is None:
         return {}
      return {a["name"]: p["label"] for a, p in zip(result["areas"], result["places"]["areas"]) if p is not None}

   def area_tiers(self, key: str) -> dict[str, int | None]:
      """!The areas of an entry's habitat (after its override) with its most common tier in each.
      @param key  the entry
      @return {area name: tier index (0 the most common), or None (no tiers, or an area the override adds)}; {} when
              the bestiary does not compile, declares no habitat or hides the entry's
      """
      result = self.compile()[0]
      if result is None or result["habitat"] is None:
         return {}
      keys = [e["key"] for e in result["entries"]]
      if key not in keys:
         raise DocumentError(f"no entry {key!r}")
      k = keys.index(key)
      h = result["habitat"]
      return {result["areas"][a]["name"]: (min(ts) if ts else None)
              for (a, _m, _c), ts in zip(h["records"][k], h["tiers"][k])}

   def map_tints(self, key: str) -> dict[str, int | None]:
      """!The world's maps an entry's habitat covers (the Habitat tab's map tint), each with the entry's most common
      tier among the areas the map is in.
      @param key  the entry
      @return {map name: tier index, or None (listed without a tier)}; maps in none of its areas are left out
      """
      tiers = self.area_tiers(key)
      out: dict[str, int | None] = {}
      for a in self.areas():
         if a.get("name") not in tiers:
            continue
         t = tiers[a.get("name")]
         for m in a.get("maps", []):
            old = out.get(m)
            out[m] = t if m not in out else (old if t is None else t if old is None else min(old, t))
      return out

   def reveal_preview(self, state: str, counters: dict[str, int] | None = None,
                      entry: str | None = None) -> list[tuple[str, bool]]:
      """!What an entry in a dex state shows (the reveal rules, as the engine's shown() reads them).
      @param state     one of DEX_STATES
      @param counters  the entry's save number values by parameter name (absent: 0), or None
      @param entry     D-52: the entry whose research level the counters give (its research tasks), or None: the
                       research tasks of every entry only
      @return [(subject name, shown)] for every subject (subjects()); [] when the bestiary does not compile
      """
      if state not in DEX_STATES:
         raise DocumentError(f"unknown dex state {state!r} (one of {', '.join(DEX_STATES)})")
      result = self.compile()[0]
      if result is None:
         return []
      bc = compiler()
      params = [p["name"] for p in result["params"]]
      values = self._counter_values(result, counters)
      level = 0
      if result.get("research") is not None:   # D-52: the research level the counters give
         keys = [e["key"] for e in result["entries"]]
         if entry is not None and entry not in keys:
            raise DocumentError(f"no entry {entry!r}")
         k = keys.index(entry) if entry is not None else -1   # -1: no entry a task names
         level = bc.research_level(result["research"], bc.research_points(result["research"], k, values))
      rules = result["reveal"]["rules"] if result["reveal"] is not None else []
      seen, caught = state != DEX_STATES[0], state == DEX_STATES[-1]
      out = []
      for k, n in enumerate(params):
         out.append((n, bc.reveal_shown(rules, k, seen, caught, values, level)))
      for k, f in enumerate(result["functions"]):
         if f["kind"] != REVEAL_KIND:
            out.append((f["name"], bc.reveal_shown(rules, bc.FUNCTION_SUBJECT + k, seen, caught, values, level)))
      return out

   def held_items(self, key: str) -> list[HeldItem] | None:
      """!An entry's unowned held items (the held_items function: the battle manifest's species `unowned_items`).
      @param key  the entry
      @return its items in the draw's order, or None when the bestiary does not compile or declares no held_items
              function
      """
      result = self.compile()[0]
      if result is None or result.get("held_items") is None:
         return None
      keys = [e["key"] for e in result["entries"]]
      if key not in keys:
         raise DocumentError(f"no entry {key!r}")
      k = keys.index(key)
      h = result["held_items"]
      return [HeldItem(h["items"][i - 1], compiler().chance_text(c), share, h["out_of"])
              for (i, share), c in zip(h["records"][k], h["chances"][k])]

   def area_of_maps(self) -> dict[str, list[str]]:
      """!Each map's areas.
      @return {map name: area names} for every map of the world
      """
      out: dict[str, list[str]] = {n: [] for n in self.map_names()}
      for a in self.areas():
         for m in a.get("maps", []):
            out.setdefault(m, []).append(a.get("name"))
      return out


def _bits(names: Sequence[str], mask: int) -> list[str]:
   """!The names whose bits a mask sets.
   @param names  names by bit
   @param mask   the bits
   @return names
   """
   return [n for i, n in enumerate(names) if mask >> i & 1]


def _project_and_world(project: str | Path, world: Project | None) -> tuple[Document, Project | None]:
   """!The project manifest and its world.
   @param project  project.json, the game folder or a file in it
   @param world    the open world, or None to open it
   @return (project Document, world Project or None)
   """
   from .world import Project   # local: core.world imports many core modules
   found = codepage.find_project(project)
   if found is None:
      raise DocumentError(f"{project}: no reference/project.json in it or above it")
   if world is None:
      doc = project_core.open_project(found)
      wpath = _world_file(doc)
      if wpath is None:
         return doc, None
      world = Project.open(wpath)
   return _document(world, found, project_core.SCHEMA), world


def _world_file(project_doc: Document) -> Path | None:
   """!The world a project names.
   @param project_doc  project Document
   @return Path, or None
   """
   return project_core.game_files(project_doc).get("maps")


def _document(world: Project | None, path: Path, schema: str) -> Document:
   """!A Document of the world's (opened once and saved with it), or one of its own without a world.
   @param world   the world, or None
   @param path    resolved file
   @param schema  its schema
   @return Document
   """
   path = Path(path).resolve()
   if world is not None:
      return world._doc(path, schema)
   return Document.open(path, schema)


def bestiary_path(project_doc: Document) -> Path | None:
   """!The bestiary a project names.
   @param project_doc  project Document
   @return Path, or None
   """
   rel = project_doc.data.get(PROJECT_KEY)
   if rel is None:
      return None
   if not isinstance(rel, str) or not rel:
      raise DocumentError(f"{project_doc.path.name}: {PROJECT_KEY!r} must be a path relative to the game folder")
   return (project_core.game_folder(project_doc) / rel).resolve()


# -- names --------------------------------------------------------------------------------------------------------

def _clean(name: Any, what: str) -> str:
   """!A non-empty name.
   @param name  the name
   @param what  what it names (messages)
   @return the name, stripped
   """
   if not isinstance(name, str) or not name.strip():
      raise DocumentError(f"a {what} needs a name")
   return name.strip()


def key_for(species: str, taken: Sequence[str]) -> str:
   """!An entry key made from a species name: lower case, other characters "_", unique (key_2, ...).
   @param species  the name
   @param taken    keys in use
   @return the key
   """
   base = KEY_CHARACTERS.sub("_", species.lower()).strip("_") or NEW_ENTRY_KEY
   if base[0].isdigit():
      base = f"{NEW_ENTRY_KEY}_{base}"
   if base not in taken:
      return base
   for n in range(FIRST_KEY_SUFFIX, MAX_KEY_SUFFIX):
      if f"{base}_{n}" not in taken:
         return f"{base}_{n}"
   raise DocumentError(f"no free key for {species!r}")


def _values(data: JsonDict) -> JsonDict:
   """!The manifest's values object, created when missing.
   @param data  the manifest
   @return {entry: {name: value}} (live)
   """
   v = data.get("values")
   if not isinstance(v, dict):
      v = data["values"] = {}
   return v


def _tidy(data: JsonDict, key: str) -> None:
   """!Drops an entry's values object when it is empty.
   @param data  the manifest
   @param key   the entry
   @return None
   """
   v = _values(data)
   if key in v and not v[key]:
      del v[key]


# -- creating ------------------------------------------------------------------------------------------------------

def create(project: str | Path, world: Project | None = None, rel: str = DEFAULT_FILE, fill: bool = True) -> Bestiary:
   """!Makes a bestiary for a game and names it in its project manifest (one undo step of both): one dex of every
   entry, no parameters or areas, the habitat function when the game has a world, and an entry per species of the
   battle data (fill) or one entry.
   @param project  project.json, the game folder or a file in it
   @param world    the project's world when it is open, or None
   @param rel      the new file, relative to the game folder
   @param fill     an entry per species of the battle manifest
   @return Bestiary (unsaved: save() writes both files)
   """
   project_doc, world = _project_and_world(project, world)
   if project_doc.data.get(PROJECT_KEY) is not None:
      raise DocumentError(f"{project_doc.path.name} names a bestiary already ({project_doc.data[PROJECT_KEY]})")
   game = project_core.game_folder(project_doc)
   path = (game / rel).resolve()
   if paths.inside(path, game) is None:
      raise DocumentError(f"{rel}: the bestiary goes inside the game folder")
   if path.exists() or (world is not None and path in world._docs):
      raise DocumentError(f"{rel} exists already")
   data: JsonDict = {"schema": SCHEMA, "entries": [], "dexes": [{"name": DEFAULT_DEX_NAME, "entries": ALL}],
                     "parameters": [], "areas": [], "functions": [], "values": {}}
   if world is not None:
      data["functions"] = [{"name": DEFAULT_HABITAT_NAME, "kind": HABITAT_KIND}]
   doc = Document(data, path, SCHEMA)
   b = Bestiary(project_doc, doc, world)
   species = b.species_names() if fill else []
   taken: list[str] = []
   for s in species:
      taken.append(key_for(s, taken))
      data["entries"].append({"key": taken[-1], "species": s})
   if not data["entries"]:
      data["entries"].append({"key": f"{NEW_ENTRY_KEY}_1"})
   with group("New bestiary") as g:
      with project_doc.edit("New bestiary"):
         project_doc.data[PROJECT_KEY] = paths.relative(path, game)
      _result, error = b._compile_now()
      if error is not None:
         raise DocumentError(error)
      doc.dirty = True
      if world is not None:
         world._docs[path] = doc
         g.on_undo(lambda: world._docs.pop(path, None))
         g.on_redo(lambda: world._docs.__setitem__(path, doc))
   return b


# -- entries -------------------------------------------------------------------------------------------------------

def add_entry(b: Bestiary, key: str, species: str | None = None, index: int | None = None) -> int:
   """!Adds an entry (a dex of every entry numbers it at once; a dex with its own list does not).
   @param b        Bestiary
   @param key      its key
   @param species  its species, or None
   @param index    position (0 first), or None for the end
   @return its index
   """
   key = _clean(key, "entry")
   if key in b.entry_keys():
      raise DocumentError(f"there is an entry {key!r} already")
   with b.change(f"Add entry {key}") as d:
      e: JsonDict = {"key": key}
      if species:
         e["species"] = species
      es = d.setdefault("entries", [])
      at = len(es) if index is None else max(0, min(index, len(es)))
      es.insert(at, e)
   return at


def remove_entry(b: Bestiary, key: str) -> None:
   """!Removes an entry with its values and its place in every dex (D-52: and in the research tasks that name it; a
   task left naming none is refused by the compiler until it changes).
   @param b    Bestiary
   @param key  the entry
   @return None
   """
   b.entry(key)
   with b.change(f"Remove entry {key}") as d:
      d["entries"] = [e for e in d["entries"] if e.get("key") != key]
      for dx in b.dexes():
         if isinstance(dx.get("entries"), list):
            dx["entries"] = [k for k in dx["entries"] if k != key]
      for x in _all_tasks(d):
         if isinstance(x.get(TASK_ENTRIES), list):
            x[TASK_ENTRIES] = [k for k in x[TASK_ENTRIES] if k != key]
      _values(d).pop(key, None)


def move_entry(b: Bestiary, key: str, delta: int) -> int:
   """!Moves an entry up or down (its number in the base numbering and in every dex of all entries).
   @param b      Bestiary
   @param key    the entry
   @param delta  -1 up, 1 down
   @return its new index
   """
   keys = b.entry_keys()
   b.entry(key)
   i = keys.index(key)
   to = i + delta
   if not 0 <= to < len(keys):
      return i
   with b.change(f"Move entry {key}") as d:
      es = d["entries"]
      es[i], es[to] = es[to], es[i]
   return to


def set_entry(b: Bestiary, key: str, new_key: str | None = None, species: str | None = None,
              clear_species: bool = False) -> None:
   """!Renames an entry (its dexes and values follow) or sets its species.
   @param b              Bestiary
   @param key            the entry
   @param new_key        its new key, or None
   @param species        its new species, or None
   @param clear_species  the entry has no species
   @return None
   """
   b.entry(key)
   if new_key is not None:
      new_key = _clean(new_key, "entry")
      if new_key != key and new_key in b.entry_keys():
         raise DocumentError(f"there is an entry {new_key!r} already")
   with b.change(f"Entry {key}") as d:
      e = b.entry(key)
      if clear_species:
         e.pop("species", None)
      elif species is not None:
         e["species"] = species
      if new_key is not None and new_key != key:
         e["key"] = new_key
         for dx in b.dexes():
            if isinstance(dx.get("entries"), list):
               dx["entries"] = [new_key if k == key else k for k in dx["entries"]]
         for x in _all_tasks(d):   # D-52: the research tasks' entries
            if isinstance(x.get(TASK_ENTRIES), list):
               x[TASK_ENTRIES] = [new_key if k == key else k for k in x[TASK_ENTRIES]]
         v = _values(d)
         if key in v:
            # keep the values object's order: rebuild it with the new key in the old one's place
            d["values"] = {(new_key if k == key else k): x for k, x in v.items()}


def fill_entries(b: Bestiary) -> list[str]:
   """!Adds an entry for every species of the battle manifest that no entry has, in the manifest's order.
   @param b  Bestiary
   @return the keys added
   """
   used = {e.get("species") for e in b.entries()}
   todo = [s for s in b.species_names() if s not in used]
   if not todo:
      return []
   added: list[str] = []
   with b.change("Fill entries from the species") as d:
      taken = b.entry_keys()
      for s in todo:
         k = key_for(s, taken + added)
         added.append(k)
         d["entries"].append({"key": k, "species": s})
   return added


# -- dexes ---------------------------------------------------------------------------------------------------------

def add_dex(b: Bestiary, name: str, entries: Sequence[str] | str = ALL) -> None:
   """!Adds a dex.
   @param b        Bestiary
   @param name     its name
   @param entries  "all" or entry keys in its order
   @return None
   """
   name = _clean(name, "dex")
   with b.change(f"Add dex {name}") as d:
      if "dexes" not in d:
         d["dexes"] = [{"name": DEFAULT_DEX_NAME, "entries": ALL}]   # the compiler's default, written out
      if any(x.get("name") == name for x in d["dexes"]):
         raise DocumentError(f"there is a dex {name!r} already")
      d["dexes"].append({"name": name, "entries": entries if entries == ALL else list(entries)})


def remove_dex(b: Bestiary, name: str) -> None:
   """!Removes a dex (a bestiary keeps at least one).
   @param b     Bestiary
   @param name  the dex
   @return None
   """
   b.dex(name)
   with b.change(f"Remove dex {name}") as d:
      d["dexes"] = [x for x in d["dexes"] if x.get("name") != name]


def rename_dex(b: Bestiary, old: str, new: str) -> None:
   """!Renames a dex.
   @param b    Bestiary
   @param old  its name
   @param new  the new name
   @return None
   """
   new = _clean(new, "dex")
   b.dex(old)
   if new != old and any(x.get("name") == new for x in b.dexes()):
      raise DocumentError(f"there is a dex {new!r} already")
   with b.change(f"Rename dex {old}"):
      b.dex(old)["name"] = new


def move_dex(b: Bestiary, name: str, delta: int) -> int:
   """!Moves a dex up or down (dex numbers follow the order).
   @param b      Bestiary
   @param name   the dex
   @param delta  -1 or 1
   @return its new index
   """
   names = [x.get("name") for x in b.dexes()]
   b.dex(name)
   i = names.index(name)
   to = i + delta
   if not 0 <= to < len(names):
      return i
   with b.change(f"Move dex {name}") as d:
      d["dexes"][i], d["dexes"][to] = d["dexes"][to], d["dexes"][i]
   return to


def set_dex(b: Bestiary, name: str, entries: Sequence[str] | str) -> None:
   """!Sets the entries a dex numbers, in its order.
   @param b        Bestiary
   @param name     the dex
   @param entries  "all" or entry keys (number 1 first)
   @return None
   """
   b.dex(name)
   with b.change(f"Dex {name}"):
      b.dex(name)["entries"] = ALL if entries == ALL else list(entries)


def dex_add_entry(b: Bestiary, name: str, key: str, index: int | None = None) -> None:
   """!Adds an entry to a dex's list (a dex of every entry gets its own list first).
   @param b      Bestiary
   @param name   the dex
   @param key    the entry
   @param index  position, or None for the end
   @return None
   """
   b.entry(key)
   listed = b.dex_entries(name)
   if b.dex(name).get("entries", ALL) != ALL and key in listed:
      raise DocumentError(f"dex {name} numbers {key} already")
   listed = [k for k in listed if k != key]
   listed.insert(len(listed) if index is None else max(0, min(index, len(listed))), key)
   set_dex(b, name, listed)


def dex_remove_entry(b: Bestiary, name: str, key: str) -> None:
   """!Takes an entry out of a dex (a dex of every entry gets its own list).
   @param b     Bestiary
   @param name  the dex
   @param key   the entry
   @return None
   """
   listed = b.dex_entries(name)
   if key not in listed:
      raise DocumentError(f"dex {name} does not number {key}")
   set_dex(b, name, [k for k in listed if k != key])


def dex_move_entry(b: Bestiary, name: str, key: str, delta: int) -> int:
   """!Moves an entry up or down a dex's order.
   @param b      Bestiary
   @param name   the dex
   @param key    the entry
   @param delta  -1 or 1
   @return its new position
   """
   listed = b.dex_entries(name)
   if key not in listed:
      raise DocumentError(f"dex {name} does not number {key}")
   i = listed.index(key)
   to = i + delta
   if not 0 <= to < len(listed):
      return i
   listed[i], listed[to] = listed[to], listed[i]
   set_dex(b, name, listed)
   return to


# -- parameters ------------------------------------------------------------------------------------------------------

def _settings(kind: str, settings: JsonDict) -> JsonDict:
   """!Checks a parameter's settings against its kind (the keys the compiler allows).
   @param kind      the kind
   @param settings  {key: value}
   @return the settings
   """
   allowed = setting_keys(kind)
   unknown = sorted(k for k in settings if k not in allowed)
   if unknown:
      raise DocumentError(f"a {kind} parameter has no {', '.join(unknown)} (it takes: {', '.join(allowed)})")
   return settings


def add_param(b: Bestiary, name: str, kind: str, settings: JsonDict | None = None, index: int | None = None) -> None:
   """!Declares a parameter every entry has.
   @param b         Bestiary
   @param name      its name
   @param kind      one of kinds()
   @param settings  its kind's settings (bits, min, max, choices, flags, of, length, storage, default)
   @param index     position, or None for the end
   @return None
   """
   name = _clean(name, "parameter")
   if any(p.get("name") == name for p in b.params()):
      raise DocumentError(f"there is a parameter {name!r} already")
   decl: JsonDict = {"name": name, "kind": kind}
   decl.update(_settings(kind, dict(settings or {})))
   with b.change(f"Add parameter {name}") as d:
      ps = d.setdefault("parameters", [])
      ps.insert(len(ps) if index is None else max(0, min(index, len(ps))), decl)


def remove_param(b: Bestiary, name: str) -> int:
   """!Removes a parameter with every entry's value of it.
   @param b     Bestiary
   @param name  the parameter
   @return how many values went
   """
   b.param(name)
   n = 0
   with b.change(f"Remove parameter {name}") as d:
      d["parameters"] = [p for p in d["parameters"] if p.get("name") != name]
      _drop_subject(d, name)
      for key in list(_values(d)):
         if name in d["values"][key]:
            del d["values"][key][name]
            n += 1
         _tidy(d, key)
   return n


def rename_param(b: Bestiary, old: str, new: str) -> int:
   """!Renames a parameter; every entry's value follows.
   @param b    Bestiary
   @param old  its name
   @param new  the new name
   @return how many values followed
   """
   new = _clean(new, "parameter")
   b.param(old)
   if new == old:
      return 0
   if any(p.get("name") == new for p in b.params()):
      raise DocumentError(f"there is a parameter {new!r} already")
   n = 0
   with b.change(f"Rename parameter {old}") as d:
      b.param(old)["name"] = new
      n = _rename_value_key(d, old, new)
      _rename_subject(d, old, new)
   return n


def _rename_value_key(d: JsonDict, old: str, new: str) -> int:
   """!Renames a parameter's or function's key in every entry's values, in place.
   @param d    the manifest
   @param old  the name
   @param new  the new name
   @return how many entries had it
   """
   n = 0
   for key, given in _values(d).items():
      if isinstance(given, dict) and old in given:
         d["values"][key] = {(new if k == old else k): v for k, v in given.items()}
         n += 1
   return n


def move_param(b: Bestiary, name: str, delta: int) -> int:
   """!Moves a parameter up or down (its id and its column).
   @param b      Bestiary
   @param name   the parameter
   @param delta  -1 or 1
   @return its new index
   """
   names = [p.get("name") for p in b.params()]
   b.param(name)
   i = names.index(name)
   to = i + delta
   if not 0 <= to < len(names):
      return i
   with b.change(f"Move parameter {name}") as d:
      d["parameters"][i], d["parameters"][to] = d["parameters"][to], d["parameters"][i]
   return to


def set_param(b: Bestiary, name: str, kind: str | None = None, settings: JsonDict | None = None,
              clear_values: bool = False) -> int:
   """!Changes a parameter's kind or settings. A setting given as None goes (its default applies); a new kind
   starts from its own defaults (only the storage stays; the settings given apply). Values that no longer fit refuse
   the change (the compiler's message names the entry), unless clear_values drops them first.
   @param b             Bestiary
   @param name          the parameter
   @param kind          its new kind, or None
   @param settings      {key: value or None}
   @param clear_values  drop every entry's value of it
   @return how many values were dropped
   """
   decl = b.param(name)
   new_kind = kind or decl.get("kind")
   changes = dict(settings or {})
   _settings(new_kind, {k: v for k, v in changes.items() if v is not None})
   n = 0
   with b.change(f"Parameter {name}") as d:
      decl = b.param(name)
      if new_kind != decl.get("kind"):
         # another kind starts from its own defaults: a setting means something else there (a text's max)
         for k in [k for k in decl if k not in DECLARATION_KEYS and k not in KEPT_SETTINGS]:
            del decl[k]
         decl["kind"] = new_kind
      for k, v in changes.items():
         if v is None:
            decl.pop(k, None)
         else:
            decl[k] = v
      if clear_values:
         for key in list(_values(d)):
            if name in d["values"][key]:
               del d["values"][key][name]
               n += 1
            _tidy(d, key)
   return n


# -- values ----------------------------------------------------------------------------------------------------------

def set_value(b: Bestiary, key: str, param: str, value: Any) -> None:
   """!Sets an entry's value of a parameter (None: the entry leaves it out, so it takes the default).
   @param b      Bestiary
   @param key    the entry
   @param param  the parameter
   @param value  the value as the manifest holds it, or None
   @return None
   """
   b.entry(key)
   b.param(param)
   with b.change(f"{key} {param}") as d:
      v = _values(d)
      if value is None:
         if key in v:
            v[key].pop(param, None)
            _tidy(d, key)
         return
      v.setdefault(key, {})[param] = value


def split_names(text: str, separator: str = LIST_SEPARATOR) -> list[str]:
   """!"a, b" to ["a", "b"] ("" and "-" to []).
   @param text       text
   @param separator  between the names
   @return names
   """
   if text.strip() in ("", NONE_TEXT):
      return []
   return [t.strip() for t in text.split(separator) if t.strip()]


def _scalar(kind: str, text: str) -> Any:
   """!One value of a scalar kind from text.
   @param kind  the kind
   @param text  text
   @return the value as the manifest holds it
   """
   if kind == "number":
      try:
         return int(text.strip(), 0)
      except ValueError:
         raise DocumentError(f"a number, got {text!r}") from None
   if kind == "flags":
      return split_names(text, FLAG_ITEM_SEPARATOR if FLAG_ITEM_SEPARATOR in text else LIST_SEPARATOR)
   return text.strip()


def parse_value(decl: JsonDict, text: str) -> Any:
   """!A value typed on the command line or in a table cell, for a parameter's kind: a number (decimal or 0x), a
   text as it is, a choice, a species or an area by name, flags as "a, b", a list as "1, 2" (a list of flags: "a+b,
   c").
   @param decl  the parameter's declaration
   @param text  the text
   @return the value as the manifest holds it
   """
   kind = decl.get("kind")
   if kind == "text":
      return text
   if kind == "list":
      of = decl.get("of")
      if of == "flags":
         return [split_names(item, FLAG_ITEM_SEPARATOR) for item in split_names(text)]
      return [_scalar(of, item) for item in split_names(text)]
   return _scalar(kind, text)


def format_value(decl: JsonDict, value: Any) -> str:
   """!A value as text (parse_value() reads it back).
   @param decl   the parameter's declaration
   @param value  the value as the manifest holds it, or None
   @return text ("" for None)
   """
   if value is None:
      return ""
   kind = decl.get("kind")
   if kind == "flags":
      return f"{LIST_SEPARATOR} ".join(value) if isinstance(value, list) else str(value)
   if kind == "list" and isinstance(value, list):
      if decl.get("of") == "flags":
         return f"{LIST_SEPARATOR} ".join(FLAG_ITEM_SEPARATOR.join(v) if isinstance(v, list) else str(v)
                                          for v in value)
      return f"{LIST_SEPARATOR} ".join(str(v) for v in value)
   return str(value)


def shown_value(b: Bestiary, key: str, param: str) -> str:
   """!An entry's value as the table shows it: the given one, else "(default)" text from the compiler's result.
   @param b      Bestiary
   @param key    the entry
   @param param  the parameter
   @return text
   """
   decl = b.param(param)
   given = b.value(key, param)
   if given is not None:
      return format_value(decl, given)
   d = decl.get("default")
   return f"({format_value(decl, d)})" if d is not None else ""


# -- areas -----------------------------------------------------------------------------------------------------------

def add_area(b: Bestiary, name: str, maps: Sequence[str] = ()) -> None:
   """!Adds an area.
   @param b     Bestiary
   @param name  its name
   @param maps  the world's maps it groups
   @return None
   """
   name = _clean(name, "area")
   if name in b.area_names():
      raise DocumentError(f"there is an area {name!r} already")
   with b.change(f"Add area {name}") as d:
      d.setdefault("areas", []).append({"name": name, "maps": list(maps)})


def _area_users(b: Bestiary, name: str) -> list[str]:
   """!The values of area parameters naming an area.
   @param b     Bestiary
   @param name  the area
   @return "entry param" per value
   """
   out = []
   area_params = [p.get("name") for p in b.params()
                  if p.get("kind") == "area" or (p.get("kind") == "list" and p.get("of") == "area")]
   for key, given in (b.data.get("values") or {}).items():
      for p in area_params:
         v = given.get(p) if isinstance(given, dict) else None
         if v == name or (isinstance(v, list) and name in v):
            out.append(f"{key} {p}")
   for p in b.params():
      if p.get("name") in area_params and (p.get("default") == name or
                                           (isinstance(p.get("default"), list) and name in p["default"])):
         out.append(f"parameter {p.get('name')} default")
   return out


def remove_area(b: Bestiary, name: str) -> None:
   """!Removes an area; the habitat overrides naming it drop it; refused while an area parameter's value names it.
   @param b     Bestiary
   @param name  the area
   @return None
   """
   b.area(name)
   users = _area_users(b, name)
   if users:
      raise DocumentError(f"area {name!r} is still used by: {', '.join(users)}")
   fn = b.habitat_name()
   with b.change(f"Remove area {name}") as d:
      d["areas"] = [a for a in d["areas"] if a.get("name") != name]
      for key in list(_values(d)):
         o = d["values"][key].get(fn) if fn else None
         if isinstance(o, dict):
            for k in (OVERRIDE_ADD, OVERRIDE_REMOVE):
               if isinstance(o.get(k), list):
                  o[k] = [a for a in o[k] if a != name]
            _tidy_override(d, key, fn)


def rename_area(b: Bestiary, old: str, new: str) -> int:
   """!Renames an area; the values of area parameters, their defaults and the habitat overrides follow.
   @param b    Bestiary
   @param old  its name
   @param new  the new name
   @return how many places followed
   """
   new = _clean(new, "area")
   b.area(old)
   if new == old:
      return 0
   if new in b.area_names():
      raise DocumentError(f"there is an area {new!r} already")
   area_params = [p.get("name") for p in b.params()
                  if p.get("kind") == "area" or (p.get("kind") == "list" and p.get("of") == "area")]
   fn = b.habitat_name()
   n = 0

   def swap(v: Any) -> Any:
      """!A value with the area renamed.
      @param v  a name or a list of names
      @return the value
      """
      nonlocal n
      if v == old:
         n += 1
         return new
      if isinstance(v, list) and old in v:
         n += 1
         return [new if x == old else x for x in v]
      return v

   with b.change(f"Rename area {old}") as d:
      b.area(old)["name"] = new
      for p in b.params():
         if p.get("name") in area_params and "default" in p:
            p["default"] = swap(p["default"])
      for given in _values(d).values():
         if not isinstance(given, dict):
            continue
         for pname in area_params:
            if pname in given:
               given[pname] = swap(given[pname])
         o = given.get(fn) if fn else None
         if isinstance(o, dict):
            for k in (OVERRIDE_ADD, OVERRIDE_REMOVE):
               if k in o:
                  o[k] = swap(o[k])
   return n


def move_area(b: Bestiary, name: str, delta: int) -> int:
   """!Moves an area up or down (its index, BESTIARY_AREA_ ids).
   @param b      Bestiary
   @param name   the area
   @param delta  -1 or 1
   @return its new index
   """
   names = b.area_names()
   b.area(name)
   i = names.index(name)
   to = i + delta
   if not 0 <= to < len(names):
      return i
   with b.change(f"Move area {name}") as d:
      d["areas"][i], d["areas"][to] = d["areas"][to], d["areas"][i]
   return to


def set_area_maps(b: Bestiary, name: str, maps: Sequence[str]) -> None:
   """!Sets the maps an area groups.
   @param b     Bestiary
   @param name  the area
   @param maps  the world's map names
   @return None
   """
   b.area(name)
   with b.change(f"Area {name} maps"):
      b.area(name)["maps"] = list(dict.fromkeys(maps))


def set_area_map(b: Bestiary, name: str, map_name: str, on: bool) -> None:
   """!Puts a map in an area or takes it out.
   @param b         Bestiary
   @param name      the area
   @param map_name  the map
   @param on        True to put it in
   @return None
   """
   maps = list(b.area(name).get("maps", []))
   if on and map_name not in maps:
      maps.append(map_name)
   elif not on:
      maps = [m for m in maps if m != map_name]
   set_area_maps(b, name, maps)


# -- functions -----------------------------------------------------------------------------------------------------

def add_function(b: Bestiary, name: str, kind: str = HABITAT_KIND) -> None:
   """!Declares a function the engine computes (the habitat).
   @param b     Bestiary
   @param name  its name
   @param kind  one of function_kinds()
   @return None
   """
   name = _clean(name, "function")
   decl: JsonDict = {"name": name, "kind": kind}
   if kind == REVEAL_KIND:
      decl[RULES_KEY] = []   # every subject shown until a rule names it
   if kind == RESEARCH_KIND:
      decl[TASKS_KEY] = []   # D-52: no task and no level yet (everything at level 0)
      decl[LEVELS_KEY] = []
   with b.change(f"Add function {name}") as d:
      d.setdefault("functions", []).append(decl)


def remove_function(b: Bestiary, name: str) -> int:
   """!Removes a function with the entries' overrides of it.
   @param b     Bestiary
   @param name  the function
   @return how many overrides went
   """
   if name not in [f.get("name") for f in b.functions()]:
      raise DocumentError(f"no function {name!r}")
   n = 0
   with b.change(f"Remove function {name}") as d:
      d["functions"] = [f for f in d["functions"] if f.get("name") != name]
      _drop_subject(d, name)
      for key in list(_values(d)):
         if name in d["values"][key]:
            del d["values"][key][name]
            n += 1
         _tidy(d, key)
   return n


def rename_function(b: Bestiary, old: str, new: str) -> int:
   """!Renames a function; the entries' overrides follow.
   @param b    Bestiary
   @param old  its name
   @param new  the new name
   @return how many overrides followed
   """
   new = _clean(new, "function")
   f = next((f for f in b.functions() if f.get("name") == old), None)
   if f is None:
      raise DocumentError(f"no function {old!r}")
   with b.change(f"Rename function {old}") as d:
      next(f for f in d["functions"] if f.get("name") == old)["name"] = new
      _rename_subject(d, old, new)
      return _rename_value_key(d, old, new)


# -- habitat overrides ---------------------------------------------------------------------------------------------

def _habitat_fn(b: Bestiary) -> str:
   """!The habitat function's name.
   @param b  Bestiary
   @return the name
   @throws DocumentError when there is none
   """
   fn = b.habitat_name()
   if fn is None:
      raise DocumentError("the bestiary declares no habitat function (`bestiary PROJECT function add habitat`)")
   return fn


def _tidy_override(d: JsonDict, key: str, fn: str) -> None:
   """!Drops an override's empty lists and false hidden, and the override when nothing is left.
   @param d    the manifest
   @param key  the entry
   @param fn   the habitat function
   @return None
   """
   given = _values(d).get(key)
   o = given.get(fn) if isinstance(given, dict) else None
   if not isinstance(o, dict):
      return
   for k in (OVERRIDE_ADD, OVERRIDE_REMOVE):
      if k in o and not o[k]:
         del o[k]
   if o.get(OVERRIDE_HIDDEN) is False:
      del o[OVERRIDE_HIDDEN]
   if not o:
      del given[fn]
   _tidy(d, key)


def override(b: Bestiary, key: str) -> JsonDict:
   """!An entry's habitat override as the manifest gives it.
   @param b    Bestiary
   @param key  the entry
   @return {"add": [...], "remove": [...], "hidden": bool} (empty lists and False when it gives none)
   """
   o = b.value(key, _habitat_fn(b)) or {}
   return {OVERRIDE_ADD: list(o.get(OVERRIDE_ADD, [])), OVERRIDE_REMOVE: list(o.get(OVERRIDE_REMOVE, [])),
           OVERRIDE_HIDDEN: bool(o.get(OVERRIDE_HIDDEN, False))}


def set_override(b: Bestiary, key: str, add: Sequence[str] | None = None, remove: Sequence[str] | None = None,
                 clear: Sequence[str] = (), hidden: bool | None = None) -> JsonDict:
   """!Changes an entry's habitat override: areas it adds (gifts, events, roaming), areas it takes out of the computed
   habitat, areas it no longer mentions, and whether the habitat is hidden.
   @param b       Bestiary
   @param key     the entry
   @param add     areas to add (each leaves the remove list)
   @param remove  areas to take out (each leaves the add list)
   @param clear   areas the override no longer mentions
   @param hidden  True / False, or None to keep it
   @return the override afterwards (override())
   """
   fn = _habitat_fn(b)
   b.entry(key)
   o = override(b, key)
   for a in [*(add or []), *(remove or []), *clear]:
      b.area(a)
   for a in add or []:
      o[OVERRIDE_REMOVE] = [x for x in o[OVERRIDE_REMOVE] if x != a]
      if a not in o[OVERRIDE_ADD]:
         o[OVERRIDE_ADD].append(a)
   for a in remove or []:
      o[OVERRIDE_ADD] = [x for x in o[OVERRIDE_ADD] if x != a]
      if a not in o[OVERRIDE_REMOVE]:
         o[OVERRIDE_REMOVE].append(a)
   for a in clear:
      o[OVERRIDE_ADD] = [x for x in o[OVERRIDE_ADD] if x != a]
      o[OVERRIDE_REMOVE] = [x for x in o[OVERRIDE_REMOVE] if x != a]
   if hidden is not None:
      o[OVERRIDE_HIDDEN] = hidden
   with b.change(f"{key} habitat") as d:
      _values(d).setdefault(key, {})[fn] = copy.deepcopy(o)
      _tidy_override(d, key, fn)
   return override(b, key)


# -- spawn-rarity tiers --------------------------------------------------------------------------------------------

def parse_share(text: str) -> Any:
   """!A tier's least share as the manifest writes it, from a text field or the command line: "20%" and "1/5" stay
   texts, a plain number ("0.2", "0", "1") becomes a number.
   @param text  the text
   @return a text or a number (the compiler checks it)
   """
   t = text.strip()
   if not t:
      raise DocumentError("a tier needs a min: the least share of a table, e.g. 20%, 1/5, 0.2 or 0")
   try:
      v = json.loads(t)
   except ValueError:
      return t
   return v if isinstance(v, (int, float)) and not isinstance(v, bool) else t


def format_share(value: Any) -> str:
   """!A tier's least share as a text field shows it.
   @param value  the manifest's value
   @return its text
   """
   return value if isinstance(value, str) else json.dumps(value)


def percent(share: Fraction) -> str:
   """!A share as a percentage ("33.3%", "100%").
   @param share  0 to 1
   @return text
   """
   return f"{float(share) * PERCENT:.{PERCENT_DIGITS}f}".rstrip("0").rstrip(".") + "%"


def _tiers_of(d: JsonDict, fn: str) -> list[JsonDict]:
   """!The habitat function's tier list in the manifest, created when missing.
   @param d   the manifest
   @param fn  the habitat function's name
   @return the list (live)
   """
   f = next(f for f in d["functions"] if f.get("name") == fn)
   if not isinstance(f.get(TIERS_KEY), list):
      f[TIERS_KEY] = []
   return f[TIERS_KEY]


def _tidy_tiers(d: JsonDict, fn: str) -> None:
   """!Drops an empty tier list (no tiers).
   @param d   the manifest
   @param fn  the habitat function
   @return None
   """
   f = next(f for f in d["functions"] if f.get("name") == fn)
   if f.get(TIERS_KEY) == []:
      del f[TIERS_KEY]


def _tier_index(b: Bestiary, name: str) -> int:
   """!A tier's position.
   @param b     Bestiary
   @param name  the tier
   @return its index
   """
   names = [t.get("name") for t in b.tiers()]
   if name not in names:
      raise DocumentError(f"no tier {name!r} (tiers: {', '.join(map(str, names)) or 'none'})")
   return names.index(name)


def add_tier(b: Bestiary, name: str, minimum: Any, index: int | None = None) -> None:
   """!Adds a spawn-rarity tier to the habitat (most common first: its min must stay below the tier before's).
   @param b        Bestiary
   @param name     its name
   @param minimum  the least share of a table it needs ("20%", "1/5", 0.2, 0)
   @param index    its position (None: the end, the rarest)
   @return None
   """
   fn = _habitat_fn(b)
   name = _clean(name, "tier")
   if name in [t.get("name") for t in b.tiers()]:
      raise DocumentError(f"there is a tier {name!r} already")
   with b.change(f"Add tier {name}") as d:
      tiers = _tiers_of(d, fn)
      tiers.insert(len(tiers) if index is None else max(0, min(index, len(tiers))), {"name": name, TIER_MIN: minimum})


def remove_tier(b: Bestiary, name: str) -> None:
   """!Removes a tier (the last one going leaves the habitat without tiers).
   @param b     Bestiary
   @param name  the tier
   @return None
   """
   fn = _habitat_fn(b)
   k = _tier_index(b, name)
   with b.change(f"Remove tier {name}") as d:
      del _tiers_of(d, fn)[k]
      _tidy_tiers(d, fn)


def set_tier(b: Bestiary, name: str, new_name: str | None = None, minimum: Any = None) -> None:
   """!Renames a tier or changes its least share.
   @param b         Bestiary
   @param name      the tier
   @param new_name  its new name, or None
   @param minimum   its new min, or None
   @return None
   """
   fn = _habitat_fn(b)
   k = _tier_index(b, name)
   if new_name is not None:
      new_name = _clean(new_name, "tier")
      if new_name != name and new_name in [t.get("name") for t in b.tiers()]:
         raise DocumentError(f"there is a tier {new_name!r} already")
   with b.change(f"Tier {name}") as d:
      t = _tiers_of(d, fn)[k]
      if new_name is not None:
         t["name"] = new_name
      if minimum is not None:
         t[TIER_MIN] = minimum


def move_tier(b: Bestiary, name: str, delta: int) -> int:
   """!Moves a tier up (more common) or down.
   @param b      Bestiary
   @param name   the tier
   @param delta  -1 up, 1 down
   @return its new index
   """
   fn = _habitat_fn(b)
   k = _tier_index(b, name)
   to = max(0, min(k + delta, len(b.tiers()) - 1))
   if to != k:
      with b.change(f"Move tier {name}") as d:
         tiers = _tiers_of(d, fn)
         tiers.insert(to, tiers.pop(k))
   return to


def clear_tiers(b: Bestiary) -> int:
   """!Takes every tier away (the habitat's records have none).
   @param b  Bestiary
   @return how many went
   """
   fn = _habitat_fn(b)
   n = len(b.tiers())
   if n:
      with b.change("Clear tiers") as d:
         next(f for f in d["functions"] if f.get("name") == fn).pop(TIERS_KEY, None)
   return n


# -- reveal rules ----------------------------------------------------------------------------------------------------

def _reveal_fn(b: Bestiary) -> str:
   """!The reveal function's name.
   @param b  Bestiary
   @return the name
   @throws DocumentError when there is none
   """
   f = b.reveal_function()
   if f is None:
      raise DocumentError("the bestiary declares no reveal function (`bestiary PROJECT function add reveal --kind "
                          "reveal`)")
   return f.get("name")


def _rules_of(d: JsonDict, fn: str) -> list[JsonDict]:
   """!The reveal function's rule list in the manifest, created when missing.
   @param d   the manifest
   @param fn  the reveal function's name
   @return the list (live)
   """
   f = next(f for f in d["functions"] if f.get("name") == fn)
   if not isinstance(f.get(RULES_KEY), list):
      f[RULES_KEY] = []
   return f[RULES_KEY]


def parse_when(text: str) -> Any:
   """!A rule's condition from a text field or the command line: "seen", "caught", "COUNTER>=N" or (D-52)
   "research_level>=N", several joined with "," (all must hold).
   @param text  the text
   @return the manifest's "when": a word, a counter object, or a list of them
   """
   conds: list[Any] = []
   for part in split_names(text):
      if AT_LEAST_MARK in part:
         name, _, n = part.partition(AT_LEAST_MARK)
         try:
            least = int(n.strip(), 0)
         except ValueError:
            raise DocumentError(f"{part!r}: COUNTER{AT_LEAST_MARK}N takes a whole number") from None
         if name.strip() == RESEARCH_LEVEL:   # D-52: the entry's research level
            conds.append({RESEARCH_LEVEL: least})
            continue
         conds.append({COUNTER_PARAM: name.strip(), COUNTER_AT_LEAST: least})
      elif part in WHEN_WORDS:
         conds.append(part)
      else:
         raise DocumentError(f"{part!r}: a condition is {', '.join(WHEN_WORDS)}, COUNTER{AT_LEAST_MARK}N or "
                             f"{RESEARCH_LEVEL}{AT_LEAST_MARK}N")
   if not conds:
      raise DocumentError(f"a rule needs a condition: {', '.join(WHEN_WORDS)} or COUNTER{AT_LEAST_MARK}N")
   return conds[0] if len(conds) == 1 else conds


def format_when(when: Any) -> str:
   """!A rule's condition as parse_when() reads it.
   @param when  the manifest's "when"
   @return text
   """
   out = []
   for c in when if isinstance(when, list) else [when]:
      if isinstance(c, dict) and RESEARCH_LEVEL in c:
         out.append(f"{RESEARCH_LEVEL}{AT_LEAST_MARK}{c.get(RESEARCH_LEVEL)}")
      elif isinstance(c, dict):
         out.append(f"{c.get(COUNTER_PARAM)}{AT_LEAST_MARK}{c.get(COUNTER_AT_LEAST)}")
      else:
         out.append(str(c))
   return f"{LIST_SEPARATOR} ".join(out)


def _check_rule(b: Bestiary, params: Sequence[str]) -> list[str]:
   """!A rule's subjects, checked against the bestiary's.
   @param b       Bestiary
   @param params  the names
   @return them as a list
   """
   known = b.subjects()
   for n in params:
      if n not in known:
         raise DocumentError(f"no parameter or function {n!r} (a rule shows: {', '.join(map(str, known)) or 'none'})")
   if not params:
      raise DocumentError("a rule shows at least one parameter or function")
   return list(params)


def add_rule(b: Bestiary, params: Sequence[str], when: Any, index: int | None = None) -> int:
   """!Adds a reveal rule: its parameters and functions show when its condition holds.
   @param b       Bestiary
   @param params  what it shows
   @param when    its condition ("seen", "caught", {"param", "at_least"} or a list of them: parse_when())
   @param index   its position (None: the end)
   @return its index
   """
   fn = _reveal_fn(b)
   rule = {RULE_PARAMS: _check_rule(b, params), RULE_WHEN: copy.deepcopy(when)}
   with b.change("Add reveal rule") as d:
      rules = _rules_of(d, fn)
      at = len(rules) if index is None else max(0, min(index, len(rules)))
      rules.insert(at, rule)
   return at


def _rule_index(b: Bestiary, index: int) -> int:
   """!A rule's index, checked.
   @param b      Bestiary
   @param index  0 first
   @return it
   """
   n = len(b.reveal_rules())
   if not 0 <= index < n:
      raise DocumentError(f"no reveal rule {index + 1} (the reveal has {n})")
   return index


def remove_rule(b: Bestiary, index: int) -> None:
   """!Removes a reveal rule.
   @param b      Bestiary
   @param index  0 first
   @return None
   """
   fn = _reveal_fn(b)
   k = _rule_index(b, index)
   with b.change("Remove reveal rule") as d:
      del _rules_of(d, fn)[k]


def set_rule(b: Bestiary, index: int, params: Sequence[str] | None = None, when: Any = None) -> None:
   """!Changes a reveal rule's parameters or condition.
   @param b       Bestiary
   @param index   0 first
   @param params  what it shows now, or None to keep them
   @param when    its condition now, or None to keep it
   @return None
   """
   fn = _reveal_fn(b)
   k = _rule_index(b, index)
   checked = _check_rule(b, params) if params is not None else None
   with b.change("Reveal rule") as d:
      rule = _rules_of(d, fn)[k]
      if checked is not None:
         rule[RULE_PARAMS] = checked
      if when is not None:
         rule[RULE_WHEN] = copy.deepcopy(when)


def move_rule(b: Bestiary, index: int, delta: int) -> int:
   """!Moves a reveal rule up or down (the order is only the manifest's: rules naming one subject are alternatives).
   @param b      Bestiary
   @param index  0 first
   @param delta  -1 up, 1 down
   @return its new index
   """
   fn = _reveal_fn(b)
   k = _rule_index(b, index)
   to = max(0, min(k + delta, len(b.reveal_rules()) - 1))
   if to != k:
      with b.change("Move reveal rule") as d:
         rules = _rules_of(d, fn)
         rules.insert(to, rules.pop(k))
   return to


def _all_tasks(d: JsonDict) -> list[JsonDict]:
   """!D-52: every research task of a manifest (live).
   @param d  the manifest
   @return the tasks
   """
   out = []
   for f in d.get("functions") or []:
      if isinstance(f, dict) and f.get("kind") == RESEARCH_KIND and isinstance(f.get(TASKS_KEY), list):
         out += [x for x in f[TASKS_KEY] if isinstance(x, dict)]
   return out


def _rename_subject(d: JsonDict, old: str, new: str) -> None:
   """!A renamed parameter or function follows into the reveal rules (what they show, the counters they read) and
   (D-52) into the research tasks' counters.
   @param d    the manifest
   @param old  its name
   @param new  the new name
   @return None
   """
   for f in d.get("functions") or []:
      if not isinstance(f, dict) or f.get("kind") != REVEAL_KIND or not isinstance(f.get(RULES_KEY), list):
         continue
      for r in f[RULES_KEY]:
         if not isinstance(r, dict):
            continue
         if isinstance(r.get(RULE_PARAMS), list):
            r[RULE_PARAMS] = [new if n == old else n for n in r[RULE_PARAMS]]
         when = r.get(RULE_WHEN)
         for c in when if isinstance(when, list) else [when]:
            if isinstance(c, dict) and c.get(COUNTER_PARAM) == old:
               c[COUNTER_PARAM] = new
            if isinstance(c, dict) and RESEARCH_LEVEL in c and c.get("research") == old:
               c["research"] = new   # D-52: a research_level condition naming the research function
   for x in _all_tasks(d):   # D-52: the research tasks' counters
      if x.get(TASK_COUNTER) == old:
         x[TASK_COUNTER] = new


def _drop_subject(d: JsonDict, name: str) -> None:
   """!A removed parameter or function leaves the reveal rules that show it (a rule left showing nothing goes); a
   counter condition on it stays, so the compiler refuses the removal until the rule changes.
   @param d     the manifest
   @param name  its name
   @return None
   """
   for f in d.get("functions") or []:
      if not isinstance(f, dict) or f.get("kind") != REVEAL_KIND or not isinstance(f.get(RULES_KEY), list):
         continue
      kept = []
      for r in f[RULES_KEY]:
         if isinstance(r, dict) and isinstance(r.get(RULE_PARAMS), list) and name in r[RULE_PARAMS]:
            r[RULE_PARAMS] = [n for n in r[RULE_PARAMS] if n != name]
            if not r[RULE_PARAMS]:
               continue
         kept.append(r)
      f[RULES_KEY] = kept


# -- research ---------------------------------------------------------------------------------------------------------

def task_events() -> list[str]:
   """!D-52: what may raise a research task's counter (the compiler's TASK_EVENTS).
   @return words
   """
   return list(compiler().TASK_EVENTS)


def _research_fn(b: Bestiary) -> str:
   """!D-52: the research function's name.
   @param b  Bestiary
   @return the name
   @throws DocumentError when there is none
   """
   f = b.research_function()
   if f is None:
      raise DocumentError("the bestiary declares no research function (`bestiary PROJECT function add research "
                          "--kind research`)")
   return f.get("name")


def _tasks_of(d: JsonDict, fn: str) -> list[JsonDict]:
   """!D-52: the research function's task list in the manifest, created when missing.
   @param d   the manifest
   @param fn  the research function's name
   @return the list (live)
   """
   f = next(f for f in d["functions"] if f.get("name") == fn)
   if not isinstance(f.get(TASKS_KEY), list):
      f[TASKS_KEY] = []
   return f[TASKS_KEY]


def parse_numbers(text: str, what: str) -> list[int]:
   """!D-52: whole numbers from a text field or the command line ("1, 2, 5").
   @param text  the text
   @param what  what they are (messages)
   @return the numbers
   """
   try:
      return [int(x, 0) for x in split_names(text)]
   except ValueError:
      raise DocumentError(f"{what}: whole numbers joined with ',', got {text!r}") from None


def parse_points(text: str) -> int | list[int]:
   """!D-52: a task's points: one number for every step, or one per step ("10" or "10, 20").
   @param text  the text
   @return a number or a list
   """
   numbers = parse_numbers(text, "points")
   if not numbers:
      raise DocumentError("points: a number, or one number per step")
   return numbers[0] if len(numbers) == 1 else numbers


def format_numbers(value: Any) -> str:
   """!D-52: a number or a list of numbers as parse_numbers() reads it.
   @param value  the manifest's value
   @return text
   """
   items = value if isinstance(value, list) else [] if value is None else [value]
   return f"{LIST_SEPARATOR} ".join(str(x) for x in items)


def _task_decl(name: str, event: str, counter: str, steps: Sequence[int], points: int | Sequence[int],
               move: str | None, entries: Sequence[str] | None) -> JsonDict:
   """!D-52: a task's manifest object (the optional keys only when given).
   @param name     its name
   @param event    what raises it (task_events())
   @param counter  its counter
   @param steps    the counter's values
   @param points   per step, or one per step
   @param move     move_used: the move, or None (any)
   @param entries  the entries it is one of, or None (every entry)
   @return the object
   """
   decl: JsonDict = {"name": name, TASK_EVENT: event, TASK_COUNTER: counter, TASK_STEPS: list(steps),
                     TASK_POINTS: list(points) if isinstance(points, (list, tuple)) else points}
   if move:
      decl[TASK_MOVE] = move
   if entries:
      decl[TASK_ENTRIES] = list(entries)
   return decl


def add_task(b: Bestiary, name: str, event: str, counter: str, steps: Sequence[int], points: int | Sequence[int],
             move: str | None = None, entries: Sequence[str] | None = None, index: int | None = None) -> int:
   """!D-52: adds a research task: the event raises the entry's counter, each step reached gives its points.
   @param b        Bestiary
   @param name     its name (unique)
   @param event    what raises it (task_events())
   @param counter  a save number parameter
   @param steps    the counter's values, rising
   @param points   per step, or one per step
   @param move     move_used: a battle move, or None (any move)
   @param entries  the entries it is one of, or None (every entry)
   @param index    its position (None: the end)
   @return its index
   """
   fn = _research_fn(b)
   name = _clean(name, "task")
   if name in b.task_names():
      raise DocumentError(f"there is a research task {name!r} already")
   decl = _task_decl(name, event, counter, steps, points, move, entries)
   with b.change(f"Add research task {name}") as d:
      tasks = _tasks_of(d, fn)
      at = len(tasks) if index is None else max(0, min(index, len(tasks)))
      tasks.insert(at, decl)
   return at


def remove_task(b: Bestiary, name: str) -> None:
   """!D-52: removes a research task (its counter stays: a parameter of its own).
   @param b     Bestiary
   @param name  the task
   @return None
   """
   fn = _research_fn(b)
   b.task(name)
   with b.change(f"Remove research task {name}") as d:
      f = next(f for f in d["functions"] if f.get("name") == fn)
      f[TASKS_KEY] = [x for x in _tasks_of(d, fn) if not (isinstance(x, dict) and x.get("name") == name)]


def set_task(b: Bestiary, name: str, new_name: str | None = None, event: str | None = None,
             counter: str | None = None, steps: Sequence[int] | None = None,
             points: int | Sequence[int] | None = None, move: str | None = None,
             entries: Sequence[str] | None = None) -> None:
   """!D-52: changes a research task (None keeps a part; move "" or entries [] takes the optional one away).
   @param b         Bestiary
   @param name      the task
   @param new_name  its new name, or None
   @param event     what raises it now, or None
   @param counter   its counter now, or None
   @param steps     its steps now, or None
   @param points    its points now, or None
   @param move      its move now ("": any move), or None
   @param entries   its entries now ([]: every entry), or None
   @return None
   """
   b.task(name)
   if new_name is not None:
      new_name = _clean(new_name, "task")
      if new_name != name and new_name in b.task_names():
         raise DocumentError(f"there is a research task {new_name!r} already")
   with b.change(f"Research task {name}"):
      x = b.task(name)
      if new_name is not None:
         x["name"] = new_name
      for key, value in ((TASK_EVENT, event), (TASK_COUNTER, counter)):
         if value is not None:
            x[key] = value
      if steps is not None:
         x[TASK_STEPS] = list(steps)
      if points is not None:
         x[TASK_POINTS] = list(points) if isinstance(points, (list, tuple)) else points
      if move is not None:
         if move:
            x[TASK_MOVE] = move
         else:
            x.pop(TASK_MOVE, None)
      if entries is not None:
         if entries:
            x[TASK_ENTRIES] = list(entries)
         else:
            x.pop(TASK_ENTRIES, None)


def move_task(b: Bestiary, name: str, delta: int) -> int:
   """!D-52: moves a research task up or down (BESTIARY_TASK_* follow the order).
   @param b      Bestiary
   @param name   the task
   @param delta  -1 up, 1 down
   @return its new index
   """
   fn = _research_fn(b)
   b.task(name)
   names = b.task_names()
   k = names.index(name)
   to = max(0, min(k + delta, len(names) - 1))
   if to != k:
      with b.change(f"Move research task {name}") as d:
         tasks = _tasks_of(d, fn)
         tasks.insert(to, tasks.pop(k))
   return to


def set_levels(b: Bestiary, levels: Sequence[int]) -> None:
   """!D-52: the points each research level needs (rising; [] none).
   @param b       Bestiary
   @param levels  the points of level 1, 2, ...
   @return None
   """
   fn = _research_fn(b)
   with b.change("Research levels") as d:
      next(f for f in d["functions"] if f.get("name") == fn)[LEVELS_KEY] = list(levels)


def move_uses(data: JsonDict, where: str, name: str, new: str | None = None) -> list[str]:
   """!D-52: finds (and with new, renames, in place: call inside the Document's edit()) the research tasks of a
   bestiary manifest naming a battle move.
   @param data   the manifest
   @param where  its file's name (labels)
   @param name   the move
   @param new    its new name, or None to only look
   @return "FILE: research task NAME" per place
   """
   found = []
   for x in _all_tasks(data):
      if x.get(TASK_MOVE) == name:
         found.append(f"{where}: research task {x.get('name')}")
         if new is not None:
            x[TASK_MOVE] = new
   return found


def follow_moves(project: BattleProject | None, name: str, new: str | None, label: str) -> list[str]:
   """!D-52: the game's bestiary research tasks naming a battle move; with new, renames them in the bestiary opened as
   one of the battle project's followers (as follow_species()).
   @param project  BattleProject, or None (nothing to follow)
   @param name     the move
   @param new      its new name, or None to only look (a removal is refused while a task names it)
   @param label    undo label
   @return the places
   """
   if project is None or name == new:
      return []
   path = battle_bestiary(project)
   if path is None:
      return []
   doc = project.follower(path, SCHEMA)
   if new is None or not move_uses(doc.data, path.name, name):
      return move_uses(doc.data, path.name, name)
   with doc.edit(label):
      return move_uses(doc.data, path.name, name, new)


# -- renames elsewhere -------------------------------------------------------------------------------------------------

def _species_params(data: JsonDict) -> list[str]:
   """!The parameters whose values name species.
   @param data  the manifest
   @return names
   """
   return [p.get("name") for p in data.get("parameters") or [] if isinstance(p, dict) and
           (p.get("kind") == "species" or (p.get("kind") == "list" and p.get("of") == "species"))]


def species_uses(data: JsonDict, where: str, name: str, new: str | None = None) -> list[str]:
   """!Finds (and with new, renames, in place: call inside the Document's edit()) the places of a bestiary manifest
   naming a species: the entries, the values and defaults of species parameters.
   @param data   the manifest
   @param where  its file's name (labels)
   @param name   the species
   @param new    its new name, or None to only look
   @return "FILE: entry KEY" / "FILE: KEY PARAM" per place
   """
   found = []
   for e in data.get("entries") or []:
      if isinstance(e, dict) and e.get("species") == name:
         found.append(f"{where}: entry {e.get('key')}")
         if new is not None:
            e["species"] = new
   params = _species_params(data)

   def swap(v: Any, label: str) -> Any:
      """!A value with the species renamed.
      @param v      a name or list of names
      @param label  the place's label
      @return the value
      """
      if v == name:
         found.append(label)
         return new if new is not None else v
      if isinstance(v, list) and name in v:
         found.append(label)
         return [new if x == name and new is not None else x for x in v]
      return v

   for p in data.get("parameters") or []:
      if isinstance(p, dict) and p.get("name") in params and "default" in p:
         p["default"] = swap(p["default"], f"{where}: parameter {p.get('name')} default")
   values = data.get("values")
   for key, given in (values if isinstance(values, dict) else {}).items():
      for pname in params:
         if isinstance(given, dict) and pname in given:
            given[pname] = swap(given[pname], f"{where}: {key} {pname}")
   return found


def battle_bestiary(project: BattleProject) -> Path | None:
   """!The bestiary of the game a battle project belongs to, when its species come from that battle manifest.
   @param project  BattleProject
   @return the bestiary file, or None
   """
   found = codepage.find_project(project.battle.path)
   if found is None:
      return None
   try:
      doc = project_core.open_project(found)
      path = bestiary_path(doc)
      files = project_core.game_files(doc)
   except DocumentError:
      return None
   if path is None or not path.is_file():
      return None
   battle = files.get("battle")
   if battle is None and "maps" in files:
      from . import manifest_io   # the world's "battle", without opening the world
      try:
         rel = manifest_io.load(files["maps"]).get("battle")
      except (OSError, ValueError):
         rel = None
      battle = (files["maps"].parent / rel).resolve() if isinstance(rel, str) else None
   return path if battle is not None and Path(battle).resolve() == project.battle.path else None


def follow_species(project: BattleProject | None, name: str, new: str | None, label: str) -> list[str]:
   """!The game's bestiary places naming a battle species; with new, renames them in the bestiary opened as one of
   the battle project's followers (BattleProject.follower()): edited in the rename's undo step, saved and counted
   unsaved with the battle data.
   @param project  BattleProject, or None (nothing to follow)
   @param name     the species
   @param new      its new name, or None to only look (a removal is refused while a place names it)
   @param label    undo label
   @return the places
   """
   if project is None or name == new:
      return []
   path = battle_bestiary(project)
   if path is None:
      return []
   doc = project.follower(path, SCHEMA)
   if new is None or not species_uses(doc.data, path.name, name):
      return species_uses(doc.data, path.name, name)
   with doc.edit(label):
      return species_uses(doc.data, path.name, name, new)


# -- plugins -----------------------------------------------------------------------------------------------------------

def run_importer(b: Bestiary, registry: Registry, importer_id: str, source: str | Path,
                 options: Sequence[str] = ()) -> list[str]:
   """!Runs a bestiary importer a plugin registered, as one undo step of the bestiary (refused like any change).
   @param b            Bestiary
   @param registry     plugins.Registry
   @param importer_id  the importer's id ("plugin/id")
   @param source       the file it reads
   @param options      its own options ("key=value")
   @return its report lines
   """
   imp = registry.bestiary_importer(importer_id)
   if imp is None:
      known = ", ".join(i.id for i in registry.bestiary_importers()) or "none is registered"
      raise DocumentError(f"no bestiary importer {importer_id!r} ({known})")
   with b.change(imp.title) as data:
      report = imp.run(b, data, Path(source), list(options))
   return list(report or [])
