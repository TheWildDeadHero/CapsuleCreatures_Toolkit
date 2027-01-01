#!/usr/bin/env python3
"""!Compares how the native program reads and checks extension manifests with the Python editor: the engine's samples,
then damaged copies of them with usage records, sizes and sources.

   compare_vm_extensions.py --engine E --toolkit T --native PROGRAM [--rounds N] [--seed S]
"""
from __future__ import annotations

import argparse
import json
import os
import random
import re
import sys
import tempfile
from pathlib import Path
from typing import Any

from parity_tools import compare, damaged, native_results

## The engine's manifests.
MANIFESTS = ["src/script/script_vm.json", "apps/sandbox_battle_vm/data/sandbox_vm_ext.json",
             "tests/data/vm_ext/battle_alias_vm_ext.json", "tests/data/vm_ext/script_natives_vm_ext.json",
             "tests/data/vm_ext/anim_alias_vm_ext.json"]
## Values that mean something in a manifest.
WORDS = [
   "native", "alias", "generic", "script", "battle", "anim", "main", "args", "ref", "code", "u16", "proven", "pending",
   "jump", "copy", "pause", "modify", "target", "var", {
      "const": 5
   }, {
      "const": "equal"
   }, {
      "ref": {
         "id": 5000
      }
   }, {
      "ref": {
         "kind": "code",
         "id": 9
      }
   }, {
      "ref": "x"
   }, {
      "expands": [{
         "op": "nop"
      }],
      "parity": "proven"
   }, "cmd_slide", 64
]
## Messages about a text or list that Python walks through as if it were an object: any refusal will do.
WALKED = re.compile(r"has no parameter ([^']|'.'$)|operand 'op\d+' has an unknown type '.'$")
## Lines of a size listing.
LISTING = [
   "08000100 00000040 T (anonymous namespace)::cmd_slide(vm::Machine&, void*)", "08000100 00000020 t cmd_slide_both",
   "08000000 00000010 W sample::wheels::run(int)",
   "08000000 0000001c T sample::wheels::deep::(anonymous namespace)::x(int)",
   "08000000 00000008 T sample::wheelsets::run()", "08000000 00000008 T sample::beacons::light.constprop.0",
   "08000000 00000008 b sample::beacons::data", "", "  U nothing", "08000000 zz T bad", "08000000 00000003 T spin_wheel"
]
## Lines of a source.
SOURCE = [
   "void cmd_slide(vm::Machine& m, void* context)", "static void cmd_slide_both([[maybe_unused]] Machine& m)",
   "void cmd_other(capsule::battle::vm::Machine & m)", "   void cmd_declared(Machine& m);",
   "void\ncmd_split(Machine& m)", "int cmd_no(Machine& m)", "void cmd_player(anim::Player& p)",
   "void cmd_wrong(MyMachine& p)", "// NATIVE_SPIN_WHEEL", 'names = {"light_beacon", "ring_bell"};',
   "xNATIVE_RING_BELL", "NATIVE_LIGHT_BEACON,", '"ring"bell"'
]


def main() -> int:
   """!Runs the comparison.
   @return 1 when something differs
   """
   parser = argparse.ArgumentParser(description=__doc__)
   parser.add_argument("--engine", type=Path, required=True)
   parser.add_argument("--toolkit", type=Path, required=True)
   parser.add_argument("--native", required=True)
   parser.add_argument("--rounds", type=int, default=400)
   parser.add_argument("--seed", type=int, default=1)
   args = parser.parse_args()
   os.environ["CAPSULE_ENGINE"] = str(args.engine)
   sys.path.insert(0, str(args.toolkit / "editor"))
   from capsule_studio.core import vm_ext   # pylint: disable=import-outside-toplevel
   rng = random.Random(args.seed)
   whole = [json.loads((args.engine / name).read_text("utf-8")) for name in MANIFESTS]
   calls: list[dict[str, Any]] = [{
      "call": "vm_extensions",
      "manifests": [str(args.engine / name)]
   } for name in MANIFESTS]

   def wanted(call: dict[str, Any]) -> Any:
      """!What the Python editor reads.
      @param call  the call
      @return the result
      """
      try:
         ext = vm_ext.load([Path(p) for p in call["manifests"]], [Path(p) for p in call.get("usage", [])],
                           Path(call["sizes"]) if call.get("sizes") else None)
         rows = [[
            r.table, r.id, r.name, r.kind, r.manifest, r.owner, r.tier, r.waits, r.size, r.symbol, r.reason, r.operands,
            r.steps, r.parity, r.glitch, r.uses, r.gba_bytes, r.implemented, r.milestone, r.owner_bytes
         ] for r in ext.rows]
         return json.loads(json.dumps({"ok": {"rows": rows, "errors": ext.errors, "warnings": ext.warnings,
                                              "report": vm_ext.report_text(ext)}}))
      except vm_ext.ExtensionError as e:
         # a key that is missing or a value Python itself refuses has no message of its own
         own = isinstance(e.__context__, vm_ext.tool().ManifestError) or "base 16" in str(e)
         own = own and not WALKED.search(str(e))
         return {"error": str(e)} if own else {"crash": True}
      except (TypeError, AttributeError):
         return {"crash": True}

   with tempfile.TemporaryDirectory() as holder:
      for i in range(args.rounds):
         folder = Path(holder) / str(i)
         folder.mkdir()
         call: dict[str, Any] = {"call": "vm_extensions", "manifests": []}
         for name, data in rng.sample(list(zip(MANIFESTS, whole)), rng.choice([1, 1, 2, 3])):
            data = json.loads(json.dumps(data))
            data.setdefault("dispatch", {}).pop("sources", None)
            if rng.random() < 0.6:
               data["dispatch"]["sources"] = ["a.cpp", "b.cpp"][:rng.choice([1, 2])]
            if rng.random() < 0.3 and "natives" not in name:
               data["dispatch"]["native_prefix"] = rng.choice(["cmd_", "", "cmd_s"])
               data["dispatch"]["helpers"] = ["cmd_other"]
            if rng.random() < 0.7:
               data = damaged(data, rng, WORDS)
            (folder / Path(name).name).write_text(json.dumps(data), "utf-8")
            call["manifests"].append(str(folder / Path(name).name))
         for source in ("a.cpp", "b.cpp"):
            (folder / source).write_text("\n".join(rng.sample(SOURCE, rng.randrange(len(SOURCE)))), "utf-8")
         if rng.random() < 0.5:
            record: Any = {"schema": "capsule.vm-usage/1", "vm": rng.choice(["battle", "anim"]), "bank": "b",
                           "ops": {"goto": 2, "slide": 4, "delay": 1, "none": 1}}
            if rng.random() < 0.3:
               record = {"schema": "capsule.usage/1", "used": {"script.native": {"spin_wheel": 2, "x": 1}}}
            (folder / "u.json").write_text(json.dumps(damaged(record, rng) if rng.random() < 0.15 else record), "utf-8")
            call["usage"] = [str(folder / "u.json")] * rng.choice([1, 2])
         if rng.random() < 0.5:
            (folder / "nm.txt").write_text("\n".join(rng.sample(LISTING, rng.randrange(1, 9))), "utf-8")
            call["sizes"] = str(folder / "nm.txt")
         calls.append(call)
      return 1 if compare(calls, native_results(args.native, args.engine, calls), wanted) else 0


if __name__ == "__main__":
   sys.exit(main())
