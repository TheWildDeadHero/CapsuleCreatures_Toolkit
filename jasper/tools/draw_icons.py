#!/usr/bin/env python3
"""!Draws ProjectJasper's icons and writes src/app/icons.rdef.

Every icon is described once in ICONS, as shapes on a canvas of 64 by 64, and becomes one in Haiku's vector icon format,
which stays sharp at every font size. The look follows the toolbar icons of Haiku's own applications: seen from the
front, a thin dark outline, a gradient from light at the top left to dark at the bottom right, and a small shadow.

   python3 jasper/tools/draw_icons.py               writes the resource file
   python3 jasper/tools/draw_icons.py --raw FOLDER  also writes each icon into a file of its own

Paths are written like SVG's, with absolute numbers only:

   M x y              starts an outline
   L x y              a line
   C x y x y x y      a curve: two control points and the end
   A x y r from to    an arc around a point, in degrees clockwise from the right
   O x y r            a circle
   R x y w h          a rectangle
   Z                  closes the outline
"""
from __future__ import annotations

import argparse
import math
import struct
from dataclasses import dataclass, field
from pathlib import Path
from statistics import fmean

## The file written, beside the application's other resources.
TARGET = Path(__file__).resolve().parent.parent / "src" / "app" / "icons.rdef"
## Icon that the application itself gets.
PROGRAM = "program"
## First number of the icons' resources.
FIRST_RESOURCE = 1000
## Bytes in a line of the resource file.
LINE_BYTES = 48

Point = tuple[float, float]
Colour = tuple[int, int, int]

# The numbers of Haiku's format, from FlatIconFormat.h.
MAGIC = b"ncif"
STYLE_COLOUR = 1
STYLE_GRADIENT = 2
GRADIENT_LINEAR = 0
GRADIENT_HAS_TRANSFORM = 1 << 1
GRADIENT_IS_OPAQUE = 1 << 2
PATH_CLOSED = 1 << 1
PATH_STRAIGHT = 1 << 3
SHAPE_OF_PATHS = 10
SHAPE_HAS_TRANSFORMERS = 1 << 4
SHAPE_IS_MOVED = 1 << 5
STROKE = 23
WIDTH_ZERO = 128
ROUND_JOIN = 2
ROUND_CAP = 2
CAP_SHIFT = 4
MITER_LIMIT = 4
OPAQUE = 255
LAST_STOP = 255
## Length of a gradient before it is placed, with its middle at zero.
GRADIENT_LENGTH = 128.0
GRADIENT_ENDS = 2
## Direction of the light, from the top left.
DIAGONAL = math.radians(45.0)

# Coordinates: a whole number near the canvas in one byte, all others in two.
SHORT_OFFSET = 32
SHORT_LEAST = -32
SHORT_MOST = 95
LONG_OFFSET = 128.0
LONG_SCALE = 102.0
LONG_MARK = 0x8000

# Numbers of 24 bits: a sign, six bits of exponent and 17 of mantissa, cut out of a float.
FLOAT_BITS = 23
FLOAT_BIAS = 127
FLOAT_EXPONENT = 0xFF
FLOAT_MANTISSA = 0x7FFFFF
FLOAT_SIGN = 31
SHORT_FLOAT_BIAS = 32
SHORT_FLOAT_MANTISSA = 17
SHORT_FLOAT_SIGN = 23
SHORT_FLOAT_BYTES = 3

## Width of the outline's stroke; the half inside is covered by the shape.
OUTLINE = 6
## Width of a stroke that is only a mark on a shape.
MARK = 4
SHADOW_MOVE = 5
LINE_SHADOW_MOVE = 3
SHADOW_STRENGTH = 70
INK: Colour = (32, 32, 40)

QUARTER = 90.0
## A curve that draws an arc has its control points at this part of tan(angle / 4).
ARC_CONTROL = 4.0 / 3.0
ARC_SHARE = 4
FULL_CIRCLE = 360.0

