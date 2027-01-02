"""!Native panels (plugin API 4, D-55): a plugin's panel described as data, which the program showing it draws with
its own controls. The Python editor draws it with Qt (ui/native_form.py); an editor of another system draws the same
description with that system's controls. Nothing here imports Qt, and a plugin using it needs none.

A plugin derives its panel from NativePanel and registers it with ExtensionContext.add_native_panel():

    from capsule_studio.plugins import native as n

    class Rewards(n.NativePanel):
       def form(self):
          return n.column("page", [n.heading("title", "Rewards"), n.button("double", "Double them")])

       def handle(self, event):
          if event.id == "double":
             ...   # change a document with self.host.edit(), then the host asks form() again

form() describes everything the panel shows, each time from the start; the host compares it with what it shows and
changes only what differs, so a list keeps its place and a field its cursor. handle() gets what the user did.

A control is a Node: a dict of plain JSON values made by the functions below, so it can be sent to another program as
it is. Each has an id, unique in the form, which the events of the control name. check_form() refuses what no host
could draw, with a message naming the control.
"""
from __future__ import annotations

from collections.abc import Callable, Iterable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path
from typing import TYPE_CHECKING, Any, Protocol

if TYPE_CHECKING:
   from ..core.bestiary import Bestiary
   from ..core.document import Document
   from ..core.plugin_data import PluginData

## One control and what it holds, as JSON values.
Node = dict[str, Any]
## An option of a choice: its value, or (value, what the user reads).
Option = str | tuple[str, str]

## How a text can look.
TONES = ("plain", "faint", "problem", "warning")
## How a table's cells can be changed: not at all, by typing, by a check box ("true" / "false"), by picking.
CELL_KINDS = ("text", "edit", "check", "choice")
## The lowest whole number a number field takes (32 bits, which every toolkit's number field holds).
LOWEST_NUMBER = -2**31
## The highest whole number a number field takes.
HIGHEST_NUMBER = 2**31 - 1
## Digits of a color's "#rrggbb".
COLOR_LENGTH = 7

## The controls that hold others.
CONTAINERS = ("column", "row", "panes", "scroll", "group", "section", "tabs")
## The fields of each control besides kind, id and children: {kind: {field: type}}.
FIELDS: dict[str, dict[str, type]] = {
   "column": {}, "row": {}, "panes": {}, "scroll": {}, "tabs": {"titles": list},
   "group": {"label": str}, "section": {"label": str, "open": bool},
   "heading": {"label": str}, "text": {"label": str, "tone": str},
   "button": {"label": str}, "menu": {"label": str, "choices": list},
   "check": {"label": str, "value": bool}, "choice": {"label": str, "value": str, "choices": list},
   "number": {"label": str, "value": int, "lowest": int, "highest": int, "unit": str},
   "slider": {"label": str, "value": int, "lowest": int, "highest": int},
   "line": {"label": str, "value": str, "hint": str}, "lines": {"label": str, "value": str, "code": bool},
   "color": {"label": str, "value": str}, "progress": {"label": str, "value": int},
   "table": {"columns": list, "cells": list, "rows": list, "value": str},
}
## The fields every control may have.
COMMON_FIELDS: dict[str, type] = {"tip": str, "enabled": bool, "grows": bool}
## The highest value of a progress bar.
PROGRESS_DONE = 100


class FormError(ValueError):
   """!A native panel's form cannot be drawn; the message names the control."""


# -- controls ----------------------------------------------------------------------------------------------------------

def _node(kind: str, ident: str, common: Mapping[str, Any], **fields: Any) -> Node:
   """!A control.
   @param kind    the kind of control (FIELDS)
   @param ident   its id
   @param common  the fields every control may have (COMMON_FIELDS), as the caller was given them
   @param fields  the kind's own fields
   @return Node
   @throws FormError for a field no control has
   """
   unknown = set(common) - set(COMMON_FIELDS)
   if unknown:
      raise FormError(f"{kind} {ident!r}: no control has {', '.join(sorted(unknown))}")
   return {"kind": kind, "id": ident, **fields, **common}


