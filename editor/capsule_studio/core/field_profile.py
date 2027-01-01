"""!D-36 §3.2 F1: a game's field profile (capsule.field/1), the order of the overworld runner's frame, for the
project window's Field frame panel.

A project names its profile as `"field": "reference/field.json"` in reference/project.json; without one the engine's
default (src/overworld/field_default.json) runs. The engine's tools/field_compiler.py is the one authority on the
format: this module checks profiles with it, so the studio accepts exactly what the build accepts.

A frame is a list of items: a stage name, `"hook:NAME"`, `"end"`, or a choice `{"first": [BRANCH, ...]}` whose
branches are `{"when": CONDITION, "do": [ITEM, ...]}` and, last, `{"else": [ITEM, ...]}`. A **path** names a node:
the item's index in the frame, then for a node inside a choice the branch's index, then the item's index in that
branch, and so on (an even length names a branch, an odd one an item). The edits below (call them inside the profile
Document's edit()) take and return paths. D-36 §3.2 F4a: a profile's `parts` are named lists of items the frame runs
with `"part:NAME"`; the tree's edits take `part` to edit one instead of the frame (paths are then the part's).
Nothing here imports Qt.
"""
from __future__ import annotations

import copy
import json
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType
from typing import Any

from . import engine, project
from .document import Document, DocumentError

## The profile's schema.
SCHEMA = "capsule.field/1"
## The project key naming the profile.
PROJECT_KEY = "field"
## The profile the studio creates when the project names none (relative to the game folder).
DEFAULT_FILE = "reference/field.json"
## The engine's default profile (relative to the engine's root).
ENGINE_DEFAULT = Path("src") / "overworld" / "field_default.json"
## A choice's key; a branch's keys.
FIRST, WHEN, DO, ELSE = "first", "when", "do", "else"
## The item that ends the frame; a hook's prefix; a game condition's prefix; a negation.
END, HOOK_PREFIX, HOOK_IF_PREFIX, NOT_PREFIX = "end", "hook:", "hook_if:", "!"
## The kinds of a row.
KIND_STAGE, KIND_HOOK, KIND_END, KIND_CHOICE, KIND_BRANCH, KIND_ELSE = (
   "stage", "hook", "end", "choice", "branch", "else")
## D-36 §3.2 F4a: a part's item kind, its prefix, the profile's parts key and its frame key.
KIND_PART, PART_PREFIX, PARTS_KEY, FRAME_KEY = "part", "part:", "parts", "frame"
## The JSON indent the studio writes a new profile with.
JSON_INDENT = 1
## A move one place up or down.
UP, DOWN = -1, 1
## Indices a path takes per level of nesting (the item's, then its branch's): an even length names a branch.
PATH_STEP = 2

## A node's path.
Path_ = tuple[int, ...]


class FieldProfileError(DocumentError):
   """!A profile that cannot be read, created or edited as asked (a DocumentError, so the project window shows it as
   it shows a refused edit)."""


def compiler() -> ModuleType:
   """!The engine's field compiler.
   @return tools/field_compiler.py
   @throws FieldProfileError when the engine in use has no field profile (before D-36 §3.2 F1)
   """
   try:
      return engine.tool("field_compiler")
   except ImportError:
      raise FieldProfileError("the engine in use has no field profile (tools/field_compiler.py, D-36 §3.2 F1)") \
         from None


def vocabulary() -> tuple[list[str], list[str]]:
   """!The engine's stages and conditions.
   @return (stage names, condition names), each sorted
   """
   fc = compiler()
   return sorted(fc.STAGES), sorted(fc.CONDITIONS)


def check(data: Any) -> str | None:
   """!Checks a profile as the build will.
   @param data  the profile
   @return the build's refusal, or None when it accepts it
   """
   fc = compiler()
   try:
      fc.check_profile(data, "profile")
   except fc.FieldError as e:
      return str(e)
   return None


def engine_default() -> dict[str, Any]:
   """!The engine's default profile.
   @return it
   @throws FieldProfileError when it cannot be read
   """
   compiler()
   path = engine.root() / ENGINE_DEFAULT
   try:
      return json.loads(path.read_text(encoding="utf-8"))
   except (OSError, ValueError) as e:
      raise FieldProfileError(f"cannot read the engine's default profile {path}: {e}") from None


def profile_path(doc: Document) -> Path | None:
   """!The profile the project names.
   @param doc  the project Document
   @return its path, or None when the project names none
   @throws FieldProfileError when "field" is not a relative path
   """
   rel = doc.data.get(PROJECT_KEY)
   if rel is None:
      return None
   if not isinstance(rel, str) or not rel:
      raise FieldProfileError(f"{PROJECT_KEY!r} must be a path relative to the game folder")
   return (project.game_folder(doc) / rel).resolve()


def open_profile(doc: Document) -> Document | None:
   """!The project's profile, to edit.
   @param doc  the project Document
   @return its Document, or None when the project names none
   @throws FieldProfileError when it does not read
   """
   path = profile_path(doc)
   if path is None:
      return None
   try:
      return Document.open(path, SCHEMA)
   except (OSError, ValueError, DocumentError) as e:
      raise FieldProfileError(f"cannot read {path}: {e}") from None