## The two ends of each gradient, light and dark.
PALETTE: dict[str, tuple[Colour, Colour]] = {
   "yellow": ((255, 240, 130), (236, 170, 10)),
   "green": ((150, 240, 120), (20, 145, 40)),
   "red": ((255, 140, 125), (195, 20, 25)),
   "blue": ((150, 205, 255), (30, 95, 190)),
   "sky": ((235, 248, 255), (150, 205, 245)),
   "white": ((255, 255, 255), (205, 210, 222)),
   "cream": ((255, 246, 224), (236, 205, 160)),
   "grey": ((226, 230, 236), (120, 128, 142)),
   "slate": ((120, 130, 152), (48, 54, 72)),
   "brown": ((222, 165, 105), (125, 75, 35)),
   "pink": ((255, 200, 205), (225, 110, 130)),
   "teal": ((130, 225, 195), (20, 120, 100)),
   "purple": ((215, 175, 255), (110, 60, 175)),
   "ink": (INK, INK),
}


@dataclass(frozen=True)
class Solid:
   """!A filled shape with an outline."""
   path: str
   colour: str


@dataclass(frozen=True)
class Line:
   """!A thick line with an outline."""
   path: str
   colour: str
   width: int


@dataclass(frozen=True)
class Fill:
   """!A filled mark on another shape, without outline and shadow."""
   path: str
   colour: str


@dataclass(frozen=True)
class Stroke:
   """!A line on another shape, without outline and shadow."""
   path: str
   colour: str
   width: int = MARK


Part = Solid | Line | Fill | Stroke

PAGE = "M 11 5 L 37 5 L 51 19 L 51 58 L 11 58 Z"
PAGE_CORNER = "M 37 5 L 51 19 L 37 19 Z"
TRAY = "M 5 37 L 15 37 L 15 47 L 47 47 L 47 37 L 57 37 L 57 58 L 5 58 Z"