def _options(choices: Iterable[Option]) -> list[list[str]]:
   """!Options as [value, what the user reads].
   @param choices  Options
   @return the pairs (check_form() refuses what is no Option)
   """
   return [[c, c] if isinstance(c, str) else list(c) if isinstance(c, tuple | list) else [c] for c in choices]


def column(ident: str, children: Iterable[Node], **common: Any) -> Node:
   """!Controls below each other.
   @param ident     id
   @param children  the controls
   @param common    tip, enabled, grows
   @return Node
   """
   return _node("column", ident, common, children=list(children))


def row(ident: str, children: Iterable[Node], **common: Any) -> Node:
   """!Controls beside each other.
   @param ident     id
   @param children  the controls
   @param common    tip, enabled, grows
   @return Node
   """
   return _node("row", ident, common, children=list(children))


def panes(ident: str, children: Iterable[Node], **common: Any) -> Node:
   """!Panes beside each other that the user can resize.
   @param ident     id
   @param children  one control per pane
   @param common    tip, enabled, grows
   @return Node
   """
   return _node("panes", ident, common, children=list(children))


def scroll(ident: str, children: Iterable[Node], **common: Any) -> Node:
   """!Controls below each other, scrolled when they do not fit.
   @param ident     id
   @param children  the controls
   @param common    tip, enabled, grows
   @return Node
   """
   return _node("scroll", ident, common, children=list(children))


def group(ident: str, label: str, children: Iterable[Node], **common: Any) -> Node:
   """!Controls in a box with a title.
   @param ident     id
   @param label     the title
   @param children  the controls
   @param common    tip, enabled, grows
   @return Node
   """
   return _node("group", ident, common, label=label, children=list(children))


def section(ident: str, label: str, children: Iterable[Node], is_open: bool = False, **common: Any) -> Node:
   """!Controls under a title that folds them away. The host remembers what the user opened.
   @param ident     id
   @param label     the title
   @param children  the controls
   @param is_open   whether it starts open
   @param common    tip, enabled, grows
   @return Node
   """
   return _node("section", ident, common, label=label, open=is_open, children=list(children))


def tabs(ident: str, pages: Iterable[tuple[str, Node]], **common: Any) -> Node:
   """!Pages behind tabs. The host remembers which one is in front.
   @param ident   id
   @param pages   (tab title, control) for each
   @param common  tip, enabled, grows
   @return Node
   """
   pages = list(pages)
   return _node("tabs", ident, common, titles=[title for title, _page in pages], children=[page for _t, page in pages])


def heading(ident: str, label: str, **common: Any) -> Node:
   """!A title.
   @param ident   id
   @param label   the text
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("heading", ident, common, label=label)


def text(ident: str, label: str, tone: str = "plain", **common: Any) -> Node:
   """!Text that wraps.
   @param ident   id
   @param label   the text
   @param tone    how it looks (TONES)
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("text", ident, common, label=label, tone=tone)


def button(ident: str, label: str, **common: Any) -> Node:
   """!A button; its event is "press".
   @param ident   id
   @param label   its text
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("button", ident, common, label=label)


def menu(ident: str, label: str, choices: Iterable[Option], **common: Any) -> Node:
   """!A button that opens entries; its event is "value" with the chosen entry's value.
   @param ident    id
   @param label    its text
   @param choices  the entries
   @param common   tip, enabled, grows
   @return Node
   """
   return _node("menu", ident, common, label=label, choices=_options(choices))


def check(ident: str, label: str, value: bool, **common: Any) -> Node:
   """!A check box; its event is "value" with True or False.
   @param ident   id
   @param label   its text
   @param value   whether it is checked
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("check", ident, common, label=label, value=value)


def choice(ident: str, label: str, value: str, choices: Iterable[Option], **common: Any) -> Node:
   """!One of some options; its event is "value" with the chosen option's value.
   @param ident    id
   @param label    what it is, beside it ("": nothing)
   @param value    the chosen option's value
   @param choices  the options
   @param common   tip, enabled, grows
   @return Node
   """
   return _node("choice", ident, common, label=label, value=value, choices=_options(choices))


