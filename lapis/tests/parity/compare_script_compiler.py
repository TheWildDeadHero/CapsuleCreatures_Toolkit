#!/usr/bin/env python3
"""!Compares the native script compiler with the engine's: every scripts manifest of the engine, then the same with
changed sources and changed manifests. Every diagnostic, every field of the bank, the save shapes and their remaps
must be the same.

   python3 compare_script_compiler.py --engine ENGINE --native PROGRAM [--rounds N] [--seed N] [--only TEXT]
"""
from __future__ import annotations

import argparse
import copy
import json
import random
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path
from typing import Any

## Manifests the sources of a build are made from, not the engine's own data.
SKIPPED_FOLDERS = ("build", "node_modules")
## Characters of a difference shown.
SHOWN = 300
## Differences shown.
MOST_SHOWN = 12
## How often a token becomes another of its kind.
SAME_KIND = 0.6
## Numbers near the limits of the operands.
NUMBERS = [
   "0", "1", "3", "4", "5", "7", "8", "9", "10", "16", "31", "32", "63", "64", "127", "128", "255", "256", "5999",
   "6000", "32767", "32768", "65535", "65536", "0x7FFFFFFF", "0x80000000", "99999999999999999999"
]
## Values a manifest's setting is changed to.
VALUES = [None, True, False, 0, 1, 2, -1, 20, 33, 1.5, "", "x", "base", [], ["base"], ["x", "x"], [1], {}, {"a": 1},
          {"a": True}, {"a": {}}, {"a": {"var": "x"}}, {"A": {"var": "x"}}, {"a": {"max": 0}}, {"a": {"max": 5}},
          {"a": {"var": "x", "max": 1}}, {"resume": "next_frame"}, {"resume": "x"}, {"zz": 1}, {"vars": "wrap"},
          {"who": {"name": 8}}, {"who": {"name": 0}}, {"who": {"var": "nope"}}, {"who": {"term": "t"}},
          {"who": {"record": "level"}}, {"who": {"record": "level", "slot": 9}}, {"t": "text"}, {"t": {"one": "a"}},
          "missing.json", "layout.json"]
## Record layouts a manifest without a battle names: good ones, and ones with something wrong.
ROLES = [
   "species_key", "level", {
      "custom": "ribbons",
      "width": 27
   }, {
      "role": "nickname",
      "count": 10
   }, {
      "custom": "gender",
      "width": 2
   }
]
LAYOUTS = [{
   "schema": "capsule.record-layout/1",
   "stats": ["hp", "speed"],
   "monster_layout": {
      "party_size": 3,
      "move_slots": 2,
      "roles": ROLES
   }
}, {
   "schema": "capsule.record-layout/1",
   "stats": ["hp"],
   "monster_layout": ["seed", "level", "stat_genes", "friendship"]
}, {
   "schema": "capsule.record-layout/1",
   "stats": [],
   "monster_layout": ["level"]
}, {
   "schema": "capsule.record-layout/1",
   "stats": ["hp"] * 33,
   "monster_layout": ["level"]
}, {
   "schema": "capsule.record-layout/1",
   "stats": ["hp"],
   "monster_layout": {
      "party_size": 9,
      "roles": ["level"]
   }
}, {
   "schema": "capsule.record-layout/1",
   "stats": ["hp"],
   "monster_layout": ["level", "level"]
}, {
   "schema": "capsule.record-layout/1",
   "stats": ["hp"],
   "monster_layout": [{
      "custom": "x",
      "width": 32,
      "count": 99
   }]
}, {
   "schema": "capsule.record-layout/1",
   "stats": ["hp"]
}, {
   "schema": "capsule.battle/1"
}, {
   "schema": 1,
   "x": 2
}, []]
## Statements that read a record, tried with every layout.
ROLE_STATEMENTS = [
   "role_get(0, ribbons) bits 19 1 -> var(v);", "role_get(2, level) -> var(v);",
   "role_get(0, seed) bits 0 31 -> var(v);", "role_get(1, 0x81) bits 1 2 -> var(v);", "role_set(0, gender, 3);",
   "role_get(0, 0x9F) bits 31 1 -> var(v);", "role_get(0, level) bits 4 5 -> var(v);",
   "role_get(0, nickname, 9) bits 0 0 -> var(v);", "party forget 2 1;", "party forget 2;",
   "boxes find move 33 -> var(v);", "boxes find 33 -> var(v);", "boxes free -> var(v);", "member 1 owner -> var(v);",
   "stat get seen -> var(v);", "stat get held -> var(v);", "stat get none -> var(v);", "stat get -> var(v);",
   "stat get 5 -> var(v);"
]
## The settings changed.
KEYS = ["schema", "sources", "game", "games", "stack_depth", "assets", "world", "placeholders", "terms", "battle",
        "save_history", "object_base", "warn_unused", "glitches", "vm", "name_kinds", "counters", "stats", "stats_port",
        "bestiary", "record_layout", "other", "editor"]