ICONS: dict[str, list[Part]] = {
   # What buttons do.
   "add": [Solid("M 22 6 L 40 6 L 40 22 L 56 22 L 56 40 L 40 40 L 40 56 L 22 56 L 22 40 L 6 40 L 6 22 L 22 22 Z",
                 "green")],
   "remove": [Solid("R 6 22 50 18", "red")],
   "delete": [Solid("M 11 18 L 51 18 L 46 57 L 16 57 Z", "teal"),
              Stroke("M 23 26 L 25 50 M 31 26 L 31 50 M 39 26 L 37 50", "ink"),
              Solid("R 24 4 14 7", "teal"), Solid("R 6 10 50 9", "teal")],
   "up": [Solid("M 31 5 L 56 30 L 42 30 L 42 56 L 20 56 L 20 30 L 6 30 Z", "yellow")],
   "down": [Solid("M 31 57 L 56 32 L 42 32 L 42 6 L 20 6 L 20 32 L 6 32 Z", "yellow")],
   "go": [Solid("M 57 31 L 32 56 L 32 42 L 6 42 L 6 20 L 32 20 L 32 6 Z", "green")],
   "rename": [Solid("M 40 9 L 53 22 L 23 52 L 10 39 Z", "yellow"), Solid("M 10 39 L 23 52 L 5 57 Z", "cream"),
              Fill("M 7 49 L 13 55 L 5 57 Z", "ink"), Solid("M 40 9 L 45 4 L 58 17 L 53 22 Z", "pink")],
   "apply": [Solid("M 5 33 L 15 22 L 25 32 L 46 7 L 57 17 L 26 53 Z", "green")],
   "stop": [Solid("R 9 9 44 44", "red")],
   "play": [Solid("M 13 5 L 55 31 L 13 57 Z", "green")],
   "pause": [Solid("R 10 7 15 48", "blue"), Solid("R 37 7 15 48", "blue")],
   "record": [Solid("O 31 31 23", "red")],
   "open": [Solid("M 5 12 L 23 12 L 29 19 L 51 19 L 51 51 L 5 51 Z", "yellow"),
            Solid("M 14 28 L 60 28 L 51 53 L 5 53 Z", "yellow")],
   "new": [Solid(PAGE, "white"), Solid(PAGE_CORNER, "grey"),
           Solid("M 20 25 L 25 36 L 37 37 L 28 45 L 31 57 L 20 51 L 9 57 L 12 45 L 3 37 L 15 36 Z", "yellow")],
   "save": [Solid("M 6 6 L 51 6 L 57 12 L 57 57 L 6 57 Z", "slate"), Fill("R 19 6 24 17", "grey"),
            Fill("R 33 9 6 11", "ink"), Fill("R 14 33 35 24", "white"), Fill("R 14 33 35 7", "red")],
   "import": [Solid(TRAY, "grey"), Solid("M 22 4 L 40 4 L 40 20 L 52 20 L 31 42 L 10 20 L 22 20 Z", "green")],
   "export": [Solid(TRAY, "grey"), Solid("M 31 4 L 52 26 L 40 26 L 40 43 L 22 43 L 22 26 L 10 26 Z", "blue")],
   "reload": [Line("A 31 34 18 20 300", "green", 9), Solid("M 54 25 L 47 5 L 33 27 Z", "green")],
   "reset": [Line("A 31 34 18 160 -120", "yellow", 9), Solid("M 8 25 L 15 5 L 29 27 Z", "yellow")],
   "copy": [Solid("R 6 5 33 41", "cream"), Solid("R 22 17 33 41", "white"),
            Stroke("M 29 28 L 48 28 M 29 37 L 48 37 M 29 46 L 42 46", "blue")],
   "choose": [Solid("R 5 6 48 46", "white"), Fill("R 8 21 42 14", "blue"),
              Stroke("M 13 14 L 42 14 M 13 43 L 32 43", "slate"),
              Solid("M 32 26 L 60 46 L 48 48 L 54 59 L 46 62 L 41 51 L 33 59 Z", "white")],
   "convert": [Solid("M 6 11 L 35 11 L 35 4 L 57 18 L 35 31 L 35 24 L 6 24 Z", "green"),
               Solid("M 57 38 L 28 38 L 28 31 L 5 45 L 28 58 L 28 51 L 57 51 Z", "blue")],
   "build": [Line("M 11 53 L 36 26", "brown", 9), Solid("M 21 14 L 32 4 L 59 29 L 48 41 L 40 33 L 30 33 Z", "grey")],
   "debug": [Line("M 6 22 L 18 31 M 4 41 L 16 41 M 9 58 L 20 50 M 56 22 L 44 31 M 58 41 L 46 41 M 53 58 L 42 50",
                  "ink", 1),
             Solid("O 31 15 10", "slate"), Solid("O 31 39 18", "red"), Stroke("M 31 22 L 31 56", "ink"),
             Fill("O 22 34 4 O 40 34 4 O 23 46 4 O 39 46 4", "ink")],
   "select_all": [Fill("R 13 13 37 37", "blue"),
                  Stroke("M 6 18 L 6 6 L 18 6 M 45 6 L 57 6 L 57 18 M 57 45 L 57 57 L 45 57 M 18 57 L 6 57 L 6 45 "
                         "M 27 6 L 36 6 M 27 57 L 36 57 M 6 27 L 6 36 M 57 27 L 57 36", "ink", OUTLINE)],
   "settings": [Line("M 7 12 L 55 12 M 7 31 L 55 31 M 7 50 L 55 50", "white", 3), Solid("O 40 12 8", "blue"),
                Solid("O 19 31 8", "blue"), Solid("O 44 50 8", "blue")],
   "find": [Line("M 39 39 L 54 54", "brown", 9), Solid("O 25 25 20", "grey"), Solid("O 25 25 14", "sky")],
   "check": [Solid("R 7 9 42 49", "brown"), Fill("R 13 16 30 36", "white"), Solid("R 19 4 18 10", "grey"),
             Solid("M 20 38 L 28 30 L 35 37 L 51 18 L 60 26 L 36 53 Z", "green")],
   "clear": [Solid(PAGE, "white"), Solid(PAGE_CORNER, "grey"), Line("M 32 34 L 54 56 M 54 34 L 32 56", "red", 7)],
   "listing": [Solid(PAGE, "white"), Solid(PAGE_CORNER, "grey"),
               Stroke("M 18 17 L 30 17 M 18 47 L 36 47", "purple"), Stroke("M 24 27 L 44 27", "blue"),
               Stroke("M 24 37 L 40 37", "green")],

   # The map editor's tools.
   "paint": [Line("M 54 8 L 34 30", "brown", 8),
             Solid("M 27 25 C 35 24 41 31 38 38 C 34 50 20 56 4 56 C 11 51 10 45 13 38 C 15 30 20 26 27 25 Z", "blue")],
   "rectangle": [Solid("R 9 14 44 34", "sky"), Solid("R 4 9 11 11", "blue"), Solid("R 47 42 11 11", "blue")],
   "fill": [Solid("M 7 31 L 29 9 L 51 31 L 29 53 Z", "white"), Fill("M 9 31 L 49 31 L 29 51 Z", "blue"),
            Stroke("M 21 27 C 10 8 24 -2 33 14", "slate", MARK),
            Solid("M 54 33 C 62 46 61 54 54 54 C 47 54 46 46 54 33 Z", "blue")],
   "erase": [Solid("M 35 6 L 57 24 L 38 47 L 16 29 Z", "pink"),
             Solid("M 16 29 L 38 47 L 29 57 L 17 57 L 5 44 Z", "white")],
   "pick": [Solid("M 31 19 L 43 31 L 21 53 L 6 57 L 9 41 Z", "sky"),
            Fill("M 21 31 L 31 43 L 20 51 L 8 55 L 11 42 Z", "blue"),
            Solid("M 36 14 C 40 4 50 1 56 6 C 61 12 58 22 48 26 Z", "red"),
            Solid("M 26 15 L 32 9 L 53 30 L 47 36 Z", "slate")],
   "events": [Solid("M 6 5 L 56 5 L 56 43 L 33 43 L 18 58 L 18 43 L 6 43 Z", "white"),
              Fill("R 27 11 8 17 R 27 32 8 7", "red")],
   "objects": [Solid("M 10 57 C 9 38 18 31 31 31 C 44 31 53 38 52 57 Z", "blue"),
               Solid("O 31 17 13", "cream")],
   "encounters": [Solid("M 4 20 L 18 35 L 21 5 L 32 31 L 44 5 L 45 35 L 58 20 L 51 57 L 11 57 Z", "green")],
   "overrides": [Solid("M 31 31 L 58 44 L 31 58 L 4 44 Z", "blue"),
                 Solid("M 31 18 L 58 31 L 31 45 L 4 31 Z", "green"),
                 Solid("M 31 5 L 58 18 L 31 32 L 4 18 Z", "yellow")],

   # The pages.
   "world": [Solid("O 31 31 26", "blue"),
             Fill("M 20 9 C 30 6 36 9 35 15 C 33 20 27 20 26 26 C 25 31 19 32 14 29 "
                  "C 9 26 8 24 9 20 C 12 15 15 11 20 9 Z",
                  "green"),
             Fill("M 34 28 C 41 25 49 27 54 33 C 54 41 50 47 43 53 C 38 52 37 46 36 41 C 32 38 31 32 34 28 Z",
                  "green")],
   "assets": [Solid("R 4 7 54 47", "white"), Fill("R 10 13 42 35", "blue"), Fill("O 41 22 6", "yellow"),
              Fill("M 10 48 L 10 41 L 24 24 L 36 38 L 42 32 L 52 42 L 52 48 Z", "green")],
   "scripts": [Solid(PAGE, "white"), Solid(PAGE_CORNER, "grey"),
               Stroke("M 25 27 L 17 37 L 25 47 M 37 27 L 45 37 L 37 47", "blue", 5)],
   "battle": [Line("M 54 8 L 20 42", "grey", 7), Line("M 8 8 L 42 42", "white", 7),
              Line("M 12 34 L 28 50 M 50 34 L 34 50", "yellow", 5), Line("M 14 48 L 7 55 M 48 48 L 55 55", "brown", 7)],
   "project": [Solid("M 11 5 L 51 5 L 55 10 L 55 57 L 7 57 L 7 10 Z", "grey"), Fill("R 15 15 32 23", "yellow"),
               Fill("R 15 15 32 7", "red"), Stroke("M 18 46 L 18 54 M 27 46 L 27 54 M 36 46 L 36 54 M 45 46 L 45 54",
                                                   "slate")],
   "audio": [Line("M 24 46 L 24 14 M 53 40 L 53 9", "purple", 4), Solid("M 22 11 L 55 4 L 55 15 L 22 22 Z", "purple"),
             Solid("O 16 48 10", "purple"), Solid("O 45 42 10", "purple")],

   # The application: a creature's capsule and the pencil that edits it.
   PROGRAM: [Solid("M 17 17 L 6 28 A 16 38 14 225 45 L 37 37 Z", "white"),
             Solid("M 17 17 L 27 7 A 37 17 14 225 405 L 37 37 Z", "teal"),
             Stroke("M 17 17 L 37 37", "ink", OUTLINE), Fill("O 27 27 4", "yellow"),
             Stroke("M 27 13 C 30 9 35 7 39 8", "white", MARK),
             Solid("M 53 29 L 61 37 L 42 56 L 34 48 Z", "yellow"), Solid("M 34 48 L 42 56 L 29 61 Z", "cream"),
             Fill("M 31 56 L 35 59 L 29 61 Z", "ink")],
}