def create(doc: Document) -> Path:
   """!Gives the game its own profile: the engine's default, written to reference/field.json and named in the
   project (one undo step; the project is saved with the project window).
   @param doc  the project Document
   @return the file written
   @throws FieldProfileError when the project names one already or the file cannot be written
   """
   if doc.data.get(PROJECT_KEY) is not None:
      raise FieldProfileError(f"the project names a field profile already: {doc.data[PROJECT_KEY]}")
   data = engine_default()
   path = (project.game_folder(doc) / DEFAULT_FILE).resolve()
   if path.exists():
      raise FieldProfileError(f"{path} exists: name it in the project, or move it")
   try:
      path.parent.mkdir(parents=True, exist_ok=True)
      path.write_text(json.dumps(data, indent=JSON_INDENT, ensure_ascii=False) + "\n", encoding="utf-8",
                      newline="\n")
   except OSError as e:
      raise FieldProfileError(f"cannot write {path}: {e}") from None
   try:
      with doc.edit("Name the field profile") as project_data:
         project_data[PROJECT_KEY] = DEFAULT_FILE
   except DocumentError as e:
      raise FieldProfileError(str(e)) from None
   return path


# -- the tree ----------------------------------------------------------------------------------------------------


@dataclass(frozen=True)
class Row:
   """!One node of the profile as the panel lists it."""

   ## Its path.
   path: Path_
   ## Its depth (0: an item of the frame).
   depth: int
   ## KIND_*.
   kind: str
   ## What the panel shows.
   label: str


def _items_of(node: dict[str, Any] | list[Any]) -> list[Any]:
   """!The item list of the frame or of a branch.
   @param node  the frame's list, or a branch
   @return its items
   """
   if isinstance(node, list):
      return node
   return node[ELSE] if ELSE in node else node[DO]


def _describe(item: Any) -> tuple[str, str]:
   """!An item's kind and label.
   @param item  the item
   @return (KIND_*, label)
   """
   if isinstance(item, dict):
      return KIND_CHOICE, "first of"
   if item == END:
      return KIND_END, "end the frame"
   if isinstance(item, str) and item.startswith(HOOK_PREFIX):
      return KIND_HOOK, f"hook {item[len(HOOK_PREFIX):]}"
   if isinstance(item, str) and item.startswith(PART_PREFIX):
      return KIND_PART, f"part {item[len(PART_PREFIX):]}"
   return KIND_STAGE, str(item)


def _root(data: dict[str, Any], part: str | None) -> list[Any]:
   """!The list a tree edit works on: the frame, or a part.
   @param data  the profile
   @param part  the part's name, or None for the frame
   @return its items
   @throws FieldProfileError when the profile has no such part
   """
   if part is None:
      return data.setdefault(FRAME_KEY, [])
   parts = data.get(PARTS_KEY)
   if not isinstance(parts, dict) or not isinstance(parts.get(part), list):
      raise FieldProfileError(f"the profile has no part {part!r}")
   return parts[part]


def rows(data: dict[str, Any], part: str | None = None) -> list[Row]:
   """!Every node of a profile's frame (or of one of its parts), in order, with its path.
   @param data  the profile
   @param part  a part's name, or None for the frame
   @return the rows
   """
   out: list[Row] = []

   def walk(items: list[Any], prefix: Path_, depth: int) -> None:
      for i, item in enumerate(items):
         path = prefix + (i,)
         kind, label = _describe(item)
         out.append(Row(path, depth, kind, label))
         if kind == KIND_CHOICE:
            for b, branch in enumerate(item.get(FIRST, [])):
               bpath = path + (b,)
               if ELSE in branch:
                  out.append(Row(bpath, depth + 1, KIND_ELSE, "else"))
               else:
                  out.append(Row(bpath, depth + 1, KIND_BRANCH, f"when {branch.get(WHEN, '?')}"))
               walk(_items_of(branch), bpath, depth + PATH_STEP)

   parts = data.get(PARTS_KEY)
   items = data.get(FRAME_KEY, []) if part is None else (parts.get(part, []) if isinstance(parts, dict) else [])
   walk(items, (), 0)
   return out


def node_at(data: dict[str, Any], path: Path_, part: str | None = None) -> Any:
   """!The node a path names.
   @param data  the profile
   @param path  the path (empty: the frame's list)
   @param part  a part's name, or None for the frame
   @return the item, the branch or the frame's list
   @throws FieldProfileError when the path names nothing
   """
   node: Any = _root(data, part)
   try:
      for depth, index in enumerate(path):
         if depth % PATH_STEP == 0:
            node = _items_of(node)[index]
         else:
            node = node[FIRST][index]
   except (IndexError, KeyError, TypeError):
      raise FieldProfileError(f"no node at {list(path)}") from None
   return node


def is_branch(path: Path_) -> bool:
   """!Whether a path names a branch (else an item).
   @param path  a non-empty path
   @return true for a branch
   """
   return len(path) % PATH_STEP == 0


def insert_item(data: dict[str, Any], at: Path_, item: Any, part: str | None = None) -> Path_:
   """!Adds an item: after the item @p at names, at the end of the branch it names, or at the end of the frame.
   @param data  the profile
   @param at    a node's path, or () for the frame
   @param item  the item (a stage name, "hook:NAME", "part:NAME", "end" or a choice)
   @param part  a part's name, or None for the frame
   @return the new item's path
   """
   root = _root(data, part)
   if not at or is_branch(at):
      items = _items_of(node_at(data, at, part)) if at else root
      items.append(copy.deepcopy(item))
      return at + (len(items) - 1,)
   parent = at[:-1]
   items = _items_of(node_at(data, parent, part)) if parent else root
   items.insert(at[-1] + 1, copy.deepcopy(item))
   return parent + (at[-1] + 1,)


