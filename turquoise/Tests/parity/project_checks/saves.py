"""!Save shapes with their history, the game's own block of a save, and upgrades of older games (with a made-up engine
that has steps, as the real one has none yet)."""
from __future__ import annotations

import copy
import random
import sys
from pathlib import Path
from typing import Any

from .case import HERE, Case, JsonDict, dumped, spoiled
from .games import seen

## Sub-banks a history may record.
BANKS = ("flags.permanent", "flags.map", "vars.permanent", "vars.daily", "names", "odd")
## An upgrade step of the made-up engine.
STEP = '''"""!Made-up steps."""
from migrations import step


@step("capsule.map", 1, "2026.12.01.0600", "Layers have names.")
def map_1_to_2(data, context):
   data["schema"] = "capsule.map/2"
   if data.get("bad"):
      data["schema"] = "odd"
   if data.get("adds"):
      context.add_file("extra.json", {"schema": "capsule.x/1"})
   context.note("look at it")
   return data


@step("capsule.map", 2, "2026.12.02.0600", "Layers have colors.")
def map_2_to_3(data, context):
   data["schema"] = "capsule.map/3"
   data["colors"] = [1, 2]
   return data
'''


def _scripts(rng: random.Random) -> str:
   """!A source with flags and variables.
   @param rng  the random source
   @return its text
   """
   lines = [f"flag f{i}{rng.choice(('', ' : map', ' : daily', ' : area'))};" for i in range(rng.randint(0, 9))]
   for i in range(rng.randint(0, 5)):
      kind = rng.choice(("u8", "u8 0..9", "u16", "u16 3..999", "u32", "u8 map", "u16 daily", "u8 -5..5"))
      lines.append(f"var v{i} : {kind};")
   return "\n".join(rng.sample(lines, len(lines)) + ["script a {", "   end;", "}"])


def _history(rng: random.Random) -> Any:
   """!A save history.
   @param rng  the random source
   @return its value
   """
   shapes = []
   for _ in range(rng.randint(0, 3)):
      bank = rng.choice(BANKS[:-1])
      entries: list[Any] = [f"f{i}" for i in range(rng.randint(0, 4))]
      if bank.startswith("vars"):
         entries = [[f"v{i}", i, 1, 0] + rng.choice(([], [0, 9])) for i in range(rng.randint(0, 3))]
      elif bank == "names":
         entries = [["player", 0, 7]]
      shapes.append({"bank": bank, "bytes": 3, "entries": entries} if rng.random() < 0.9 else
                    {"bank": bank, "entries": entries})
   history = {"format": "capsule.save_history/1", "shapes": shapes}
   return spoiled(rng, history) if rng.random() < 0.15 else history


