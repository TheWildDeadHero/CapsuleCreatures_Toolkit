"""!Compares the battle data's edit functions: the same random edits through the Python editor's core and the port, with
their results, their refusals, the problem found after them, and the saved files."""
from __future__ import annotations

import copy
import importlib
import json
import random
import re
import shutil
import tempfile
from collections import Counter
from pathlib import Path
from typing import Any

from . import damage, game, probe, save_table
from .arguments import LeftOut
from .edit_calls import CALLS
from .edit_table import RULESET_MODULES, Call

BATCH = 25
EDITS_PER_CASE = 12
## How many cases start from a damaged copy.
DAMAGED = 0.35
## How many have the form of older engines.
OLDER = 0.05
## What Python itself says where damaged data stops the engine's compiler; the port refuses the data in words.
CRASH = re.compile("^'\\w+'$|object is not (iterable|subscriptable|callable)|index out of range|has no attribute|"
                   "unsupported operand|"
                   "not supported between|unhashable type|indices must be|invalid literal for int|argument must be|"
                   "no party '\\?'|no box -?\\d+ \\(\\D|takes \\d+ positional|cannot unpack|to unpack|"
                   "must be str|cannot be interpreted")


## A refused script name where the Python core found no scripts.
NO_SCRIPTS = re.compile("one of none( there yet)?")
SCRIPT_CHOICES = ("script_choices", "script_names", "requirement_words")


def hides_scripts(name: str, python: dict[str, Any], swift: dict[str, Any]) -> bool:
   """!Whether the Python core shows no script names only because the game's scripts or data are broken elsewhere: it
   compiles them all for their names, with the battle data as saved. The port reads the declarations and still offers
   them, with those the open data makes.
   @param name    the call
   @param python  the Python core's answer
   @param swift   the port's
   @return True when that is the difference
   """
   if name.endswith(SCRIPT_CHOICES):
      told, other = python.get("ok"), swift.get("ok")
      pairs = [(told, other)] if isinstance(told, list) else [(names, other[k]) for k,
                                                              names in told.items()] if told else []
      return all(set(names) <= set(more) for names, more in pairs)
   told, other = python.get("error") or "", swift.get("error") or ""
   found = NO_SCRIPTS.search(told)
   return found is not None and other.startswith(told[:found.start()] + "one of ")


def plain(value: Any) -> Any:
   """!A result as JSON gives it back.
   @param value  the result
   @return it with lists for tuples and texts for keys
   """
   return json.loads(json.dumps(value, default=str))


def difference(python: Any, swift: Any, at: str = "") -> str:
   """!Where the port's result first lacks something of the Python core's; its own rows may hold more members.
   @param python  the Python core's result
   @param swift   the port's
   @param at      the place of both in the whole result
   @return the place and both values; empty when it fits
   """
   if isinstance(python, dict) and isinstance(swift, dict):
      missing = [k for k in python if k not in swift]
      if missing:
         return f"{at}: Swift lacks {missing}: {str(python)[:300]} but has {str(swift)[:300]}"
      return next((d for k, v in python.items() if (d := difference(v, swift[k], f"{at}.{k}"))), "")
   if isinstance(python, list) and isinstance(swift, list) and len(python) == len(swift):
      return next((d for i, (p, s) in enumerate(zip(python, swift)) if (d := difference(p, s, f"{at}[{i}]"))), "")
   if isinstance(python, float) and isinstance(swift, str) and python == float(swift):
      return ""
   if type(python) is type(swift) and python == swift:
      return ""
   told, other = (json.dumps(v, ensure_ascii=False)[:500] for v in (python, swift))
   return f"{at}\n   Python: {told}\n   Swift:  {other}"


def same_but_empty_lists(python: str, swift: str) -> bool:
   """!Whether files differ only by empty lists that reading made: battle.entries() writes `"items": []` into data
   without items, so with Python's core a page that only shows something can change the file. The port leaves it.
   @param python  the file the Python core saved
   @param swift   the port's
   @return True when nothing else differs
   """
   try:
      own, other = json.loads(python), json.loads(swift)
   except ValueError:
      return False
   if not isinstance(own, dict) or not isinstance(other, dict):
      return False
   kept = {k: v for k, v in own.items() if v != [] or k in other}
   return len(kept) < len(own) and json.dumps(kept) == json.dumps(other)


