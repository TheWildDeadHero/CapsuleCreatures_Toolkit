"""!A small checker for JSON formats: a format is a tree of shapes, and check() reports everything that does not fit.

A shape also converts: a package path becomes an absolute Path, so a value keeps its meaning after `extends` has
merged it into another package.
"""
from __future__ import annotations

import re
from collections.abc import Mapping
from dataclasses import dataclass, field
from pathlib import Path
from typing import Any

## Keys starting with this are notes for people or other tools: accepted everywhere and left out of the result.
NOTE_PREFIX = "x-"


@dataclass
class Report:
   """!Where a check is, and what it found."""
   ## The package's folder (package paths are relative to it).
   folder: Path
   ## Problems found, each "where: what".
   problems: list[str] = field(default_factory=list)

   def add(self, where: str, what: str) -> None:
      """!Notes a problem.
      @param where  the value's place in the file, such as run.emulators[0].id
      @param what   what is wrong with it
      @return None
      """
      self.problems.append(f"{where or 'file'}: {what}")


class Shape:
   """!What a value has to look like."""

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks a value and converts it.
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the converted value (the value itself when it does not fit)
      """
      raise NotImplementedError


class Anything(Shape):
   """!Any value (checked elsewhere)."""

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Accepts the value (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the value
      """
      return value


@dataclass(frozen=True)
class Text(Shape):
   """!A text that is not empty."""
   ## Pattern the whole text has to match, or None.
   pattern: str | None = None
   ## What the pattern asks for, in words.
   wanted: str = "a text"
   ## The texts allowed (empty: any).
   choices: tuple[str, ...] = ()
   ## True when the text may be empty.
   empty: bool = False

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the text (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the value
      """
      empty, choices, pattern = self.empty, self.choices, self.pattern
      if not isinstance(value, str) or (not value and not empty):
         report.add(where, f"has to be {self.wanted}")
      elif choices and value not in choices:
         report.add(where, f"has to be one of {', '.join(choices)}; got {value!r}")
      elif pattern is not None and re.fullmatch(pattern, value) is None:
         report.add(where, f"has to be {self.wanted}; got {value!r}")
      return value


@dataclass(frozen=True)
class Exactly(Shape):
   """!One fixed value."""
   ## The value.
   value: str | int

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the value (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the value
      """
      wanted = self.value
      # type() and not isinstance(): true is not the number 1.
      if type(value) is not type(wanted) or value != wanted:
         report.add(where, f"has to be {wanted!r}; got {value!r}")
      return value


class Flag(Shape):
   """!true or false."""

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the flag (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the value
      """
      if not isinstance(value, bool):
         report.add(where, "has to be true or false")
      return value


class Count(Shape):
   """!A whole number of at least 0."""

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the number (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the value
      """
      if not isinstance(value, int) or isinstance(value, bool) or value < 0:
         report.add(where, "has to be a whole number of at least 0")
      return value


@dataclass(frozen=True)
class PackagePath(Shape):
   """!A path inside the package, written with / and relative to target.json; converted to an absolute Path."""
   ## False when the file may be missing (a download, which never goes into the repository).
   exists: bool = True

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the path (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the absolute Path, or the value when it is not a path inside the package
      """
      if not isinstance(value, str) or not value or "\\" in value:
         report.add(where, "has to be a path inside the package, written with /")
         return value
      root = report.folder.resolve()
      path = (root / value).resolve()
      if not path.is_relative_to(root):
         report.add(where, f"leaves the package: {value!r}")
      elif self.exists and not path.exists():
         report.add(where, f"no such file or folder: {value!r}")
      return path


@dataclass(frozen=True)
class ListOf(Shape):
   """!A list of one shape."""
   ## Each item's shape.
   item: Shape

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the list and its items (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the converted list
      """
      if not isinstance(value, list):
         report.add(where, "has to be a list")
         return value
      return [self.item.check(v, f"{where}[{i}]", report) for i, v in enumerate(value)]


@dataclass(frozen=True)
class MapOf(Shape):
   """!An object with free keys, all of one shape."""
   ## Each key's shape.
   key: Text
   ## Each value's shape.
   item: Shape

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the keys and values (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the converted object
      """
      if not isinstance(value, dict):
         report.add(where, "has to be an object")
         return value
      out = {}
      for name, item in value.items():
         self.key.check(name, f"{where}: key {name!r}", report)
         out[name] = self.item.check(item, f"{where}.{name}", report)
      return out


@dataclass(frozen=True)
class Group(Shape):
   """!An object with known keys."""
   ## Each key's shape.
   keys: Mapping[str, Shape]
   ## Keys that have to be there.
   required: tuple[str, ...] = ()

   def check(self, value: Any, where: str, report: Report) -> Any:
      """!Checks the keys, unknown ones too (Shape.check()).
      @param value   the JSON value
      @param where   its place in the file
      @param report  takes the problems
      @return the converted object, without notes (NOTE_PREFIX)
      """
      if not isinstance(value, dict):
         report.add(where, "has to be an object")
         return value
      out = {}
      for name, item in value.items():
         if name.startswith(NOTE_PREFIX):
            continue
         shape = self.keys.get(name)
         place = f"{where}.{name}" if where else name
         if shape is None:
            report.add(place, "unknown key")
         else:
            out[name] = shape.check(item, place, report)
      for name in self.required:
         if name not in value:
            report.add(f"{where}.{name}" if where else name, "is missing")
      return out