def new_choice(condition: str) -> dict[str, Any]:
   """!A choice with one branch.
   @param condition  the branch's condition
   @return the choice
   """
   return {FIRST: [{WHEN: condition, DO: []}]}


def add_branch(data: dict[str, Any], at: Path_, condition: str | None, part: str | None = None) -> Path_:
   """!Adds a branch to the choice @p at names (or to the choice of the branch it names): a `when` branch before an
   `else`, or the `else` branch last.
   @param data       the profile
   @param at         a choice's or a branch's path
   @param condition  the condition, or None for `else`
   @param part       a part's name, or None for the frame
   @return the new branch's path
   @throws FieldProfileError when @p at names no choice, or an `else` exists already
   """
   choice_path = at[:-1] if at and is_branch(at) else at
   choice = node_at(data, choice_path, part) if choice_path else None
   if not isinstance(choice, dict) or FIRST not in choice:
      raise FieldProfileError("select a choice or one of its branches")
   branches = choice[FIRST]
   has_else = bool(branches) and ELSE in branches[-1]
   if condition is None:
      if has_else:
         raise FieldProfileError("the choice has an else branch already")
      branches.append({ELSE: []})
      return choice_path + (len(branches) - 1,)
   index = len(branches) - 1 if has_else else len(branches)
   branches.insert(index, {WHEN: condition, DO: []})
   return choice_path + (index,)


def set_condition(data: dict[str, Any], at: Path_, condition: str, part: str | None = None) -> None:
   """!Changes a `when` branch's condition.
   @param data       the profile
   @param at         the branch's path
   @param condition  the new condition
   @param part       a part's name, or None for the frame
   @return None
   @throws FieldProfileError when @p at names no `when` branch
   """
   branch = node_at(data, at, part) if at and is_branch(at) else None
   if not isinstance(branch, dict) or WHEN not in branch:
      raise FieldProfileError("select a when branch")
   branch[WHEN] = condition


def remove(data: dict[str, Any], at: Path_, part: str | None = None) -> None:
   """!Removes an item or a branch (and what it holds).
   @param data  the profile
   @param at    its path
   @param part  a part's name, or None for the frame
   @return None
   @throws FieldProfileError when the path names nothing
   """
   if not at:
      raise FieldProfileError("select an item or a branch")
   node_at(data, at, part)
   parent = node_at(data, at[:-1], part) if len(at) > 1 else _root(data, part)
   siblings = parent[FIRST] if is_branch(at) else _items_of(parent)
   del siblings[at[-1]]


def move(data: dict[str, Any], at: Path_, step: int, part: str | None = None) -> Path_:
   """!Moves an item or a branch one place up or down among its siblings (an `else` branch stays last).
   @param data  the profile
   @param at    its path
   @param step  UP or DOWN
   @param part  a part's name, or None for the frame
   @return its new path (the same when it cannot move)
   """
   if not at:
      return at
   node_at(data, at, part)
   parent = node_at(data, at[:-1], part) if len(at) > 1 else _root(data, part)
   siblings = parent[FIRST] if is_branch(at) else _items_of(parent)
   i, j = at[-1], at[-1] + step
   if j < 0 or j >= len(siblings):
      return at
   if is_branch(at) and (ELSE in siblings[i] or ELSE in siblings[j]):
      return at
   siblings[i], siblings[j] = siblings[j], siblings[i]
   return at[:-1] + (j,)


# -- the fade and the warp (D-36 §3.2 F2) ------------------------------------------------------------------------

## The profile's fade key; its warp key.
FADE_KEY, WARP_KEY = "fade", "warp"
## The fade's style key.
STYLE = "style"
## A stepped fade's step when the studio sets the style (a handheld palette fade's usual step of two levels).
NEW_STEP_DELTA = 2
## The stepped fade's switches.
FADE_FLAGS = ("alternate", "from_shown", "first_at_once")
## The fade's numbers: key -> the style it belongs to.
FADE_NUMBERS = {"frames": "linear", "delta": "stepped", "hold": "stepped"}
## The warp's hook lists: key -> whether its names are conditions (hook_if:).
WARP_HOOK_LISTS = {"leave": False, "covered_until": True, "arrive": False}
## The warp's single hooks: key -> whether its name is a condition.
WARP_HOOKS = {"arrive_with": False, "exit_hook": True}
## The warp's frame count and its hooks by frame.
LOAD_FRAMES, ON_LOAD_FRAME = "load_frames", "on_load_frame"
## D-36 §3.2 F2c: the field runs under the warp.
FIELD_RUNS = "field_runs"
## The slow fade-in, its condition and its step.
FADE_IN, FADE_IN_WHEN, FADE_IN_STEP = "fade_in", "when", "step"