class Editing:
   """!The editor's core and the port on copies of the same battle data."""

   def __init__(self, samples: list[Path], program: Path, page: str, only: str = "", having: str = "") -> None:
      """!Prepares the comparison.
      @param samples  battle manifests
      @param program  the port's development program
      @param page     the engine's code page
      @param only     the start of the calls to compare; empty for all
      @param having   a text one of a sample's files must have; empty for all samples
      """
      self.samples = [p for p in samples if (data := json.loads(p.read_text(encoding="utf-8"))).get("structure")
                      and any(having in f.read_text(encoding="utf-8") for f in (p, p.parent / data["structure"]))]
      self.program, self.page, self.only = program, page, only
      self.calls = [c for c in CALLS if c.name.startswith(only)]
      self.done, self.refused, self.stopped = Counter[str](), Counter[str](), Counter[str]()
      self.words = Counter[str]()

   def copy_sample(self, rng: random.Random, sample: Path, folder: Path) -> None:
      """!Copies a sample's files, sometimes damaged, into one folder for each side.
      @param rng     the source of randomness
      @param sample  its battle manifest
      @param folder  the case's folder
      """
      own = folder / "python"
      shutil.copytree(sample.parent, own, ignore=shutil.ignore_patterns("*.png", "__pycache__", "*.wav"))
      # Samples may share files of other folders; a copy has its own, since edits save them.
      data = json.loads(sample.read_text(encoding="utf-8"))
      for key in ("structure", "ruleset"):
         shutil.copy(sample.parent / data[key], own / Path(data[key]).name)
         data[key] = Path(data[key]).name
      for i, name in enumerate(data.get("effects", [])):
         shutil.copy(sample.parent / name, own / Path(name).name)
         data["effects"][i] = Path(name).name
      (own / sample.name).write_text(json.dumps(data, indent=3, ensure_ascii=False), encoding="utf-8")
      structure = json.loads((own / data["structure"]).read_text(encoding="utf-8"))
      compiles_scripts = any(c.name.startswith("save.") for c in self.calls)
      game.add(rng, own, sample.name, {**data, **structure}, not compiles_scripts)
      save_table.add(rng, own, {**data, **structure})
      if rng.random() < OLDER or self.only.startswith("stages.m"):
         game.make_older(rng, data, structure)
         (own / sample.name).write_text(json.dumps(data, indent=3, ensure_ascii=False), encoding="utf-8")
         (own / data["structure"]).write_text(json.dumps(structure, indent=3, ensure_ascii=False), encoding="utf-8")
      if rng.random() < DAMAGED:
         path = own / rng.choice([sample.name, data["structure"], data["structure"], data["ruleset"]])
         content = json.loads(path.read_text(encoding="utf-8"))
         keys = [k for k in content if isinstance(content[k], (dict, list)) and content[k]]
         if keys:
            damage.damage(rng, content[rng.choice(keys)])
         path.write_text(json.dumps(content, indent=3, ensure_ascii=False), encoding="utf-8")
      shutil.copytree(own, folder / "swift")

   def call(self, project: Any, call: Call, given: dict[str, Any]) -> Any:
      """!Runs one edit in the Python core.
      @param project  the open project
      @param call     what to call
      @param given    its arguments
      @return its result
      """
      module_name, name = call.name.rsplit(".", 1)
      module = importlib.import_module(f"capsule_studio.core.{call.module
                                                              or module_name}") if call.runs is None else None
      in_ruleset = module_name in RULESET_MODULES or call.ruleset
      doc = project.ruleset if in_ruleset else project.battle
      first = [project] if call.takes_project else [doc]
      if call.is_method:
         first, module = [], project
      given = copy.deepcopy(given)
      with doc.edit("change"):
         if call.runs is not None:
            return plain(call.runs(project, given))
         value = getattr(module, name)(*first, *[given.pop(k) for k in call.positional if k in given], **given)
         return plain(call.shape(value) if call.shape else value)

   def python(self, rng: random.Random, path: Path) -> tuple[list[dict[str, Any]], list[Any], dict[str, str]]:
      """!Makes random edits in the Python core.
      @param rng   the source of randomness
      @param path  the battle manifest
      @return the edits, their answers, and the saved files
      """
      from capsule_studio.core import battle
      from capsule_studio.core.document import DocumentError
      edits: list[dict[str, Any]] = []
      answers: list[Any] = []
      try:
         project = battle.BattleProject.open(path)
      except (DocumentError, OSError) as e:
         return [], [{"error": str(e)}], {}
      for _ in range(EDITS_PER_CASE):
         call = rng.choice(self.calls)
         try:
            made = {k: v for k, m in call.arguments.items() if (v := m(rng, project)) is not LeftOut}
         except (TypeError, ValueError, KeyError, AttributeError, IndexError):   # nothing to choose from in odd data
            continue
         edits.append({"name": call.name, "arguments": copy.deepcopy(made)})
         self.done[call.name] += 1
         try:
            value = self.call(project, call, made)
            answers.append({"ok": value if call.compared else None})
         except DocumentError as e:
            self.refused[call.name] += 1
            self.words[f"{call.name}: {str(e)[:60]}"] += 1
            answers.append({"error": str(e)})
         except Exception as e:   # noqa: BLE001 - odd data can stop the Python core
            self.stopped[f"{call.name}: {type(e).__name__}"] += 1
            edits.pop()
            break
      answers.append({"problem": project.validate()})
      project.save_all()
      files = {str(p.relative_to(path.parent)): p.read_text(encoding="utf-8")
               for p in sorted(path.parent.rglob("*")) if p.suffix in (".json", ".ceffect", ".cscript")}
      return edits, answers, files

   def run(self, rng: random.Random, count: int) -> list[str]:
      """!Compares random edits.
      @param rng    the source of randomness
      @param count  how many cases of some edits each
      @return what differs
      """
      wrong: list[str] = []
      for start in range(0, count, BATCH):
         with tempfile.TemporaryDirectory() as temporary:
            wrong += self.batch(rng, Path(temporary), min(BATCH, count - start))
      return wrong

   def batch(self, rng: random.Random, folder: Path, count: int) -> list[str]:
      """!Compares some cases in one run of the port's program.
      @param rng     the source of randomness
      @param folder  an empty folder
      @param count   how many cases
      @return what differs
      """
      cases = []
      for i in range(count):
         sample = rng.choice(self.samples)
         own = folder / str(i)
         self.copy_sample(rng, sample, own)
         cases.append((sample, own, *self.python(rng, own / "python" / sample.name)))
      answers = probe.ask(self.program, [
         {"call": "battle_edit", "path": str(own / "swift" / sample.name), "page": self.page, "edits": edits}
         for sample, own, edits, _answers, _files in cases])
      wrong = []
      for (sample, own, edits, expected, files), answer in zip(cases, answers, strict=True):
         line = self.compare(own, edits, expected, files, answer)
         if line:
            wrong.append(f"{sample.parent.name}: {line}")
      return wrong

   @staticmethod
   def compare(folder: Path, edits: list[Any], expected: list[Any], files: dict[str, str],
               answer: dict[str, Any]) -> str | None:
      """!Compares one case.
      @param folder    the case's folder
      @param edits     the edits
      @param expected  the Python core's answers
      @param files     the files it saved
      @param answer    the port's answer
      @return the first difference, or None
      """
      if "error" in answer:
         given = [{"error": answer["error"]}]
      else:
         given = answer["ok"]
      for i, (python, swift) in enumerate(zip(expected, given)):
         texts = [str(python.get(k) or "") for k in ("problem", "error", "ok")]
         if any(CRASH.search(t) for t in texts):
            continue
         python = json.loads(json.dumps(python).replace("/python/", "/swift/"))
         told = python.get("ok", 1) is not None or "ok" not in swift
         found = difference(python, swift) if told else ""
         if found and not (i < len(edits) and hides_scripts(edits[i]["name"], python, swift)):
            asked = json.dumps(edits[i], ensure_ascii=False)[:500] if i < len(edits) else ""
            return f"edit {i} {asked} after {[e['name'] for e in edits[:i]]}\n   at {found}"
      if len(expected) != len(given):
         return f"{len(expected)} answers, the port gives {len(given)}: {given[-1]}"
      for name, text in files.items():
         other = (folder / "swift" / name).read_text(encoding="utf-8")
         if other != text and not same_but_empty_lists(text, other):
            lines = zip(text.splitlines(), other.splitlines())
            # A side that did not save keeps the copy's spaces; the first line whose words differ says more.
            place = next((f"{a}\n   Swift:  {b}" for a, b in lines if a.strip() != b.strip()),
                         f"{len(text.splitlines())} lines\n   Swift:  {len(other.splitlines())} lines")
            return f"{name} differs after {json.dumps(edits, ensure_ascii=False)[-900:]}\n   Python: {place}"
      return None