def bank_of(compiled: Any, shapes: Any) -> dict[str, Any]:
   """!What a compile of the engine gives, as the native program prints it.
   @param compiled  the engine's Compiler
   @param shapes    the engine's save_shape module
   @return the dump
   """
   field = compiled.world_field or {}
   out: dict[str, Any] = {"diagnostics": [str(d) for d in compiled.diags],
                          "override_sets": [str(n) for n in field.get("override_sets", [])]}
   if compiled.errors():
      return out
   r = dict(compiled.result)
   r["code"] = r["code"].hex()
   r["text"] = bytes(r["text"]).hex()
   r["waits"] = sorted(n for n, waits in r["waits"].items() if waits)
   r["uses_self"] = sorted(r["uses_self"])
   out["bank"] = r
   out["shapes"] = [[s["bank"], s["bytes"], s["entries"], s["hash"]] for s in shapes.shapes(compiled)]
   out["unrecorded"] = shapes.unrecorded(compiled, compiled.save_history)
   out["remaps"] = [[m["sub_bank"], m["bank"], m["from_hash"], m["from_bytes"], m["moves"]]
                    for m in shapes.remaps(compiled, compiled.save_history)]
   return json.loads(json.dumps(out))


def changed_text(text: str, tokens: list[Any], words: list[str], rng: random.Random) -> str:
   """!A source with a few of its tokens changed.
   @param text    the source
   @param tokens  its tokens
   @param words   words to put in
   @param rng     the random numbers
   @return the new source
   """
   starts = [0]
   for line in text.split("\n"):
      starts.append(starts[-1] + len(line) + 1)
   spans = []
   for i, t in enumerate(tokens[:-1]):
      begin = starts[t.line - 1] + t.col - 1
      after = tokens[i + 1]
      end = starts[after.line - 1] + after.col - 1 if after.kind != "eof" else len(text)
      spans.append((begin, end))
   if not spans:
      return text
   edits = {}
   for _ in range(rng.choice([1, 1, 1, 2, 3])):
      k = rng.randrange(len(spans))
      begin, end = spans[k]
      own = text[begin:end]
      if rng.random() < SAME_KIND:   # a token of the same kind: the source still parses
         alike = [i for i, t in enumerate(tokens[:-1]) if t.kind == tokens[k].kind and t.kind != "sym"]
         if alike:
            begin_of, end_of = spans[rng.choice(alike)]
            new = rng.choice(NUMBERS) + " " if tokens[k].kind == "number" and rng.random(
            ) < 0.5 else text[begin_of:end_of]
            edits[begin] = (end, new)
            continue
      other = spans[rng.randrange(len(spans))]
      edits[begin] = (end, rng.choice(["", own + own, rng.choice(words) + " ", own + rng.choice(words) + " ",
                                       text[other[0]:other[1]], rng.choice(words) + " ", rng.choice(words) + " "]))
   out = text
   for begin in sorted(edits, reverse=True):
      end, new = edits[begin]
      out = out[:begin] + new + out[end:]
   return out