def number(ident: str, label: str, value: int, lowest: int = 0, highest: int = HIGHEST_NUMBER, unit: str = "",
           **common: Any) -> Node:
   """!A whole number; its event is "value" with the new number.
   @param ident    id
   @param label    what it is, beside it ("": nothing)
   @param value    the number
   @param lowest   the lowest it takes
   @param highest  the highest it takes
   @param unit     what follows the number, such as " %"
   @param common   tip, enabled, grows
   @return Node
   """
   return _node("number", ident, common, label=label, value=value, lowest=lowest, highest=highest, unit=unit)


def slider(ident: str, label: str, value: int, lowest: int, highest: int, **common: Any) -> Node:
   """!A whole number set by dragging; its event is "value", once the user lets go.
   @param ident    id
   @param label    what it is, beside it ("": nothing)
   @param value    the number
   @param lowest   the lowest it takes
   @param highest  the highest it takes
   @param common   tip, enabled, grows
   @return Node
   """
   return _node("slider", ident, common, label=label, value=value, lowest=lowest, highest=highest)


def line(ident: str, label: str, value: str, hint: str = "", **common: Any) -> Node:
   """!One line of text; its event is "value", when Enter is pressed or the field is left.
   @param ident   id
   @param label   what it is, beside it ("": nothing)
   @param value   the text
   @param hint    what an empty field shows in gray
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("line", ident, common, label=label, value=value, hint=hint)


def lines(ident: str, label: str, value: str, code: bool = False, **common: Any) -> Node:
   """!Several lines of text; its event is "value", when the field is left.
   @param ident   id
   @param label   what it is, beside it ("": nothing)
   @param value   the text
   @param code    whether every character is as wide as the others
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("lines", ident, common, label=label, value=value, code=code)


