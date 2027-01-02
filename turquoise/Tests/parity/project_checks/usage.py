"""!Build usage and exclusion manifests: what a build folder says of a game, and saving random choices."""
from __future__ import annotations

import random
from pathlib import Path
from typing import Any

from .case import Case, dumped, spoiled

## The game.
GAME = "demo"
## Its GBA program's symbols.
SYMBOLS = ("_ZN7capsule6script3runEv", "_ZN7capsule3seq4tickEv", "_ZN7capsule7storage3BoxC1Ev", "_ZN4game3mapE", "main",
           "_ZZN7capsule3map4stepEvE5count", "_ZTVN7capsule4text6WindowE", "__aeabi_idiv", "_ZN7capsule3rng4nextEv",
           "_ZN12_GLOBAL__N_15tableE", "_ZNK7capsule6battle5Rules3maxEi", "__main_from_arm", "gfx_table", "_ZL3low")
## Remarks of a check.
REMARKS = ("error: module seq is excluded but used", "note: script op Shop could be excluded", "warning: odd",
           "exclude_check: 1 errors", "")


def cases(rng: random.Random, count: int, _engine: Path) -> list[Case]:
   """!The cases.
   @param rng    the random source
   @param count  how many
   @return them
   """
   from capsule_studio.core import exclusion, project
   usage_tool, exclude_tool = exclusion.tools()
   script_ops = exclude_tool.script_ops()
   effects = exclusion.effect_lists()

   def report() -> dict[str, Any]:
      """!A random usage report, made by the engine's own tool.
      @return the report
      """
      import tempfile
      with tempfile.TemporaryDirectory() as folder:
         script = Path(folder) / "scripts.json"
         ops = rng.sample(script_ops, rng.randrange(1, 12))
         usage_tool.write_record(script, GAME, "script", {"script.op": {o: rng.randrange(1, 9) for o in ops}})
         battle = Path(folder) / "battle.json"
         used = {"battle.feature": {"moves": 4}, "effect.op": {"RecruitRate": 1, "Push8": 3},
                 "effect.ref": {rng.choice(effects["effect_refs"][1]): 2}}
         usage_tool.write_record(battle, GAME, "battle", used)
         target = Path(folder) / "all.json"
         import contextlib
         import io
         with contextlib.redirect_stdout(io.StringIO()):
            usage_tool.main(["merge", str(script), *([str(battle)] if rng.random() < 0.7 else []), "--game", GAME,
                             "--out", str(target)])
         return usage_tool.read_report(target)

   def read(root: Path, chosen: dict[str, list[str]] | None) -> Any:
      """!What is shown, after saving a choice when there is one.
      @param root    the case's folder
      @param chosen  the names by list, or None
      @return the answer
      """
      doc = project.open_project(root / "game/reference/project.json")
      usage = exclusion.read_build(root / "build", exclusion.game_name(doc))
      manifest = exclusion.read_manifest(doc)
      saved = None
      if chosen is not None:
         manifest = exclusion.build_manifest(usage, chosen["modules"], chosen["script_ops"], manifest, chosen)
         path, added = exclusion.save(doc, manifest)
         saved = [str(path), added]
         doc.save()
      return [saved,
              [[r.name, r.used_by, r.excludable, r.suggested, r.game_code, r.excluded, r.gba_bytes]
               for r in exclusion.module_rows(usage, manifest)],
              [["script_ops", r.name, r.emitted, r.suggested, r.excluded, False]
               for r in exclusion.op_rows(usage, manifest)] +
              [[r.key, r.name, r.uses, r.suggested, r.excluded, r.core] for r in exclusion.effect_rows(usage, manifest)],
              [[r.name for r in exclusion.filter_effect_rows(exclusion.effect_rows(usage, manifest), "", "", state)]
               for state in exclusion.EFFECT_STATES],
              [list(f) for f in usage.findings]]

   out = []
   for _ in range(count):
      found = report()
      files: dict[str, str | bytes] = {}
      if rng.random() < 0.95:
         files[f"build/usage/{GAME}.json"] = dumped(found)
      if rng.random() < 0.8:
         suggested = exclude_tool.generate(found, {}, script_ops, "usage/demo.json")
         files[f"build/usage/{GAME}.exclude.json"] = dumped(
            suggested if rng.random() < 0.9 else spoiled(rng, suggested))
      if rng.random() < 0.6:
         files[f"build/usage/{GAME}.exclude-check.txt"] = "\n".join(rng.choices(REMARKS, k=4))
      if rng.random() < 0.7:
         files[rng.choice(("build/", "build/a/b/")) + f"capsule_{GAME}.nm"] = "".join(
            f"{0x8000000 + 32 * k:08x} {rng.randrange(1, 900):08x} {rng.choice('TtRrBbDdVA')} {s}\n"
            for k, s in enumerate(rng.sample(SYMBOLS, rng.randrange(len(SYMBOLS) + 1))))
      data: dict[str, Any] = {"schema": "capsule.project/1", "name": GAME}
      if rng.random() < 0.05:
         data["name"] = rng.choice(("", 3))
      if rng.random() < 0.5:
         data["exclude"] = rng.choice(("reference/exclude.json", "own/x.json", "own/x.json", 4))
         old = {"schema": "capsule.exclude/1", "game": GAME,
                "modules": [{"name": "seq", "reason": "own"}, {"name": "growth"}],
                "script_ops": [{"name": rng.choice(script_ops), "reason": "Größe"}]}
         if rng.random() < 0.8:
            files[f"game/{data['exclude']}"] = dumped(old if rng.random() < 0.8 else spoiled(rng, old))
      files["game/reference/project.json"] = dumped(data)
      chosen = None
      if rng.random() < 0.7:
         chosen = {"modules": rng.choices(exclude_tool.EXCLUDABLE_MODULES if hasattr(exclude_tool, "EXCLUDABLE_MODULES")
                                          else ["seq", "growth", "storage"], k=rng.randrange(4)),
                   "script_ops": rng.choices(script_ops, k=rng.randrange(5))}
         chosen.update({k: rng.sample(list(v[1]), rng.randrange(len(v[1]) + 1)) for k, v in effects.items()})
      out.append(Case("usage", {"path": "@/game/reference/project.json", "build": "@/build", "chosen": chosen},
                      lambda root, c=chosen: read(root, c), files))
   return out