def _f2_compiler() -> ModuleType:
   """!The engine's field compiler, with the fade and the warp.
   @return tools/field_compiler.py
   @throws FieldProfileError when the engine in use has none (before D-36 §3.2 F2a)
   """
   fc = compiler()
   if not hasattr(fc, "FADE_STYLES"):
      raise FieldProfileError("the engine in use has no fade or warp in the field profile (D-36 §3.2 F2a)")
   return fc


def fade_styles() -> tuple[str, ...]:
   """!The engine's fade styles.
   @return the names ("linear", "stepped")
   """
   return tuple(_f2_compiler().FADE_STYLES)


def fade_limits() -> tuple[int, int]:
   """!The fade's limits.
   @return (largest step: the full coefficient, largest frame count or hold)
   """
   fc = _f2_compiler()
   return fc.FADE_FULL, fc.U8_LIMIT


def warp_choices() -> dict[str, tuple[str, str]]:
   """!The warp's two-way choices.
   @return key -> (the default, the other)
   """
   return dict(_f2_compiler().WARP_CHOICES)


def fade(data: dict[str, Any]) -> dict[str, Any] | None:
   """!The profile's fade.
   @param data  the profile
   @return it, or None (the runner's own linear fade)
   """
   raw = data.get(FADE_KEY)
   return raw if isinstance(raw, dict) else None


def set_fade_style(data: dict[str, Any], style: str | None) -> None:
   """!Sets the fade's style; its numbers start at the engine's defaults (a stepped fade's step at NEW_STEP_DELTA).
   @param data   the profile
   @param style  a style of fade_styles(), or None for the runner's own fade
   @return None
   @throws FieldProfileError for a style the engine does not know
   """
   if style is None:
      data.pop(FADE_KEY, None)
      return
   styles = fade_styles()
   if style not in styles:
      raise FieldProfileError(f"a fade's style is one of {', '.join(styles)}")
   current = fade(data)
   if current is not None and current.get(STYLE) == style:
      return
   data[FADE_KEY] = {STYLE: style} if style == styles[0] else {STYLE: style, "delta": NEW_STEP_DELTA}


def set_fade_value(data: dict[str, Any], key: str, value: int | bool) -> None:
   """!Sets one of the fade's numbers or switches; a default value (0, false) is left out of the file.
   @param data   the profile
   @param key    a key of FADE_NUMBERS or FADE_FLAGS
   @param value  the number or the switch
   @return None
   @throws FieldProfileError without a fade, or for a key its style does not take
   """
   current = fade(data)
   if current is None:
      raise FieldProfileError("choose the fade's style first")
   style = current.get(STYLE)
   wanted = FADE_NUMBERS.get(key, fade_styles()[1] if key in FADE_FLAGS else None)
   if wanted != style:
      raise FieldProfileError(f"a {style} fade has no {key!r}")
   if key == "delta" or value:   # delta is required by a stepped fade
      current[key] = value
   else:
      current.pop(key, None)


def warp(data: dict[str, Any]) -> dict[str, Any]:
   """!The profile's warp.
   @param data  the profile
   @return it ({} without one: the runner's own warp)
   """
   raw = data.get(WARP_KEY)
   return raw if isinstance(raw, dict) else {}


def _warp_live(data: dict[str, Any]) -> dict[str, Any]:
   """!The profile's warp, made when it has none.
   @param data  the profile
   @return it
   """
   raw = data.get(WARP_KEY)
   if not isinstance(raw, dict):
      raw = data[WARP_KEY] = {}
   return raw


def _tidy_warp(data: dict[str, Any]) -> None:
   """!Drops an empty warp (the runner's own).
   @param data  the profile
   @return None
   """
   if data.get(WARP_KEY) == {}:
      del data[WARP_KEY]


def _hook_text(name: str, condition: bool) -> str:
   """!A hook as the profile names it.
   @param name       the bare name
   @param condition  a condition (hook_if:) or a call (hook:)
   @return the text
   @throws FieldProfileError for an empty name or one with a prefix or spaces
   """
   bare = name.strip()
   if not bare or ":" in bare or any(c.isspace() for c in bare):
      raise FieldProfileError(f"{name!r}: a hook is named by a plain function name")
   return (HOOK_IF_PREFIX if condition else HOOK_PREFIX) + bare


def hook_name(text: Any) -> str:
   """!A hook's bare name.
   @param text  "hook:NAME" or "hook_if:NAME" (anything else as it is)
   @return NAME
   """
   if not isinstance(text, str):
      return ""
   for prefix in (HOOK_IF_PREFIX, HOOK_PREFIX):
      if text.startswith(prefix):
         return text[len(prefix):]
   return text


def set_warp_choice(data: dict[str, Any], key: str, value: str) -> None:
   """!Sets a two-way choice of the warp (the default is left out of the file).
   @param data   the profile
   @param key    a key of warp_choices()
   @param value  one of its two values
   @return None
   @throws FieldProfileError otherwise
   """
   choices = warp_choices()
   if key not in choices or value not in choices[key]:
      raise FieldProfileError(f"{key!r} is one of {', '.join(choices.get(key, ()))}")
   raw = _warp_live(data)
   if value == choices[key][0]:
      raw.pop(key, None)
   else:
      raw[key] = value
   _tidy_warp(data)


