"""!Pictures for the pages that import some."""
from __future__ import annotations

import struct
import zlib
from pathlib import Path

## Side of a picture, pixels.
PICTURE_SIDE = 16


def write_png(path: Path, color: tuple[int, int, int]) -> None:
   """!Writes a picture of a ground color with blocks of others on it.
   @param path   the file
   @param color  the ground
   @return None
   """
   def chunk(kind: bytes, data: bytes) -> bytes:
      """!A chunk of a PNG.
      @param kind  its name
      @param data  its content
      @return the bytes
      """
      return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
   rows = b""
   for y in range(PICTURE_SIDE):
      rows += b"\0"
      for x in range(PICTURE_SIDE):
         is_ground = (x // 4 + y // 4) % 2 == 0
         rows += bytes(color if is_ground else (x * 16, y * 16, 128))
   header = struct.pack(">IIBBBBB", PICTURE_SIDE, PICTURE_SIDE, 8, 2, 0, 0, 0)
   path.write_bytes(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) +
                    chunk(b"IEND", b""))


def write_ppm(path: Path) -> None:
   """!Writes a picture without compression.
   @param path  the file
   @return None
   """
   pixels = b"".join(
      bytes((x * 16, 255 - y * 16, (x ^ y) * 16)) for y in range(PICTURE_SIDE) for x in range(PICTURE_SIDE))
   path.write_bytes(f"P6 {PICTURE_SIDE} {PICTURE_SIDE} 255\n".encode() + pixels)


def write_bmp(path: Path) -> None:
   """!Writes a picture as Windows does.
   @param path  the file
   @return None
   """
   pixels = b"".join(bytes((255, 0, 255) if (x + y) % 3 else (x * 16, 64, y * 16))
                     for y in range(PICTURE_SIDE) for x in range(PICTURE_SIDE))
   start = 14 + 40
   path.write_bytes(b"BM" + struct.pack("<IHHI", start + len(pixels), 0, 0, start) +
                    struct.pack("<IiiHHIIiiII", 40, PICTURE_SIDE, PICTURE_SIDE, 1, 24, 0, len(pixels), 0, 0, 0, 0) +
                    pixels)