def color(ident: str, label: str, value: str, **common: Any) -> Node:
   """!A color; its event is "value" with the new one.
   @param ident   id
   @param label   what it is, beside it ("": nothing)
   @param value   "#rrggbb"
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("color", ident, common, label=label, value=value)


def progress(ident: str, label: str, value: int, **common: Any) -> Node:
   """!How much is done.
   @param ident   id
   @param label   what it is, beside it ("": nothing)
   @param value   percent
   @param common  tip, enabled, grows
   @return Node
   """
   return _node("progress", ident, common, label=label, value=value)


def cell(kind: str = "text", choices: Iterable[Option] = ()) -> Node:
   """!How a table column's cells are changed.
   @param kind     one of CELL_KINDS
   @param choices  the options of a "choice"
   @return the column's entry in table(cells=)
   """
   return {"kind": kind, "choices": _options(choices)}


def table_row(key: str, cells: Sequence[str], depth: int = 0, tone: str = "plain", tip: str = "") -> Node:
   """!A line of a table.
   @param key    what events call it; unique in the table
   @param cells  its texts, one per column
   @param depth  levels below the top, for a tree: a row is inside the last one before it with a lower depth
   @param tone   how its texts look (TONES)
   @param tip    shown on hovering
   @return the row
   """
   return {"key": key, "cells": list(cells), "depth": depth, "tone": tone, "tip": tip}


def table(ident: str, columns: Iterable[str], rows: Iterable[Node], value: str = "", cells: Iterable[Node] = (),
          **common: Any) -> Node:
   """!Lines with columns: a table, a list (one column) or a tree (rows with a depth). Its events: "value" with the
   chosen row's key, "activate" with a double-clicked row's, and "edit" with a cell's row, column and new text.
   @param ident    id
   @param columns  the columns' titles (one empty title: a list without a header)
   @param rows     table_row() for each
   @param value    the chosen row's key ("": none)
   @param cells    cell() for each column (none: no cell can be changed)
   @param common   tip, enabled, grows
   @return Node
   """
   columns = list(columns)
   kinds = list(cells) or [cell() for _ in columns]
   return _node("table", ident, common, columns=columns, rows=list(rows), value=value, cells=kinds)


# -- checking a form ---------------------------------------------------------------------------------------------------

def _is(value: Any, kind: type) -> bool:
   """!Whether a value is of a type (True is no whole number here).
   @param value  the value
   @param kind   the type
   @return bool
   """
   return isinstance(value, kind) and (kind is bool or not isinstance(value, bool))


def _check_options(where: str, choices: list[Any]) -> list[str]:
   """!Checks options.
   @param where    for messages
   @param choices  [[value, label]]
   @return the values
   @throws FormError
   """
   for c in choices:
      if not isinstance(c, list | tuple) or [type(part) for part in c] != [str, str]:
         raise FormError(f"{where}: an option is a text, or (value, text), not {c!r}")
   return [c[0] for c in choices]


def _check_table(where: str, node: Node) -> None:
   """!Checks a table's columns, cells and rows.
   @param where  for messages
   @param node   the table
   @return None
   @throws FormError
   """
   columns = node["columns"]
   if not columns or not all(isinstance(c, str) for c in columns):
      raise FormError(f"{where}: needs columns, each with a text as its title")
   if len(node["cells"]) != len(columns):
      raise FormError(f"{where}: {len(columns)} columns, but cells for {len(node['cells'])}")
   for c in node["cells"]:
      if c.get("kind") not in CELL_KINDS:
         raise FormError(f"{where}: a cell is one of {', '.join(CELL_KINDS)}, not {c.get('kind')!r}")
      _check_options(where, c["choices"])
   keys: set[str] = set()
   depth = -1
   for r in node["rows"]:
      key = r.get("key")
      if not isinstance(key, str) or not key or key in keys:
         raise FormError(f"{where}: a row's key is a text no other row has, not {key!r}")
      keys.add(key)
      if len(r["cells"]) != len(columns) or not all(isinstance(t, str) for t in r["cells"]):
         raise FormError(f"{where}: row {key!r} needs {len(columns)} texts")
      if not 0 <= r["depth"] <= depth + 1:
         raise FormError(f"{where}: row {key!r} has depth {r['depth']}, below no row of depth {r['depth'] - 1}")
      depth = r["depth"]
      if r["tone"] not in TONES:
         raise FormError(f"{where}: row {key!r}: a tone is one of {', '.join(TONES)}, not {r['tone']!r}")


def _check_values(where: str, node: Node) -> None:
   """!Checks what a control's fields hold beyond their types.
   @param where  for messages
   @param node   the control
   @return None
   @throws FormError
   """
   kind = node["kind"]
   if kind == "text" and node["tone"] not in TONES:
      raise FormError(f"{where}: a tone is one of {', '.join(TONES)}, not {node['tone']!r}")
   if kind in ("choice", "menu"):
      values = _check_options(where, node["choices"])
      if kind == "choice" and node["value"] not in values:
         raise FormError(f"{where}: its value {node['value']!r} is none of its options")
   if kind in ("number", "slider"):
      if not LOWEST_NUMBER <= node["lowest"] <= node["value"] <= node["highest"] <= HIGHEST_NUMBER:
         raise FormError(f"{where}: {node['value']} is not between {node['lowest']} and {node['highest']}")
   if kind == "progress" and not 0 <= node["value"] <= PROGRESS_DONE:
      raise FormError(f"{where}: progress is 0 to {PROGRESS_DONE}, not {node['value']}")
   if kind == "color":
      digits = node["value"][1:]
      if len(node["value"]) != COLOR_LENGTH or node["value"][0] != "#" or \
            any(d not in "0123456789abcdefABCDEF" for d in digits):
         raise FormError(f"{where}: a color is \"#rrggbb\", not {node['value']!r}")
   if kind == "tabs" and len(node["titles"]) != len(node["children"]):
      raise FormError(f"{where}: needs a title for each page")
   if kind == "table":
      _check_table(where, node)


def check_form(form: Any) -> None:
   """!Refuses a form no host could draw: an unknown control or field, a field of the wrong type or value, an id used
   twice. Hosts check every form before they change what they show.
   @param form  what NativePanel.form() returned
   @return None
   @throws FormError naming the control
   """
   seen: set[str] = set()
   pending = [form]
   while pending:
      node = pending.pop()
      if not isinstance(node, dict) or node.get("kind") not in FIELDS:
         raise FormError(f"not a control: {node!r}")
      kind, ident = node["kind"], node.get("id")
      if not isinstance(ident, str) or not ident:
         raise FormError(f"a {kind} needs an id")
      where = f"{kind} {ident!r}"
      if ident in seen:
         raise FormError(f"{where}: two controls have this id")
      seen.add(ident)
      own = FIELDS[kind]
      for name, value in node.items():
         if name in ("kind", "id") or (name == "children" and kind in CONTAINERS):
            continue
         wanted = own.get(name) or COMMON_FIELDS.get(name)
         if wanted is None:
            raise FormError(f"{where}: has no {name}")
         if not _is(value, wanted):
            raise FormError(f"{where}: {name} is {value!r}, not a value of type {wanted.__name__}")
      missing = [name for name in own if name not in node]
      if missing:
         raise FormError(f"{where}: needs {', '.join(missing)}")
      if kind in CONTAINERS:
         if not isinstance(node.get("children"), list):
            raise FormError(f"{where}: needs the controls it holds")
         pending += node["children"]
      _check_values(where, node)


# -- panels ------------------------------------------------------------------------------------------------------------

@dataclass(frozen=True)
class Event:
   """!What the user did with a control."""
   ## The control's id.
   id: str
   ## "press" (a button), "value" (a new value, a chosen row), "activate" (a double-clicked row) or "edit" (a cell).
   do: str
   ## The new value: True or False, a whole number, a text, an option's value or a row's key. A cell's is its text
   ## ("true" and "false" for a check box).
   value: Any = None
   ## The row's key ("edit").
   row: str = ""
   ## The column, counted from 0 ("edit").
   column: int = 0


class NativeHost(Protocol):
   """!What the program showing a native panel gives it (NativePanel.host)."""

   def project_path(self) -> Path | None:
      """!The open game's reference/project.json.
      @return Path, or None without a game
      """

   def game_file(self, key: str) -> Path | None:
      """!A data file of the open game.
      @param key  its key in the project manifest ("battle", "maps", "assets", "scripts", "audio", ...)
      @return Path, or None when the game has none
      """

   def document(self, path: str | Path, schema: str) -> Document:
      """!A file as the pages of the editor have it open, with its unsaved changes; opened when none has. The page
      saves it and asks about it with its own files. Change it with edit() only.
      @param path    the file
      @param schema  its schema ("capsule.battle/1")
      @return core.document.Document
      @throws DocumentError, OSError when it cannot be opened
      """

   def bestiary(self) -> Bestiary | None:
      """!The open game's bestiary, to read, with the unsaved changes of its files. Change its document (`.doc`) with
      edit().
      @return core.bestiary.Bestiary, or None when the game has none
      @throws DocumentError, OSError when it cannot be opened
      """

   def edit(self, label: str, document: Document, change: Callable[[], object]) -> bool:
      """!Changes a document as one undo step. An error the change raises is shown to the user and undoes it.
      @param label     what Undo calls it
      @param document  from document()
      @param change    callable() that changes document.data
      @return True when it went through
      """

   def data(self) -> PluginData | None:
      """!The blocks of the game's connectors, to read.
      @return core.plugin_data.PluginData, or None when the game has no connector
      """

   def set_data(self, plugin_id: str, changes: Sequence[tuple[str, str, Any]], label: str) -> bool:
      """!Changes blocks of a connector as one undo step. An error is shown to the user and undoes it.
      @param plugin_id  the connector's plugin
      @param changes    (attach point, record, block or None to remove it) for each
      @param label      what Undo calls it
      @return True when it went through
      """

   def say(self, text: str) -> None:
      """!Shows a line in the status bar.
      @param text  the line
      @return None
      """


class NativePanel:
   """!Base class of a plugin's native panels (see the module docstring)."""

   def __init__(self, host: NativeHost) -> None:
      """!Keeps the host. form() may only read through it; handle() changes documents through it.
      @param host  NativeHost
      """
      ## The program showing the panel.
      self.host = host

   def form(self) -> Node:
      """!What the panel shows now. The host asks after every event and every change of the game's data, so it only
      reads, and keeps no Node between calls.
      @return the outermost control
      """
      raise NotImplementedError(f"{type(self).__name__} has no form()")

   def handle(self, event: Event) -> None:
      """!Takes what the user did. Default: nothing.
      @param event  Event
      @return None
      """

   def game_changed(self) -> None:
      """!Another game or file was opened: what the panel remembers of the last one is void. Default: nothing.
      @return None
      """