def set_warp_hooks(data: dict[str, Any], key: str, names: list[str]) -> None:
   """!Sets one of the warp's hook lists, in order.
   @param data   the profile
   @param key    a key of WARP_HOOK_LISTS
   @param names  the hooks' bare names ([] leaves the list out)
   @return None
   @throws FieldProfileError for an unknown list or a bad name
   """
   if key not in WARP_HOOK_LISTS:
      raise FieldProfileError(f"the warp has no hook list {key!r}")
   texts = [_hook_text(n, WARP_HOOK_LISTS[key]) for n in names]
   raw = _warp_live(data)
   if texts:
      raw[key] = texts
   else:
      raw.pop(key, None)
   _tidy_warp(data)


def set_warp_hook(data: dict[str, Any], key: str, name: str | None) -> None:
   """!Sets the game's load (arrive_with) or the game's exit (exit_hook).
   @param data  the profile
   @param key   a key of WARP_HOOKS
   @param name  the hook's bare name, or None for the runner's own
   @return None
   @throws FieldProfileError for an unknown key or a bad name
   """
   if key not in WARP_HOOKS:
      raise FieldProfileError(f"the warp has no hook {key!r}")
   raw = _warp_live(data)
   if name:
      raw[key] = _hook_text(name, WARP_HOOKS[key])
   else:
      raw.pop(key, None)
   _tidy_warp(data)


def set_load_frames(data: dict[str, Any], frames: int) -> None:
   """!Sets the frames the screen stays covered before the destination loads.
   @param data    the profile
   @param frames  0 (the frame it is covered) to fade_limits()[1]
   @return None
   @throws FieldProfileError out of range, or below a frame a hook is set on
   """
   largest = fade_limits()[1]
   if not 0 <= frames <= largest:
      raise FieldProfileError(f"load frames: 0 to {largest}")
   raw = _warp_live(data)
   used = [int(k) for k in raw.get(ON_LOAD_FRAME, {}) if str(k).isdigit() and int(k) > frames]
   if used:
      raise FieldProfileError(f"covered frame {max(used)} has a hook: clear it first")
   if frames:
      raw[LOAD_FRAMES] = frames
   else:
      raw.pop(LOAD_FRAMES, None)
   _tidy_warp(data)


def set_load_frame_hook(data: dict[str, Any], frame: int, name: str | None) -> None:
   """!Sets the hook run on one covered frame.
   @param data   the profile
   @param frame  1 to the warp's load frames
   @param name   the hook's bare name, or None to clear it
   @return None
   @throws FieldProfileError for a frame out of range or a bad name
   """
   raw = _warp_live(data)
   frames = raw.get(LOAD_FRAMES, 0)
   if not 1 <= frame <= frames:
      raise FieldProfileError(f"a covered frame is 1 to the load frames ({frames})")
   hooks = raw.setdefault(ON_LOAD_FRAME, {})
   if name:
      hooks[str(frame)] = _hook_text(name, False)
   else:
      hooks.pop(str(frame), None)
   if not hooks:
      del raw[ON_LOAD_FRAME]
   else:   # in frame order, as a reader expects
      raw[ON_LOAD_FRAME] = dict(sorted(hooks.items(), key=lambda kv: int(kv[0])))
   _tidy_warp(data)


def set_field_runs(data: dict[str, Any], on: bool) -> None:
   """!D-36 §3.2 F2c: whether the field runs (idle) in every phase of the warp, not only at its doors.
   @param data  the profile
   @param on    it does
   @return None
   """
   raw = _warp_live(data)
   if on:
      raw[FIELD_RUNS] = True
   else:
      raw.pop(FIELD_RUNS, None)
   _tidy_warp(data)


def set_fade_in(data: dict[str, Any], name: str | None, step: int) -> None:
   """!Sets the slow fade-in: while the game's condition holds, the fade-in steps by @p step a frame.
   @param data  the profile
   @param name  the condition's bare name, or None for none
   @param step  1 to fade_limits()[0]
   @return None
   @throws FieldProfileError for a step out of range or a bad name
   """
   raw = _warp_live(data)
   if not name:
      raw.pop(FADE_IN, None)
      _tidy_warp(data)
      return
   full = fade_limits()[0]
   if not 1 <= step <= full:
      raise FieldProfileError(f"the slow fade-in's step: 1 to {full}")
   raw[FADE_IN] = {FADE_IN_WHEN: _hook_text(name, True), FADE_IN_STEP: step}


# -- the step events and the field scripts (D-36 §3.2 F3) -------------------------------------------------------

## The profile's step events key, its order and no-step keys; the scripts key.
STEPS_KEY, ORDER_KEY, NO_STEP_KEY, SCRIPTS_KEY = "step_events", "order", "no_step_on", "scripts"
## The scripts' keys: the start hook, the end hook, the spotters' sight.
SCRIPT_START, SCRIPT_END, SPOTTERS_STOP = "start", "end", "spotters_stop"
## D-36 §3.2 F4a: the scripts' stop condition; the profile's intent key.
SCRIPT_STOP, INTENT_KEY = "stop", "intent"
## D-36 §3.2 F4c: the scripts' release hook; the map edits' key and its hooks.
SCRIPT_RELEASE, CELLS_KEY, CELL_METATILE, CELL_MOVEMENT = "release", "field_cells", "metatile", "movement"
## The step item an event hook replaces (it stays one item: the field's event, the game's).
EVENT_ITEM = "event"

