#!/usr/bin/env python3
"""!Compares Jade's script compiler with the engine's tools/script_compiler.py (see parity.py for how to run it).

The sources are the engine's sample games and test games, and every script text in the engine's compiler tests. The
random part changes single tokens of them, and single values of the manifests they name.
"""
from __future__ import annotations

import ast
import copy
import json
import re
import shutil
import sys
import tempfile
from pathlib import Path
from typing import Any

import parity

## Manifests of the engine with scripts.
MANIFESTS = "**/data/**/scripts.json"
## The engine's tests with script texts in them.
TESTS = ("test_script_compiler.py", "test_battle_calls.py", "test_battle_nurseries.py", "test_battle_combine.py",
         "test_field_actions.py", "test_field_rules.py", "test_world_tree.py", "test_battle_inventory.py",
         "test_battle_nursery.py", "test_battle_combine_ingredients.py", "test_battle_combine_results.py")
## Changed sources per round and manifest.
CHANGED = 60
## Changed texts of the engine's tests per round.
CHANGED_TEXTS = 1500
## Damaged manifests per round and manifest.
DAMAGED = 12
## Games with a record layout file per round.
LAYOUTS = 60
## A token of a source, roughly.
TOKEN = re.compile(r'"(?:[^"\\\n]|\\.)*"|[A-Za-z_][A-Za-z0-9_:.]*|\d+|->|&&|\|\||[=!<>+\-*/%|&]=|\S')
## Tokens put into sources.
EXTRA = ('"text"', "text:hello", "list:hello", "sprite:hello", "0", "1", "255", "256", "65536", "0x10", "-1",
         "4294967296",
         "var(x)", "flag(x)", "self(A)", "player", "self", "camera", "last", "selected", "{", "}", ";", "(", ")", "->",
         "nowait", "buffer(3)", '"{player}"', '"\\u1234"', '"\\x"', "at", "map", "world(Isles)")


def result_of(comp: Any) -> dict[str, Any]:
   """!What a compile made, as the probe gives it.
   @param comp  the engine's compiler after its run
   @return messages and result
   """
   messages = [f"{d.file or 'manifest'}{f':{d.line}:{d.col}' if d.line else ''}: {d.severity}: {d.message}"
               for d in comp.diags]
   r = comp.result
   if r is None:
      return {"messages": messages, "result": None}
   return {"messages": messages, "result": {
      "code": r["code"].hex(), "scripts": r["scripts"], "names": r["names"], "text": r["text"],
      "flag_first": r["flag_first"], "flag_bytes": r["flag_bytes"], "var_bytes": r["var_bytes"], "vars": r["vars"],
      "maps": [m[:3] for m in r["maps"]], "map_names": [m[3] for m in r["maps"]], "triggers": r["triggers"],
      "deps": r["deps"], "flag_names": r["flag_names"], "var_names": r["var_names"], "natives": r["natives"],
      "placeholders": r["placeholders"], "name_bytes": r["name_bytes"], "script_count": r["script_count"],
      "uses_self": sorted(r["uses_self"]), "save_bytes": comp.save_bytes()}}


def script_texts(engine: Path) -> list[str]:
   """!Every text in the engine's tests that looks like a script.
   @param engine  engine checkout
   @return the texts
   """
   found = []
   for name in TESTS:
      for node in ast.walk(ast.parse((engine / "tests" / name).read_text(encoding="utf-8"))):
         if isinstance(node, ast.Constant) and isinstance(node.value, str) and ";" in node.value:
            found.append(node.value)
   return sorted(set(found))


def absolute(manifest: dict[str, Any], folder: Path) -> dict[str, Any]:
   """!A manifest whose files may be read from another folder.
   @param manifest  the scripts manifest
   @param folder    its folder
   @return a copy with whole paths
   """
   out = copy.deepcopy(manifest)
   for key in ("assets", "world", "battle", "bestiary"):
      if isinstance(out.get(key), str):
         out[key] = str((folder / out[key]).resolve())
   return out


def is_expected(call: Any) -> bool:
   """!Whether a call gives a result or one of the tools' own errors, not a fault of Python on damaged data.
   @param call  the call
   @return whether it can be compared
   """
   try:
      call()
   except (OSError, ValueError):
      return True
   except Exception:   # e.g. a number where the tool adds texts: it never got a message of its own
      return False
   return True


