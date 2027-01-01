"""!Runs lists of edits on a file on both sides: every step's result and data, and the images left in the folder."""
from __future__ import annotations

import copy
import hashlib
import shutil
import tempfile
import zlib
from collections.abc import Callable, Mapping, Sequence
from pathlib import Path
from typing import Any

import parity

## A parsed JSON value.
Json = Any
## An operation of the Python editor: the document, then its arguments.
Operation = Callable[..., Json]
## What stands for an error that is no refusal of the editor.
OTHER_ERROR = "?"


def digest(image: tuple[int, int, Any]) -> str:
   """!A picture as its size and a checksum of its pixels.
   @param image  (width, height, RGBA bytes)
   @return the text Jasper's probes make
   """
   w, h, pixels = image
   return f"{w}x{h} {zlib.crc32(bytes(pixels))}"


def opaque(w: int, h: int, rgb: bytes | bytearray) -> tuple[int, int, bytes]:
   """!An RGB picture as RGBA.
   @param w    width
   @param h    height
   @param rgb  the pixels
   @return the picture
   """
   return w, h, b"".join(bytes(rgb[i:i + 3]) + b"\xff" for i in range(0, len(rgb), 3))


def run(path: Path, schema: str, steps: Sequence[Sequence[Json]], operations: Mapping[str, Operation],
        opener: Callable[[Path], Any] | None = None) -> Json:
   """!Runs steps with the Python editor.
   @param path        the file
   @param schema      its schema
   @param steps       (operation, arguments...) each
   @param operations  the operations by name
   @param opener      opens the file in another way than Document.open(), or None
   @return what the probe returns
   """
   from capsule_studio.core.document import Document, DocumentError
   doc = opener(path) if opener is not None else Document.open(path, schema, keep_layout=True)
   out = []
   for name, *arguments in steps:
      try:
         with doc.edit("Edit"):
            step = {"result": operations[name](doc, *copy.deepcopy(arguments))}
      except (DocumentError, ValueError) as e:
         # list.index() has words of its own, which are no message for a user.
         step = {"error": OTHER_ERROR if str(e).endswith("is not in list") else str(e)}
      except Exception:   # the Python editor has no words for it
         step = {"error": OTHER_ERROR}
      out.append(dict(step, data=copy.deepcopy(doc.data)))
   return {"steps": out, "pending": {k: digest(v) for k, v in doc.pending.items()}, "dirty": doc.dirty,
           "undo": doc.undo_label()}


def files(folder: Path) -> dict[str, str]:
   """!What a folder holds: PNG files by their pixels and palette, others by their bytes.
   @param folder  the folder
   @return path -> hash
   """
   import bitmap
   from capsule_studio.core import indexed_png
   out = {}
   for path in sorted(p for p in folder.rglob("*") if p.is_file()):
      name = path.relative_to(folder).as_posix()
      if path.suffix != ".png":
         out[name] = hashlib.sha256(path.read_bytes()).hexdigest()
         continue
      out[name] = digest(bitmap.read_png(path))
      try:
         out[name] += f" {indexed_png.palette_chunks(path)} {digest(indexed_png.read(path))}"
      except ValueError:
         pass
   return out


def check(both: parity.Both, call: str, folder: Path, file: str, schema: str, steps: Sequence[Sequence[Json]],
          operations: Mapping[str, Operation], opener: Callable[[Path], Any] | None = None) -> None:
   """!Runs steps on both sides, each in its own copy of a folder.
   @param both        both sides
   @param call        Jasper's probe
   @param folder      the folder to copy
   @param file        the edited file in it
   @param schema      its schema
   @param steps       (operation, arguments...) each
   @param operations  the Python operations by name
   @param opener      opens the file with the Python editor in another way than Document.open(), or None
   @return None
   """
   with tempfile.TemporaryDirectory() as made:
      ours, theirs = Path(made).resolve() / "python" / "game", Path(made).resolve() / "jasper" / "game"
      shutil.copytree(folder, ours)
      shutil.copytree(folder, theirs)
      mine = run(ours / file, schema, steps, operations, opener)
      answer = both.probe.ask(call,
                              {"engine": str(both.engine), "path": str(theirs / file), "schema": schema,
                               "steps": list(steps)})
      if "result" not in answer:
         both.failures.append(f"{call}: {answer}"[:3000])
         return
      other = answer["result"]
      left, right = str(ours.parent), str(theirs.parent)
      for n, (a, b) in enumerate(zip(mine["steps"], other["steps"])):
         a = parity_text(a, left)
         b = parity_text(b, right)
         detail = b.pop("detail", "")
         if a.get("error") == OTHER_ERROR or (b.get("error") == OTHER_ERROR and "error" in a):
            a["error"], b["error"] = OTHER_ERROR, b.get("error") and OTHER_ERROR
         if a != b:
            both.failures.append(f"{call} step {n} {str(steps[n])[:300]}\n  python: {difference(a, b)}\n"
                                 f"  jasper: {difference(b, a)}\n  {detail[:600]}")
            return
         outcome = "refusals" if "error" in a else "results"
         name = f"{call} {outcome}"
         both.counts[name] = both.counts.get(name, 0) + 1
      rest = [(mine[k], other[k]) for k in ("pending", "dirty", "undo")] + [(files(ours), files(theirs))]
      for a, b in rest:
         if a != b:
            both.failures.append(f"{call} at the end of {str(steps)[:300]}\n  python: {difference(a, b)}\n"
                                 f"  jasper: {difference(b, a)}")
            return
      both.counts[f"{call} runs"] = both.counts.get(f"{call} runs", 0) + 1


def parity_text(value: Json, folder: str) -> Json:
   """!A value with a side's own folder taken out of its texts.
   @param value   the value
   @param folder  the folder
   @return the value, as JSON has it
   """
   if isinstance(value, str):
      return value.replace(folder, "")
   if isinstance(value, dict):
      return {str(k): parity_text(v, folder) for k, v in value.items()}
   if isinstance(value, (list, tuple)):
      return [parity_text(v, folder) for v in value]
   return value


def difference(a: Json, b: Json, where: str = "") -> str:
   """!The first place two values differ, as the first one has it.
   @param a      a value
   @param b      the other
   @param where  the place so far
   @return the place and the value there
   """
   if isinstance(a, dict) and isinstance(b, dict):
      for key in [*a, *(k for k in b if k not in a)]:
         if a.get(key, "<none>") != b.get(key, "<none>"):
            return difference(a.get(key, "<none>"), b.get(key, "<none>"), f"{where}/{key}")
   if isinstance(a, list) and isinstance(b, list) and len(a) == len(b):
      for n, (x, y) in enumerate(zip(a, b)):
         if x != y:
            return difference(x, y, f"{where}/{n}")
   return f"{where} = {str(a)[:500]}"