## A step events item as the studio shows it: (item, hook name or None).
StepItem = tuple[str, str | None]


def _f3_compiler() -> ModuleType:
   """!The engine's field compiler, with the step events.
   @return tools/field_compiler.py
   @throws FieldProfileError when the engine in use has none (before D-36 §3.2 F3)
   """
   fc = compiler()
   if not hasattr(fc, "STEP_ITEMS"):
      raise FieldProfileError("the engine in use has no step events in the field profile (D-36 §3.2 F3)")
   return fc


def typed_hook_name(text: Any) -> str:
   """!A typed hook's bare name (D-36 §3.2 F3: "hook_script:NAME", "hook_event:NAME", "hook_start:NAME", ...).
   @param text  as the profile names it
   @return NAME (text without a prefix as it is)
   """
   return text.split(":", 1)[-1] if isinstance(text, str) else ""


def step_vocabulary() -> tuple[tuple[str, ...], dict[str, str], tuple[str, ...]]:
   """!The step events' vocabulary.
   @return (the plain items, the hooked items: key -> hook prefix, the behaviour kinds no_step_on may name)
   """
   fc = _f3_compiler()
   hooked = {key: fc.TYPED_HOOKS[kind][0] for key, kind in fc.STEP_HOOK_ITEMS.items()}
   return tuple(fc.STEP_ITEMS), hooked, tuple(fc.BEHAVIOR_KINDS[1:])


def step_order(data: dict[str, Any]) -> list[StepItem]:
   """!The step events' order.
   @param data  the profile
   @return its items (the engine's default order without the key)
   """
   raw = data.get(STEPS_KEY)
   order = raw.get(ORDER_KEY) if isinstance(raw, dict) else list(_f3_compiler().STEP_DEFAULT)
   items: list[StepItem] = []
   for item in order if isinstance(order, list) else []:
      if isinstance(item, str):
         items.append((item, None))
      elif isinstance(item, dict) and len(item) == 1:
         key, text = next(iter(item.items()))
         items.append((key, typed_hook_name(text)))
   return items


def no_step_on(data: dict[str, Any]) -> list[str]:
   """!The behaviour kinds a step is not one on.
   @param data  the profile
   @return their names
   """
   raw = data.get(STEPS_KEY)
   kinds = raw.get(NO_STEP_KEY, []) if isinstance(raw, dict) else []
   return [k for k in kinds if isinstance(k, str)] if isinstance(kinds, list) else []


def _write_steps(data: dict[str, Any], order: list[StepItem], kinds: list[str]) -> None:
   """!Writes the step events (the engine's default order with no kinds leaves the key out).
   @param data   the profile
   @param order  the items
   @param kinds  the no-step kinds
   @return None
   @throws FieldProfileError for an item or a hook name the engine does not take
   """
   plain, hooked, behaviours = step_vocabulary()
   written: list[Any] = []
   for item, hook in order:
      if hook is None and item in plain:
         written.append(item)
      elif hook is not None and item in hooked:
         bare = hook.strip()
         if not bare or ":" in bare or any(c.isspace() for c in bare):
            raise FieldProfileError(f"{hook!r}: a hook is named by a plain function name")
         written.append({item: hooked[item] + bare})
      else:
         raise FieldProfileError(f"{item!r}: one of {', '.join(plain)}, or {', '.join(hooked)} with a hook")
   bad = [k for k in kinds if k not in behaviours]
   if bad:
      raise FieldProfileError(f"no_step_on: one of {', '.join(behaviours)}")
   if written == list(_f3_compiler().STEP_DEFAULT) and not kinds:
      data.pop(STEPS_KEY, None)
      return
   steps: dict[str, Any] = {ORDER_KEY: written}
   if kinds:
      steps[NO_STEP_KEY] = sorted(set(kinds), key=behaviours.index)
   data[STEPS_KEY] = steps


def add_step_item(data: dict[str, Any], item: str, hook: str | None = None) -> int:
   """!Adds a step events item at the end. The field's event is taken exactly once, so an "event" (with a hook,
   or without) replaces the one there, in its place.
   @param data  the profile
   @param item  a plain item, or a hooked item's key
   @param hook  the hook's bare name for a hooked item
   @return its place
   @throws FieldProfileError for an item the engine does not take, or one already there
   """
   order = step_order(data)
   events = [i for i, o in enumerate(order) if o[0] == EVENT_ITEM]
   if item == EVENT_ITEM and events:
      order[events[0]] = (item, hook)
      _write_steps(data, order, no_step_on(data))
      return events[0]
   if hook is None and any(o[0] == item for o in order):
      raise FieldProfileError(f"{item!r} is already in the step events")
   order.append((item, hook))
   _write_steps(data, order, no_step_on(data))
   return len(order) - 1


def remove_step_item(data: dict[str, Any], index: int) -> None:
   """!Removes a step events item (the field's event stays: it is taken exactly once).
   @param data   the profile
   @param index  its place
   @return None
   @throws FieldProfileError for the event or a place out of range
   """
   order = step_order(data)
   if not 0 <= index < len(order):
      raise FieldProfileError(f"no step item {index + 1}")
   if order[index][0] == EVENT_ITEM:
      raise FieldProfileError("the field's event is taken exactly once: move it, or give it a hook")
   del order[index]
   _write_steps(data, order, no_step_on(data))