def changed(both: parity.Both, text: str, others: list[str]) -> str:
   """!Changes a token of a source.
   @param both    the random numbers
   @param text    the source
   @param others  tokens to take another one from
   @return the changed source
   """
   tokens = list(TOKEN.finditer(text))
   if not tokens:
      return text
   at = both.random.choice(tokens)
   new = both.random.choice(("", at.group() + " " + at.group(), both.random.choice(others), both.random.choice(EXTRA)))
   return text[:at.start()] + new + text[at.end():]


def compare(both: parity.Both) -> None:
   """!Compares compiles of whole, changed and damaged games.
   @param both  both sides
   @return None
   """
   import script_compiler as sc

   def check(path: Path, note: str, sources: dict[str, str] | None = None, excluded: tuple[str, ...] = (),
             exact: bool = True) -> None:
      """!Compiles a manifest on both sides."""
      if not exact and not is_expected(lambda: sc.compile_file(path, sources, excluded_ops=excluded)):
         return
      both.check("scripts.compile", lambda: result_of(sc.compile_file(path, sources, excluded_ops=excluded)), note=note,
                 exact_errors=exact, path=str(path), sources=sources or {}, excluded=list(excluded))

   manifests = [p for p in sorted(both.engine.glob(MANIFESTS))
                if json.loads(p.read_text(encoding="utf-8")).get("schema") == "capsule.scripts/1"]
   texts = script_texts(both.engine)
   words = [m.group() for text in texts for m in TOKEN.finditer(text)]
   with tempfile.TemporaryDirectory() as folder:
      for path in manifests:
         check(path, path.name)
         manifest = json.loads(path.read_text(encoding="utf-8"))
         sources = {s: (path.parent / s).read_text(encoding="utf-8") for s in manifest.get("sources", [])
                    if (path.parent / s).is_file()}
         check(path, "excluded", None, ("Message", "Goto", "Jump", "End", "Call"))
         for _ in range(both.rounds * CHANGED if sources else 0):
            name = both.random.choice(sorted(sources))
            check(path, "changed", {name: changed(both, sources[name], words)})
         whole = absolute(manifest, path.parent)
         for source, text in sources.items():
            (Path(folder) / source).parent.mkdir(parents=True, exist_ok=True)
            (Path(folder) / source).write_text(text, encoding="utf-8")
         for _ in range(both.rounds * DAMAGED):
            damaged = both.damage(copy.deepcopy(whole))
            target = Path(folder) / "damaged.json"
            target.write_text(json.dumps(damaged), encoding="utf-8")
            check(target, json.dumps(damaged)[:300], exact=False)
      compare_texts(both, check, manifests, texts, words)
      compare_data(both, check, Path(folder))
      compare_layouts(both, check, Path(folder))


def compare_texts(both: parity.Both, check: Any, manifests: list[Path], texts: list[str], words: list[str]) -> None:
   """!Compares the script texts of the engine's tests, as sources of a game that has everything.
   @param both       both sides
   @param check      compiles a manifest on both sides
   @param manifests  the manifests
   @param texts      the script texts
   @param words      tokens
   @return None
   """
   games = [p for p in manifests if any(k in json.loads(p.read_text(encoding="utf-8")) for k in ("battle", "world"))]
   whole = ["{}",
            "flag seen; var x : u16; var v : u8; var y : u8 map 0..5;\nscript helper {{}}\nscript test {{ {} }}\n"]
   for text in texts:
      for shape in whole:
         path = both.random.choice(games)
         source = json.loads(path.read_text(encoding="utf-8"))["sources"][0]
         check(path, "test text", {source: shape.replace("{{", "{").replace("}}", "}").replace("{}", text)
                                   if shape != "{}" else text})
   for _ in range(both.rounds * CHANGED_TEXTS):
      path = both.random.choice(games)
      source = json.loads(path.read_text(encoding="utf-8"))["sources"][0]
      text = changed(both, both.random.choice(texts), words)
      check(path, "changed test text",
            {source: both.random.choice((text,
                                         f"flag seen; var x : u16; script helper {{}} script test {{ {text} }}"))})


