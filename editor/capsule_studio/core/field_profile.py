"""!D-36 §3.2 F1: a game's field profile (capsule.field/1), the order of the overworld runner's frame, for the
project window's Field frame panel.

A project names its profile as `"field": "reference/field.json"` in reference/project.json; without one the engine's
default (src/overworld/field_default.json) runs. The engine's tools/field_compiler.py is the one authority on the
format: this module checks profiles with it, so the studio accepts exactly what the build accepts.

A frame is a list of items: a stage name, `"hook:NAME"`, `"end"`, or a choice `{"first": [BRANCH, ...]}` whose
branches are `{"when": CONDITION, "do": [ITEM, ...]}` and, last, `{"else": [ITEM, ...]}`. A **path** names a node:
the item's index in the frame, then for a node inside a choice the branch's index, then the item's index in that
branch, and so on (an even length names a branch, an odd one an item). The edits below (call them inside the profile
Document's edit()) take and return paths. Nothing here imports Qt.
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
   return KIND_STAGE, str(item)


def rows(data: dict[str, Any]) -> list[Row]:
   """!Every node of a profile, in order, with its path.
   @param data  the profile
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

   walk(data.get("frame", []), (), 0)
   return out


def node_at(data: dict[str, Any], path: Path_) -> Any:
   """!The node a path names.
   @param data  the profile
   @param path  the path (empty: the frame's list)
   @return the item, the branch or the frame's list
   @throws FieldProfileError when the path names nothing
   """
   node: Any = data.setdefault("frame", [])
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


def insert_item(data: dict[str, Any], at: Path_, item: Any) -> Path_:
   """!Adds an item: after the item @p at names, at the end of the branch it names, or at the end of the frame.
   @param data  the profile
   @param at    a node's path, or () for the frame
   @param item  the item (a stage name, "hook:NAME", "end" or a choice)
   @return the new item's path
   """
   if not at or is_branch(at):
      items = _items_of(node_at(data, at)) if at else data.setdefault("frame", [])
      items.append(copy.deepcopy(item))
      return at + (len(items) - 1,)
   parent = at[:-1]
   items = _items_of(node_at(data, parent)) if parent else data["frame"]
   items.insert(at[-1] + 1, copy.deepcopy(item))
   return parent + (at[-1] + 1,)


def new_choice(condition: str) -> dict[str, Any]:
   """!A choice with one branch.
   @param condition  the branch's condition
   @return the choice
   """
   return {FIRST: [{WHEN: condition, DO: []}]}


def add_branch(data: dict[str, Any], at: Path_, condition: str | None) -> Path_:
   """!Adds a branch to the choice @p at names (or to the choice of the branch it names): a `when` branch before an
   `else`, or the `else` branch last.
   @param data       the profile
   @param at         a choice's or a branch's path
   @param condition  the condition, or None for `else`
   @return the new branch's path
   @throws FieldProfileError when @p at names no choice, or an `else` exists already
   """
   choice_path = at[:-1] if at and is_branch(at) else at
   choice = node_at(data, choice_path) if choice_path else None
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


def set_condition(data: dict[str, Any], at: Path_, condition: str) -> None:
   """!Changes a `when` branch's condition.
   @param data       the profile
   @param at         the branch's path
   @param condition  the new condition
   @return None
   @throws FieldProfileError when @p at names no `when` branch
   """
   branch = node_at(data, at) if at and is_branch(at) else None
   if not isinstance(branch, dict) or WHEN not in branch:
      raise FieldProfileError("select a when branch")
   branch[WHEN] = condition


def remove(data: dict[str, Any], at: Path_) -> None:
   """!Removes an item or a branch (and what it holds).
   @param data  the profile
   @param at    its path
   @return None
   @throws FieldProfileError when the path names nothing
   """
   if not at:
      raise FieldProfileError("select an item or a branch")
   node_at(data, at)
   parent = node_at(data, at[:-1]) if len(at) > 1 else data["frame"]
   siblings = parent[FIRST] if is_branch(at) else _items_of(parent)
   del siblings[at[-1]]


def move(data: dict[str, Any], at: Path_, step: int) -> Path_:
   """!Moves an item or a branch one place up or down among its siblings (an `else` branch stays last).
   @param data  the profile
   @param at    its path
   @param step  UP or DOWN
   @return its new path (the same when it cannot move)
   """
   if not at:
      return at
   node_at(data, at)
   parent = node_at(data, at[:-1]) if len(at) > 1 else data["frame"]
   siblings = parent[FIRST] if is_branch(at) else _items_of(parent)
   i, j = at[-1], at[-1] + step
   if j < 0 or j >= len(siblings):
      return at
   if is_branch(at) and (ELSE in siblings[i] or ELSE in siblings[j]):
      return at
   siblings[i], siblings[j] = siblings[j], siblings[i]
   return at[:-1] + (j,)