def cases(rng: random.Random, count: int, engine: Path) -> list[Case]:
   """!The cases.
   @param rng     the random source
   @param count   how many
   @param engine  the engine's folder
   @return them
   """
   from capsule_studio.core import game_block, save_shapes
   from capsule_studio.core import engine as engine_core
   from capsule_studio.core.document import DocumentError

   def shapes(folder: Path) -> Any:
      """!Reads the shapes and records them."""
      manifest = folder / "scripts.json"
      rows = [[r["bank"], f"0x{r['hash']:08X}", r["bytes"], r["entries"],
               r["recorded"]] for r in save_shapes.rows(manifest)]
      older = [[m["bank"], f"0x{m['from_hash']:08X}", m["kept"], m["dropped"]] for m in save_shapes.remaps(manifest)]
      added = save_shapes.record(manifest)
      return [rows, older, added, [u.split()[0] for u in save_shapes.unrecorded(manifest)]]

   class Save:
      """!A test save's document, as far as the block needs it."""

      def __init__(self, data: JsonDict) -> None:
         self.data = data

   def block(folder: Path, data: JsonDict, steps: list[list[Any]], image: str | None) -> Any:
      """!Changes a test save's block."""
      save: Any = Save(copy.deepcopy(data))
      refusals = []
      for step in steps:
         try:
            if step[0] == "set":
               game_block.set_game(save, step[1], step[2], bytes(step[3]))
            elif step[0] == "write":
               game_block.set_bytes(save, step[1], bytes(step[2]))
            elif step[0] == "read":
               game_block.from_image(save, folder / step[1][len(HERE):])
            else:
               game_block.clear_game(save)
         except DocumentError as error:
            refusals.append(str(error))
      made = game_block.with_game((folder / image).read_bytes(), save) if image else b""
      return [refusals, save.data, game_block.check_game(save), (game_block.lines(save) or [None])[0], list(made),
              [list(r) for r in game_block.hex_rows(save)]]

   def upgrade(folder: Path, is_applied: bool) -> Any:
      """!Upgrades a game with the made-up engine's steps, in a Python of its own: steps register once."""
      from capsule_studio.core import upgrades
      tools = folder / "engine/tools"
      kept = {n: sys.modules.pop(n) for n in list(sys.modules) if n == "migrate_project" or n.startswith("migrations")}
      sys.path.insert(0, str(tools))
      try:
         import migrate_project
         upgrades.tool = lambda: migrate_project   # type: ignore[assignment]
         plan = upgrades.plan(folder / "game")
         if plan.refused:   # nothing is upgraded then, so Turquoise tells only why
            return [0, [], [], plan.refused, "", False]
         done = upgrades.apply(plan) if is_applied and not plan.refused else None
         return [len(plan.files), plan.lines(), plan.notes(), plan.refused,
                 upgrades.describe(plan) if plan.files else "", done is not None]
      finally:
         sys.path.remove(str(tools))
         for n in [n for n in sys.modules if n == "migrate_project" or n.startswith("migrations")]:
            del sys.modules[n]
         sys.modules.update(kept)

   layout = engine_core.tool("save_layout")
   tools = {f"engine/tools/{p.relative_to(engine / 'tools').as_posix()}": p.read_bytes()
            for p in [*(engine / "tools").glob("*.py"), *(engine / "tools/battlec").glob("*.py"),
                      *(engine / "tools/migrations").rglob("*.py")]}
   page = "assets/text/ascii.codepage.json"
   tools["engine/" + page] = (engine / page).read_bytes()
   made = []
   for k in range(count):
      way = rng.random()
      if way < 0.5:
         manifest: JsonDict = {"schema": "capsule.scripts/1", "sources": ["a.cscript"]}
         if rng.random() < 0.4:
            manifest["placeholders"] = {"player": {"name": 7}, "rival": {"name": rng.randint(1, 9)}}
         if rng.random() < 0.3:
            manifest["save_history"] = "past.json"
         files: dict[str, str | bytes] = {"scripts.json": dumped(manifest), "a.cscript": _scripts(rng)}
         if rng.random() < 0.6:
            files[manifest.get("save_history", "save_history.json")] = dumped(_history(rng))
         made.append(Case("save shapes", {"manifest": HERE + "scripts.json"}, shapes, files, seen))
      elif way < 0.95 or k % 3:
         bodies = {n: bytes(rng.choices(range(256), k=rng.randint(1, 9))) for n in rng.sample(layout.SECTIONS, 3)}
         bodies["game"] = layout.game_payload(bytes(rng.choices(range(4), k=rng.randint(0, 20))), rng.randrange(5))
         image = layout.assemble(bodies, rng.randint(1, 9))
         older = layout.assemble({**bodies, "game": b""}, rng.randint(1, 9))
         if rng.random() < 0.1:
            image = image[:-1] + b"?"
         files = {"save.sav": image + bytes(-len(image) % 4 + 8) + older, "one.sav": older, "odd.sav": b"no save"}
         steps: list[list[Any]] = []
         for _ in range(rng.randint(0, 4)):
            data = rng.choices(range(3), k=rng.randint(0, 6))
            steps.append(rng.choice((["set", rng.choice((0, 7, 70000)), rng.choice((0, 4, 40)), data],
                                     ["write", rng.choice((-1, 0, 3)), data], ["read", HERE + "save.sav"],
                                     ["read", HERE + rng.choice(("one.sav", "odd.sav"))], ["clear"])))
         save: JsonDict = rng.choice(({}, {"game": {"version": 1, "size": 5, "bytes": "01 02"}},
                                      {"game": {"version": -1, "size": 1, "bytes": "0102"}},
                                      {"game": {"version": 1, "size": 9, "bytes": "xy"}}, {"game": {"version": True}}))
         image_file = "one.sav" if rng.random() < 0.6 else None
         made.append(Case("game block",
                          {"save": save, "steps": steps, "image": HERE + image_file if image_file else None},
                          lambda f, d=save, s=steps, i=image_file: block(f, d, s, i), files, seen))
      else:
         files = dict(tools)
         if rng.random() < 0.8:
            files["engine/tools/migrations/steps/map.py"] = STEP
         files["game/reference/project.json"] = dumped({"schema": "capsule.project/1"})
         files["game/build/x.json"] = dumped({"schema": "capsule.map/1"})
         for i in range(rng.randint(0, 16)):
            files[f"game/data/m{i}.json"] = dumped({
               "schema": f"capsule.map/{rng.choice((1, 2, 3, 3))}", **({"bad": True} if rng.random() < 0.05 else {}),
               **({"adds": True} if rng.random() < 0.05 else {})})
         if rng.random() < 0.2:
            files["game/data/odd.json"] = b"\xff\xfe"
         is_applied = rng.random() < 0.6
         made.append(Case("upgrade", {"game": HERE + "game", "engine": HERE + "engine", "apply": is_applied},
                          lambda f, a=is_applied: upgrade(f, a), files, seen))
   return made