def move_step_item(data: dict[str, Any], index: int, step: int) -> int:
   """!Moves a step events item one place up or down.
   @param data   the profile
   @param index  its place
   @param step   -1 up, 1 down
   @return its new place (the same at either end)
   """
   order = step_order(data)
   other = index + step
   if not 0 <= index < len(order) or not 0 <= other < len(order):
      return index
   order[index], order[other] = order[other], order[index]
   _write_steps(data, order, no_step_on(data))
   return other


def set_no_step_on(data: dict[str, Any], kinds: list[str]) -> None:
   """!Sets the behaviour kinds a step is not one on.
   @param data   the profile
   @param kinds  their names
   @return None
   """
   _write_steps(data, step_order(data), kinds)


def scripts(data: dict[str, Any]) -> dict[str, Any]:
   """!The field scripts' hooks.
   @param data  the profile
   @return start, end, stop and release (bare names or None), spotters_stop
   """
   raw = data.get(SCRIPTS_KEY)
   raw = raw if isinstance(raw, dict) else {}
   return {SCRIPT_START: typed_hook_name(raw[SCRIPT_START]) if SCRIPT_START in raw else None,
           SCRIPT_END: typed_hook_name(raw[SCRIPT_END]) if SCRIPT_END in raw else None,
           SCRIPT_STOP: typed_hook_name(raw[SCRIPT_STOP]) if SCRIPT_STOP in raw else None,
           SCRIPT_RELEASE: typed_hook_name(raw[SCRIPT_RELEASE]) if SCRIPT_RELEASE in raw else None,
           SPOTTERS_STOP: bool(raw.get(SPOTTERS_STOP, False))}


def set_script_hook(data: dict[str, Any], key: str, name: str | None) -> None:
   """!Sets the field scripts' start, end, stop or release hook.
   @param data  the profile
   @param key   SCRIPT_START, SCRIPT_END, SCRIPT_STOP (D-36 §3.2 F4a: a condition) or SCRIPT_RELEASE (F4c)
   @param name  the hook's bare name, or None for none
   @return None
   @throws FieldProfileError for an unknown key (the stop: an engine before F4a) or a bad name
   """
   fc = _f3_compiler()
   prefixes = {SCRIPT_START: fc.TYPED_HOOKS["script_start"][0], SCRIPT_END: fc.TYPED_HOOKS["script_end"][0]}
   if SCRIPT_STOP in fc.SCRIPT_KEYS:
      prefixes[SCRIPT_STOP] = HOOK_IF_PREFIX
   if SCRIPT_RELEASE in fc.SCRIPT_KEYS:
      prefixes[SCRIPT_RELEASE] = HOOK_PREFIX
   if key not in prefixes:
      raise FieldProfileError(f"the scripts have no hook {key!r} in the engine in use")
   raw = data.setdefault(SCRIPTS_KEY, {})
   if name:
      bare = _bare_hook(name)
      raw[key] = prefixes[key] + bare
   else:
      raw.pop(key, None)
   if not raw:
      del data[SCRIPTS_KEY]


def _bare_hook(name: str) -> str:
   """!A hook's name as typed, checked.
   @param name  as typed
   @return it, stripped
   @throws FieldProfileError when it is not a plain function name
   """
   bare = name.strip()
   if not bare or ":" in bare or any(c.isspace() for c in bare):
      raise FieldProfileError(f"{name!r}: a hook is named by a plain function name")
   return bare


def set_spotters_stop(data: dict[str, Any], on: bool) -> None:
   """!Sets whether a spotter's script ending stops its group's sight.
   @param data  the profile
   @param on    it does
   @return None
   """
   _f3_compiler()
   raw = data.setdefault(SCRIPTS_KEY, {})
   if on:
      raw[SPOTTERS_STOP] = True
   else:
      raw.pop(SPOTTERS_STOP, None)
   if not raw:
      del data[SCRIPTS_KEY]


# -- the parts and the field's input (D-36 §3.2 F4a) ------------------------------------------------------------


def _f4_compiler() -> ModuleType:
   """!The engine's field compiler, with the parts and the intent hook.
   @return tools/field_compiler.py
   @throws FieldProfileError when the engine in use has neither (before D-36 §3.2 F4a)
   """
   fc = compiler()
   if not hasattr(fc, "PART_PREFIX"):
      raise FieldProfileError("the engine in use has no parts or intent hook in the field profile (D-36 §3.2 F4a)")
   return fc


def has_parts() -> bool:
   """!Whether the engine in use has the parts and the intent hook.
   @return true from D-36 §3.2 F4a
   """
   try:
      _f4_compiler()
   except (FieldProfileError, engine.EngineNotFound):
      return False
   return True


def part_names(data: dict[str, Any]) -> list[str]:
   """!The profile's parts.
   @param data  the profile
   @return their names, in the file's order
   """
   parts = data.get(PARTS_KEY)
   return [n for n, items in parts.items() if isinstance(items, list)] if isinstance(parts, dict) else []


def _runs_part(items: list[Any], name: str) -> bool:
   """!Whether items run a part.
   @param items  a frame's or a branch's items
   @param name   the part
   @return true when one does
   """
   for item in items:
      if item == PART_PREFIX + name:
         return True
      if isinstance(item, dict) and any(_runs_part(_items_of(b), name) for b in item.get(FIRST, [])
                                        if isinstance(b, dict)):
         return True
   return False