def main() -> int:
   """!Runs the comparison.
   @return the exit status
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=30, help="changed sources and manifests of each manifest")
   parser.add_argument("--seed", type=int, default=1)
   parser.add_argument("--only", default="", help="manifests whose path has this text")
   options = parser.parse_args()
   holder = tempfile.TemporaryDirectory()
   # The changed manifests stand beside the engine's own: in a copy.
   engine = Path(holder.name) / "engine"
   shutil.copytree(options.engine.resolve(), engine, ignore=shutil.ignore_patterns(".git", *SKIPPED_FOLDERS))
   sys.path.insert(0, str(engine / "tools"))
   import save_shape
   import script_compiler as compiler
   rng = random.Random(options.seed)
   manifests = []
   for path in sorted(engine.rglob("*.json")):
      if any(part in SKIPPED_FOLDERS for part in path.parts) or options.only not in str(path):
         continue
      try:
         data = json.loads(path.read_text(encoding="utf-8"))
      except ValueError:
         continue
      if isinstance(data, dict) and data.get("schema") == "capsule.scripts/1":
         manifests.append((path, data))
   vm = json.loads((engine / "src/script/script_vm.json").read_text(encoding="utf-8"))
   words = sorted({v["word"] for e in vm["enums"] for v in e["values"] if v.get("word")} | set(compiler.KEYWORDS))
   words += [
      "0", "1", "2", "255", "256", "65535", "65536", "0x7FFFFFFF", "4294967295", "99999999999999999999", "-1", "-5",
      ";", "{", "}", "(", ")", ",", "->", "+=", "/=", "==", "!", "&&", "||", ":", "..", '"text"', '"{x}"', '"é{"',
      "text:a", "sprite:a", "list:b", "$", "/*", "//", '"', "camera", "last", "selected", "item", "pay", "in", "at",
      "nowait", "checked", "darkness", "mart", "counter", "stat", "menu", "name", "prop", "order", "fade", "door",
      "weather", "movement", "step", "glitch", "silent", "species", "raise", "research", "held", "regional", "text",
      "loose", "var(x)", "flag(x)", "script(main)", "map(x)", "world(x)", "pos_x(self)", "self(A)", "nursery",
      "contact", "combine", "party", "battle", "encounter", "dex", "plot", "clock", "field_effect", "field_action",
      "flight"
   ]
   calls: list[dict[str, Any]] = []
   labels = []
   written = []
   for path, data in manifests:
      calls.append({"call": "scripts", "path": str(path)})
      labels.append(str(path.relative_to(engine)))
      sources = {}
      for name in data.get("sources", []):
         try:
            sources[name] = (path.parent / name).read_text(encoding="utf-8")
            compiler.tokenize(sources[name], name)
         except (OSError, UnicodeDecodeError, compiler.ScriptError):
            sources.pop(name, None)
      for k in range(options.rounds):
         if not sources:
            break
         name = rng.choice(sorted(sources))
         text = changed_text(sources[name], compiler.tokenize(sources[name], name), words, rng)
         calls.append({"call": "scripts", "path": str(path), "texts": {name: text}})
         labels.append(f"{path.relative_to(engine)} source {k}")
      for k in range(options.rounds // 3):
         changed = copy.deepcopy(data)
         for _ in range(rng.choice([1, 1, 2])):
            key, value = rng.choice(KEYS), rng.choice(VALUES)
            # Python counts true as the number 1 and prints it as True: a depth is a number here.
            changed[key] = int(value) if key == "stack_depth" and isinstance(value, bool) else value
         file = path.with_name(f".compare_{k}_{path.name}")
         written.append((file, json.dumps(changed)))
         calls.append({"call": "scripts", "path": str(file)})
         labels.append(f"{path.relative_to(engine)} manifest {json.dumps(changed)[:200]}")
   folder = Path(holder.name) / "layouts"
   folder.mkdir()
   for k, layout in enumerate([*LAYOUTS, None]):
      (folder / f"layout{k}.json").write_text(json.dumps(layout), encoding="utf-8")
      for name, keys in (("named", {
            "record_layout": f"layout{k}.json"
      }), ("none", {}), ("number", {
            "record_layout": k
      }), ("battle", {
            "record_layout": f"layout{k}.json",
            "battle": "none.json"
      })):
         file = folder / f"{name}{k}.json"
         written.append((file, json.dumps({"schema": "capsule.scripts/1", "sources": ["a.cscript"], **keys,
                                           "placeholders": {"who": {"record": "level"}},
                                           "stats": {"held": {}, "seen": {"var": "w"}}})))
         for statement in ROLE_STATEMENTS:
            calls.append({"call": "scripts", "path": str(file),
                          "texts": {"a.cscript": f"var v : u8;\nvar w : u16;\nscript s {{ {statement} }}"}})
            labels.append(f"{name} layout {k}: {statement}")
   with holder:
      for file, text in written:
         file.write_text(text, encoding="utf-8")
      file = Path(holder.name) / "calls.json"
      file.write_text(json.dumps(calls), encoding="utf-8")
      done = subprocess.run([options.native, "--engine", str(engine), "developer", "compile", str(file)],
                            capture_output=True, text=True)
      print(done.stderr[-2000:], end="")
      results = [json.loads(line) for line in done.stdout.split("\n") if line]
      different = crashed = valid = 0
      for i, call in enumerate(calls):
         try:
            wanted = {"ok": bank_of(compiler.compile_file(call["path"], call.get("texts")), save_shape)}
         except Exception as e:   # noqa: BLE001 (the engine's own crash on damaged data: nothing to compare with)
            crashed += 1
            if i < len(results) and "ok" in results[i] and not results[i]["ok"]["diagnostics"]:
               print(f"{labels[i]}: the engine stops with {type(e).__name__}: {e}; the native compiler accepts it")
            continue
         valid += "bank" in wanted["ok"]
         found = results[i] if i < len(results) else None
         if wanted != found:
            different += 1
            if different <= MOST_SHOWN:
               print(f"--- {labels[i]}")
               show(wanted["ok"], (found or {}).get("ok", found) or {})
   print(
      f"{len(calls) - different} of {len(calls)} compiles are the same ({valid} without errors, the engine's compiler "
      f"stopped at {crashed}) of {len(manifests)} manifests")
   return 1 if different else 0


def show(wanted: Any, found: Any, at: str = "") -> None:
   """!Prints where two dumps differ.
   @param wanted  the engine's
   @param found   the native one
   @param at      the place
   @return None
   """
   if isinstance(wanted, dict) and isinstance(found, dict):
      for key in [*wanted, *(k for k in found if k not in wanted)]:
         if wanted.get(key) != found.get(key):
            show(wanted.get(key), found.get(key), f"{at}.{key}")
   elif isinstance(wanted, list) and isinstance(found, list) and at == ".diagnostics":
      for k in range(max(len(wanted), len(found))):
         a, b = (x[k] if k < len(x) else None for x in (wanted, found))
         if a != b:
            print(f"   {at}[{k}]\n      engine {str(a)[:SHOWN]}\n      native {str(b)[:SHOWN]}")
            break
   else:
      print(f"   {at}\n      engine {str(wanted)[:SHOWN]}\n      native {str(found)[:SHOWN]}")


if __name__ == "__main__":
   sys.exit(main())