@dataclass
class Vertex:
   """!A point of an outline, with the control points of the curves before and behind it."""
   at: Point
   before: Point
   behind: Point


@dataclass
class Outline:
   """!One outline of a path."""
   vertices: list[Vertex] = field(default_factory=list)
   is_closed: bool = False

   def add(self, at: Point, before: Point | None = None) -> None:
      """!Goes on to a point.
      @param at      the point
      @param before  the control point of a curve that ends there
      """
      self.vertices.append(Vertex(at, before or at, at))


def add_arc(outline: Outline, centre: Point, radius: float, start: float, end: float) -> None:
   """!Adds an arc to an outline, as one curve for every quarter of a circle.
   @param outline  what it is added to
   @param centre   the circle's centre
   @param radius   its radius
   @param start    angle where it starts, in degrees
   @param end      angle where it ends; a smaller one than the start turns it round
   """
   pieces = math.ceil(abs(end - start) / QUARTER)
   step = math.radians(end - start) / pieces
   reach = ARC_CONTROL * math.tan(step / ARC_SHARE) * radius

   for i in range(pieces + 1):
      angle = math.radians(start) + step * i
      x = centre[0] + radius * math.cos(angle)
      y = centre[1] + radius * math.sin(angle)
      across = (-math.sin(angle) * reach, math.cos(angle) * reach)
      outline.add((x, y), (x - across[0], y - across[1]) if i > 0 else None)

      if i < pieces:
         outline.vertices[-1].behind = (x + across[0], y + across[1])