def compare_data(both: parity.Both, check: Any, folder: Path) -> None:
   """!Compares games whose battle data or world is damaged.
   @param both    both sides
   @param check   compiles a manifest on both sides
   @param folder  a folder to write games into
   @return None
   """
   parts = ("field_effects", "field_actions", "step_effects", "combine_methods", "eggs", "nursery", "nurseries",
            "calls", "monster_layout")
   for case in ("calls", "combine_nurseries", "steps", "combine", "field"):
      source = both.engine / "tests" / "data" / case
      target = folder / case
      shutil.copytree(source, target)
      manifest = json.loads((source / "scripts.json").read_text(encoding="utf-8"))
      whole = absolute(manifest, source)
      battle_path = Path(whole["battle"])
      battle = json.loads(battle_path.read_text(encoding="utf-8"))
      structure = json.loads((battle_path.parent / battle["structure"]).read_text(encoding="utf-8"))
      whole["battle"] = str(target / "damaged_battle.json")
      battle["structure"] = "damaged_structure.json"
      (target / "damaged_battle.json").write_text(json.dumps(battle), encoding="utf-8")
      world = json.loads(Path(whole["world"]).read_text(encoding="utf-8")) if "world" in whole else None
      if world is not None:
         world["maps"] = {k: str((Path(whole["world"]).parent / v).resolve()) for k, v in world["maps"].items()}
         whole["world"] = str(target / "damaged_world.json")
      (target / "scripts.json").write_text(json.dumps(whole), encoding="utf-8")
      for _ in range(both.rounds * CHANGED * 3):
         broken = copy.deepcopy(structure)
         key = both.random.choice([k for k in parts if k in broken])
         if both.random.random() < 0.8:
            both.damage(broken[key]) if isinstance(broken[key], (dict, list)) and broken[key] else None
         (target / "damaged_structure.json").write_text(json.dumps(broken), encoding="utf-8")
         if world is not None:
            other = copy.deepcopy(world)
            if both.random.random() < 0.5:
               both.damage(other)
            (target / "damaged_world.json").write_text(json.dumps(other), encoding="utf-8")
         check(target / "scripts.json", f"damaged {case}", exact=False)


def compare_layouts(both: parity.Both, check: Any, folder: Path) -> None:
   """!Compares games without battle data whose manifest names a record layout file, whole and damaged.
   @param both    both sides
   @param check   compiles a manifest on both sides
   @param folder  a folder to write games into
   @return None
   """
   target = folder / "layout"
   target.mkdir()
   layout = {"schema": "capsule.record-layout/1", "stats": ["hp", "atk", "def"], "monster_layout": {
      "party_size": 4, "move_slots": 4, "roles": ["species_key", {"role": "level"}, "moves", "stat_genes",
                                                  {"custom": "ribbons", "width": 32}, {"custom": "marks", "width": 4,
                                                                                       "count": 3}]}}
   manifest = {"schema": "capsule.scripts/1", "sources": ["s.cscript"], "record_layout": "layout.json"}
   roles = ("species_key", "ribbons", "marks", "stat_genes", "level", "pp", "nothing", "128", "0")
   ranges = ("", "bits 0 16", "bits 16 16", "bits 0 32", "bits 31 1", "bits 4 0", "bits 1 2", "bits x")
   battle = str(both.engine / "samples" / "starter" / "battle.json")
   for _ in range(both.rounds * LAYOUTS):
      r = both.random
      given = both.damage(copy.deepcopy(layout)) if r.random() < .4 else layout
      (target / "layout.json").write_text(json.dumps(given), encoding="utf-8")
      extra = r.choice(({}, {}, {}, {"record_layout": 3}, {"record_layout": "none.json"}, {"battle": battle},
                        {"placeholders": {"level": {"record": "level", "slot": r.randrange(6)}}}))
      (target / "scripts.json").write_text(json.dumps({**manifest, **extra}), encoding="utf-8")
      read = (f"role_get({r.randrange(5)}, {r.choice(roles)}{r.choice(('', ', 1', ', 4'))}) {r.choice(ranges)} "
              f"-> var({r.choice('xv')});")
      check(target / "scripts.json", f"layout: {read}", {"s.cscript": f"var x : u16; var v : u8;\n"
                                                         f"script test {{ {read} }}\n"}, exact=False)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
