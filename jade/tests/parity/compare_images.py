"""!Compares the reading of picture files (GIF, JPEG, PPM, BMP and PNG) with Pillow.

The Python editor reads them with Qt, which uses the same JPEG library as Pillow with the same settings.
"""
from __future__ import annotations

import hashlib
import random
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## A parsed JSON value.
Json = Any
## Pictures per round.
PICTURES = 150
## The kinds of files.
KINDS = ("gif", "jpg", "jpg", "jpg", "ppm", "bmp", "png")


def picture(rng: random.Random) -> Any:
   """!@return a picture of noise, of soft colors or of few colors"""
   from PIL import Image, ImageDraw

   size = (rng.choice((1, 2, 3, 5, 8, 16, 17, 33, 100)), rng.choice((1, 2, 3, 7, 8, 16, 31, 64)))
   image = Image.new("RGB", size, tuple(rng.randrange(256) for _ in range(3)))
   if rng.random() < 0.3:
      image.putdata([tuple(rng.randrange(256) for _ in range(3)) for _ in range(size[0] * size[1])])
   elif rng.random() < 0.6:
      small = Image.new("RGB", (3, 3))
      small.putdata([tuple(rng.randrange(256) for _ in range(3)) for _ in range(9)])
      image = small.resize(size, Image.Resampling.BICUBIC)
   draw = ImageDraw.Draw(image)
   for _ in range(rng.randrange(6)):
      x, y = rng.randrange(size[0]), rng.randrange(size[1])
      draw.rectangle((x, y, x + rng.randrange(20), y + rng.randrange(20)), tuple(rng.randrange(256) for _ in range(3)))
   return image


def write(rng: random.Random, image: Any, kind: str, path: Path) -> None:
   """!Saves a picture in one of the ways of its kind."""
   if kind == "gif":
      made = image.quantize(rng.choice((2, 3, 16, 200, 256)))
      options: dict[str, Any] = {"interlace": rng.randrange(2)}
      if rng.random() < 0.5:
         options["transparency"] = rng.randrange(3)
      if rng.random() < 0.3:
         options |= {"save_all": True, "append_images": [picture(rng).resize(image.size).quantize(8)], "duration": 100}
      made.save(path, **options)
   elif kind == "jpg":
      mode = rng.choice(("RGB", "RGB", "RGB", "L"))
      options = {"quality": rng.choice((1, 20, 75, 90, 100)), "progressive": rng.random() < 0.5,
                 "optimize": rng.random() < 0.3}
      if mode == "RGB":
         options |= {"keep_rgb": True} if rng.random() < 0.15 else {"subsampling": rng.randrange(3)}
      if rng.random() < 0.3:
         options["restart_marker_blocks"] = rng.randrange(1, 9)
      image.convert(mode).save(path, **options)
   elif kind == "ppm":
      image.convert(rng.choice(("RGB", "L", "1"))).save(path)
   elif kind == "bmp":
      made = image.convert(rng.choice(("RGB", "L", "1", "P")))
      made.save(path)
   else:
      image.convert(rng.choice(("RGB", "RGBA", "L", "P"))).save(path)


def compare(both: parity.Both) -> None:
   """!Compares what is read.
   @param both  both sides
   """
   from PIL import Image

   def read(path: Path) -> Json:
      with Image.open(path) as image:
         data = bytearray(image.convert("RGBA").tobytes())
         # The color of a see-through pixel is no part of a picture.
         for i in range(0, len(data), 4):
            if data[i + 3] == 0:
               data[i:i + 3] = b"\0\0\0"
         return [*image.size, hashlib.sha256(data).hexdigest()]

   with tempfile.TemporaryDirectory(prefix="jade_images_") as name:
      for i in range(both.rounds * PICTURES):
         kind = both.random.choice(KINDS)
         path = Path(name) / f"{i}.{kind}"
         write(both.random, picture(both.random), kind, path)
         both.check("images.read", lambda p=path: read(p), path=str(path), note=kind)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