def read_path(path: str) -> list[Outline]:
   """!Reads a path.
   @param path  the path as text
   @return its outlines
   """
   words = path.split()
   outlines: list[Outline] = []

   def numbers() -> list[float]:
      taken: list[float] = []

      while words and not words[0].isalpha():
         taken.append(float(words.pop(0)))

      return taken

   while words:
      command = words.pop(0)

      if command == "M":
         outlines.append(Outline())
         x, y = numbers()
         outlines[-1].add((x, y))
      elif command == "L":
         x, y = numbers()
         outlines[-1].add((x, y))
      elif command == "C":
         first_x, first_y, second_x, second_y, x, y = numbers()
         outlines[-1].vertices[-1].behind = (first_x, first_y)
         outlines[-1].add((x, y), (second_x, second_y))
      elif command == "A":
         x, y, radius, start, end = numbers()

         if not outlines or outlines[-1].is_closed:
            outlines.append(Outline())

         add_arc(outlines[-1], (x, y), radius, start, end)
      elif command == "O":
         x, y, radius = numbers()
         circle = Outline(is_closed=True)
         add_arc(circle, (x, y), radius, 0, FULL_CIRCLE)

         # The last point is the first one again.
         circle.vertices[0].before = circle.vertices.pop().before
         outlines.append(circle)
      elif command == "R":
         x, y, width, height = numbers()
         box = Outline(is_closed=True)

         for corner in ((x, y), (x + width, y), (x + width, y + height), (x, y + height)):
            box.add(corner)

         outlines.append(box)
      elif command == "Z":
         outlines[-1].is_closed = True
      else:
         raise ValueError(f"unknown path command {command!r}")

   return outlines