def add_part(data: dict[str, Any], name: str) -> None:
   """!Adds an empty part.
   @param data  the profile
   @param name  its name (a lower-case identifier)
   @return None
   @throws FieldProfileError for a bad or a taken name
   """
   fc = _f4_compiler()
   bare = name.strip()
   if not fc.HOOK_NAME.match(bare):
      raise FieldProfileError(f"{name!r}: a part is named by a lower-case identifier")
   parts = data.setdefault(PARTS_KEY, {})
   if bare in parts:
      raise FieldProfileError(f"the profile has a part {bare!r} already")
   parts[bare] = []


def remove_part(data: dict[str, Any], name: str) -> None:
   """!Removes a part the frame does not run.
   @param data  the profile
   @param name  the part
   @return None
   @throws FieldProfileError when there is none, or the frame runs it
   """
   _root(data, name)
   if _runs_part(data.get(FRAME_KEY, []), name):
      raise FieldProfileError(f"the frame runs the part {name!r}: remove its \"part:{name}\" first")
   del data[PARTS_KEY][name]
   if not data[PARTS_KEY]:
      del data[PARTS_KEY]


def intent(data: dict[str, Any]) -> str | None:
   """!The intent hook: the walker's input the field stage takes.
   @param data  the profile
   @return its bare name, or None (update()'s input)
   """
   return typed_hook_name(data[INTENT_KEY]) if isinstance(data.get(INTENT_KEY), str) else None


def set_intent(data: dict[str, Any], name: str | None) -> None:
   """!Sets the intent hook.
   @param data  the profile
   @param name  its bare name, or None for update()'s input
   @return None
   @throws FieldProfileError for a bad name, or an engine before F4a
   """
   fc = _f4_compiler()
   if name:
      data[INTENT_KEY] = fc.TYPED_HOOKS["intent"][0] + _bare_hook(name)
   else:
      data.pop(INTENT_KEY, None)


# -- the warp's starting hook (D-36 §3.2 F4b) -------------------------------------------------------------------

## The warp's key for its starting hook.
WARP_STARTING = "starting"


def has_warp_starting() -> bool:
   """!Whether the engine in use has the warp's starting hook (the warp slots).
   @return true from D-36 §3.2 F4b
   """
   try:
      return WARP_STARTING in compiler().WARP_KEYS
   except (FieldProfileError, engine.EngineNotFound):
      return False


def warp_starting(data: dict[str, Any]) -> str | None:
   """!The warp's starting hook: told each warp a script or a warp slot starts.
   @param data  the profile
   @return its bare name, or None
   """
   text = warp(data).get(WARP_STARTING)
   return typed_hook_name(text) if isinstance(text, str) else None


def set_warp_starting(data: dict[str, Any], name: str | None) -> None:
   """!Sets the warp's starting hook.
   @param data  the profile
   @param name  its bare name, or None for none
   @return None
   @throws FieldProfileError for a bad name, or an engine before F4b
   """
   fc = compiler()
   if WARP_STARTING not in fc.WARP_KEYS:
      raise FieldProfileError("the engine in use has no warp starting hook (D-36 §3.2 F4b)")
   raw = _warp_live(data)
   if name:
      raw[WARP_STARTING] = fc.TYPED_HOOKS["warp_start"][0] + _bare_hook(name)
   else:
      raw.pop(WARP_STARTING, None)
   _tidy_warp(data)


# -- the script's map edits (D-36 §3.2 F4c) ------------------------------------------------------------------------


def has_cell_hooks() -> bool:
   """!Whether the engine in use has the release hook and the map edits' hooks.
   @return true from D-36 §3.2 F4c
   """
   try:
      return hasattr(compiler(), "CELL_KEYS")
   except (FieldProfileError, engine.EngineNotFound):
      return False


def cell_hooks(data: dict[str, Any]) -> dict[str, str | None]:
   """!The map edits' hooks: a game's metatile and movement ids translated.
   @param data  the profile
   @return CELL_METATILE and CELL_MOVEMENT: bare names or None
   """
   raw = data.get(CELLS_KEY)
   raw = raw if isinstance(raw, dict) else {}
   return {key: typed_hook_name(raw[key]) if isinstance(raw.get(key), str) else None
           for key in (CELL_METATILE, CELL_MOVEMENT)}


def set_cell_hook(data: dict[str, Any], key: str, name: str | None) -> None:
   """!Sets a map edit's hook.
   @param data  the profile
   @param key   CELL_METATILE or CELL_MOVEMENT
   @param name  the hook's bare name, or None for none (the engine's own meaning)
   @return None
   @throws FieldProfileError for an unknown key, a bad name, or an engine before F4c
   """
   fc = compiler()
   if not hasattr(fc, "CELL_KEYS"):
      raise FieldProfileError("the engine in use has no map edits' hooks (D-36 §3.2 F4c)")
   if key not in fc.CELL_KEYS:
      raise FieldProfileError(f"the map edits have no hook {key!r}")
   raw = data.setdefault(CELLS_KEY, {})
   if name:
      raw[key] = fc.TYPED_HOOKS[key][0] + _bare_hook(name)
   else:
      raw.pop(key, None)
   if not raw:
      del data[CELLS_KEY]