def coordinate(value: float) -> bytes:
   """!Writes a coordinate.
   @param value  the coordinate
   @return one or two bytes
   """
   if value == int(value) and SHORT_LEAST <= value <= SHORT_MOST:
      return bytes([int(value) + SHORT_OFFSET])

   return struct.pack(">H", round((value + LONG_OFFSET) * LONG_SCALE) | LONG_MARK)


def short_float(value: float) -> bytes:
   """!Writes a number in the format's 24 bits.
   @param value  the number
   @return three bytes
   """
   bits = struct.unpack(">I", struct.pack(">f", value))[0]
   exponent = ((bits >> FLOAT_BITS) & FLOAT_EXPONENT) - FLOAT_BIAS + SHORT_FLOAT_BIAS

   # Too small for the exponent: zero.
   if exponent < 0:
      return bytes(SHORT_FLOAT_BYTES)

   mantissa = (bits & FLOAT_MANTISSA) >> (FLOAT_BITS - SHORT_FLOAT_MANTISSA)
   short = (bits >> FLOAT_SIGN) << SHORT_FLOAT_SIGN | exponent << SHORT_FLOAT_MANTISSA | mantissa
   return short.to_bytes(SHORT_FLOAT_BYTES, "big")


def write_outline(outline: Outline) -> bytes:
   """!Writes an outline.
   @param outline  the outline
   @return its bytes
   """
   is_straight = all(vertex.before == vertex.at == vertex.behind for vertex in outline.vertices)
   flags = (PATH_CLOSED if outline.is_closed else 0) | (PATH_STRAIGHT if is_straight else 0)
   written = bytes([flags, len(outline.vertices)])

   for vertex in outline.vertices:
      points = (vertex.at,) if is_straight else (vertex.at, vertex.before, vertex.behind)
      written += b"".join(coordinate(x) + coordinate(y) for x, y in points)

   return written


def gradient(colour: str, outlines: list[Outline]) -> bytes:
   """!Writes the style of a shape: light at its top left, dark at its bottom right.
   @param colour    the palette's entry
   @param outlines  the shape
   @return the style's bytes
   """
   light, dark = PALETTE[colour]

   if light == dark:
      return bytes([STYLE_COLOUR, *light, OPAQUE])

   across = [vertex.at[0] for outline in outlines for vertex in outline.vertices]
   along = [vertex.at[1] for outline in outlines for vertex in outline.vertices]
   middle = (fmean((min(across), max(across))), fmean((min(along), max(along))))

   # A flat shape gets the gradient of a square one, or its colours would lie side by side.
   size = max(max(across) - min(across), max(along) - min(along))
   reach = size * math.cos(DIAGONAL) / GRADIENT_LENGTH
   matrix = (reach, reach, -reach, reach, *middle)
   head = bytes([STYLE_GRADIENT, GRADIENT_LINEAR, GRADIENT_HAS_TRANSFORM | GRADIENT_IS_OPAQUE, GRADIENT_ENDS])
   return head + b"".join(short_float(number) for number in matrix) + bytes([0, *light, LAST_STOP, *dark])


class Writer:
   """!Collects an icon's styles, paths and shapes. What is used twice is written once."""

   def __init__(self) -> None:
      self.styles: list[bytes] = []
      self.paths: list[bytes] = []
      self.shapes: list[bytes] = []

   def add(self, outlines: list[Outline], style: bytes, width: int | None = None, moved: int = 0) -> None:
      """!Adds a shape.
      @param outlines  its outlines
      @param style     how it is filled
      @param width     width of the stroke; without one the shape is filled
      @param moved     how far to the right and down it is moved
      """
      numbers = [self._place(self.paths, write_outline(outline)) for outline in outlines]
      flags = (SHAPE_HAS_TRANSFORMERS if width else 0) | (SHAPE_IS_MOVED if moved else 0)
      shape = bytes([SHAPE_OF_PATHS, self._place(self.styles, style), len(numbers), *numbers, flags])

      if moved:
         shape += coordinate(moved) + coordinate(moved)

      if width:
         shape += bytes([1, STROKE, width + WIDTH_ZERO, ROUND_JOIN | ROUND_CAP << CAP_SHIFT, MITER_LIMIT])

      self.shapes.append(shape)

   def icon(self) -> bytes:
      """!Joins the parts.
      @return the icon's bytes
      """
      return MAGIC + b"".join(bytes([len(parts)]) + b"".join(parts)
                              for parts in (self.styles, self.paths, self.shapes))

   @staticmethod
   def _place(known: list[bytes], entry: bytes) -> int:
      if entry not in known:
         known.append(entry)

      return known.index(entry)


def draw(parts: list[Part]) -> bytes:
   """!Draws an icon.
   @param parts  its parts, from the back to the front
   @return the icon in Haiku's format
   """
   writer = Writer()
   ink = bytes([STYLE_COLOUR, *INK, OPAQUE])
   shadow = bytes([STYLE_COLOUR, 0, 0, 0, SHADOW_STRENGTH])

   # Shadows fall behind every part.
   for part in parts:
      if isinstance(part, Solid):
         writer.add(read_path(part.path), shadow, moved=SHADOW_MOVE)
      elif isinstance(part, Line):
         writer.add(read_path(part.path), shadow, part.width + MARK, LINE_SHADOW_MOVE)

   for part in parts:
      outlines = read_path(part.path)
      style = gradient(part.colour, outlines)

      if isinstance(part, Solid):
         writer.add(outlines, ink, OUTLINE)
         writer.add(outlines, style)
      elif isinstance(part, Line):
         writer.add(outlines, ink, part.width + OUTLINE)
         writer.add(outlines, style, part.width)
      elif isinstance(part, Fill):
         writer.add(outlines, style)
      else:
         writer.add(outlines, style, part.width)

   return writer.icon()


def resource(head: str, icon: bytes) -> str:
   """!Writes an icon as a resource.
   @param head  what stands before the data
   @param icon  the icon's bytes
   @return the text for the resource file
   """
   rows = [icon[i:i + LINE_BYTES].hex().upper() for i in range(0, len(icon), LINE_BYTES)]
   return head + " {\n" + "\n".join(f'   $"{row}"' for row in rows) + "\n};\n"


def main() -> None:
   """!Writes the resource file."""
   parser = argparse.ArgumentParser(description="Draws ProjectJasper's icons.")
   parser.add_argument("--raw", type=Path, help="folder that also gets each icon as a file")
   chosen = parser.parse_args()
   icons = {name: draw(parts) for name, parts in ICONS.items()}

   texts = ["/*\n * ProjectJasper's icons. Written by tools/draw_icons.py; change them there.\n */\n",
            resource("resource vector_icon", icons[PROGRAM])]
   texts += [resource(f"resource({FIRST_RESOURCE + number}, \"{name}\") #'VICN' array", icon)
             for number, (name, icon) in enumerate(icons.items()) if name != PROGRAM]
   TARGET.write_text("\n".join(texts), encoding="utf-8")

   if chosen.raw:
      chosen.raw.mkdir(parents=True, exist_ok=True)

      for name, icon in icons.items():
         (chosen.raw / name).write_bytes(icon)


if __name__ == "__main__":
   main()
