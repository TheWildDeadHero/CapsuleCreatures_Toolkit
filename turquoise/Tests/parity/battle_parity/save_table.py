"""!Test saves: the bag, boxes, nurseries, counters, the game's block, and the save files made of them."""
from __future__ import annotations

import json
import random
from collections.abc import Callable
from pathlib import Path
from typing import Any

from . import damage, game
from .arguments import Maker, found, maybe, mixed, names, number, one_of, or_none
from .edit_table import SPECIES, Call

ITEM = names("items")
SAVES = ("one", "two")
IMAGE_FILE = "out.sav"
NURSERY = found(lambda p: _core("structure.nursery").nursery_names(p.structure))
STEP = names("step_effects")


def _core(name: str) -> Any:
   """!A module of the Python core."""
   import importlib
   return importlib.import_module(f"capsule_studio.core.{name}")


def _entries(rng: random.Random, make: Callable[[], dict[str, Any]]) -> list[dict[str, Any]]:
   """!A few entries."""
   return [make() for _ in range(rng.randint(0, 4))]


def content(rng: random.Random, data: dict[str, Any]) -> dict[str, Any]:
   """!A test save, now and then with names and numbers the battle data does not have.
   @param rng   the source of randomness
   @param data  both manifests' keys
   @return the save
   """
   # Half the saves are whole, so that files are made of them.
   whole = rng.random() < 0.6
   slots: list[int] = []

   def one(key: str) -> Any:
      """!A name of a list."""
      known = game._names(data, key)
      return rng.choice(known) if known and (whole or rng.random() < 0.95) else "nobody"

   def slot() -> int:
      """!A slot, a new one in a whole save."""
      free = [k for k in range(4) if k not in slots] if whole else [*range(4)]
      slots.append(rng.choice(free or [4]))
      return slots[-1]

   def creature() -> dict[str, Any]:
      """!A creature, now and then an egg."""
      made = {"slot": slot(), "species": one("species"),
              "level": rng.choice((1, 5, 50, 99) if whole else (1, 5, 50, 255, 300))}
      return {**made, "hatch": rng.choice((0, 3, 9) if whole
                                          else (0, 40, 9999))} if rng.random() < 0.2 and (data.get("eggs")
                                                                                          or not whole) else made

   def stay() -> dict[str, Any]:
      """!A creature in a nursery."""
      made = creature()
      if rng.random() < 0.5:
         made["gained"] = rng.choice((0, 7, 100000))
      return {"nursery": one("nurseries"), **made} if data.get("nurseries") else made

   made: dict[str, Any] = {"schema": "capsule.testsave/1", "pockets": {}}
   items = [i for i in data.get("items") or [] if isinstance(i, dict)] if isinstance(data.get("items"), list) else []
   for item in items:
      if rng.random() < 0.5 and isinstance(item.get("pocket"), str):
         pocket = made["pockets"].setdefault(item["pocket"], [])
         if not whole or len(pocket) < 3:
            pocket.append({"item": item.get("name"), "count": 1 if whole else rng.choice((1, 2, 9, 120))})
   if data.get("storage") or not whole and rng.random() < 0.2:
      made.update(boxes=_entries(rng, creature), current_box=rng.randint(0, 1 if whole else 2))
   slots.clear()
   if data.get("step_effects") and rng.random() < 0.6:
      made["step_counters"] = {one("step_effects"): rng.randint(0, 1 if whole else 4)}
   if (data.get("nursery") or data.get("nurseries")) and rng.random() < 0.7:
      made["nursery"] = _entries(rng, stay)
      result = {k: v for k, v in creature().items() if k != "slot"}
      made.update({"nursery_results": {one("nurseries"): result}} if data.get("nurseries")
                  else {"nursery_result": result})
   if rng.random() < 0.3:
      made["game"] = {"version": rng.randint(0, 3), "size": rng.choice((1, 8, 40)),
                      "bytes": rng.choice(("", "01") if whole else ("", "0a0B 0c", "zz", "1"))}
   if not whole and rng.random() < 0.6:
      key = rng.choice([k for k in made if k != "schema"])
      if isinstance(made[key], (dict, list)) and made[key]:
         damage.damage(rng, made[key])
      else:
         made[key] = rng.choice((None, -1, 4, "x"))
   return made


def add(rng: random.Random, folder: Path, data: dict[str, Any]) -> None:
   """!Writes test saves beside a battle manifest.
   @param rng     the source of randomness
   @param folder  the manifest's folder
   @param data    both manifests' keys
   """
   (folder / "testsaves").mkdir(exist_ok=True)
   (folder / IMAGE_FILE).write_bytes(b"no save")
   for name in SAVES:
      (folder / "testsaves" / f"{name}.json").write_text(json.dumps(content(rng, data), indent=1), encoding="utf-8")


def _save(project: Any, given: dict[str, Any]) -> Any:
   """!The save a call is about."""
   return _core("inventory").open_testsave(project, given["save"])


def reads(run: Callable[[Any, Any, dict[str, Any]], Any]) -> dict[str, Any]:
   """!A call that reads a save.
   @param run  what to do with the save, the project and the arguments
   @return members of Call
   """
   return {"runs": lambda project, given: run(_save(project, given), project, given)}


def changes(run: Callable[[Any, Any, dict[str, Any]], Any]) -> dict[str, Any]:
   """!A call that changes a save, which is then written.
   @param run  what to do with the save, the project and the arguments
   @return members of Call
   """
   def change(project: Any, given: dict[str, Any]) -> Any:
      """!Makes the change."""
      save = _save(project, given)
      with save.edit("change"):
         value = run(save, project, given)
      save.save()
      return value
   return {"runs": change}


def image(project: Any, given: dict[str, Any]) -> Any:
   """!The save file's bytes. The editor writes several nurseries together with a game block under the version of one
   nursery (game_block.with_game() assembles the sections with the usual versions); the port keeps the right one.
   @param project  the project
   @param given    the arguments
   @return the bytes in hex
   """
   save = _save(project, given)
   layout = _core("engine").tool("save_layout")
   usual = layout.SECTION_VERSIONS["nursery"]
   several = len(_core("structure.nursery").nursery_names(project.structure)) > 1
   layout.SECTION_VERSIONS["nursery"] = layout.NURSERY_VERSION_SEVERAL if several else usual
   try:
      made = _core("inventory").image_of(save, project, given.get("platform"))
   finally:
      layout.SECTION_VERSIONS["nursery"] = usual
   (project.battle.path.parent / IMAGE_FILE).write_bytes(made)
   return made.hex()


def block(save: Any) -> Any:
   """!The game's block as the page shows it."""
   g = _core("game_block")
   settings, rows = g.game_of(save), g.hex_rows(save)
   return settings and {"version": settings.get("version"), "size": settings.get("size"), "rows": [r for _o, r in rows]}


def history(project: Any, _given: dict[str, Any]) -> Any:
   """!The save shapes in words."""
   manifest = project.scripts_manifest()
   return None if manifest is None else _core("save_shapes").lines(manifest)


def record(project: Any, _given: dict[str, Any]) -> Any:
   """!Records the save shapes."""
   manifest = project.scripts_manifest()
   return None if manifest is None else _core("save_shapes").record(manifest)


def made(name: str, arguments: dict[str, Maker], members: dict[str, Any], weight: int = 1) -> Call:
   """!A call about one of the saves."""
   return Call(f"save.{name}", {"save": one_of(*SAVES), **arguments}, weight=weight, **members)


def _nursery(name: str) -> Any:
   """!A function of the nursery module."""
   return getattr(_core("structure.nursery"), name)


SLOT, HOME, LEVEL, HATCH = number(-1, 5), maybe(NURSERY), one_of(1, 5, 50, 0, 256), or_none(one_of(0, 5, 40, -1, 9999))

CALLS = [
   made("bag", {}, reads(lambda s, _p, _g: {k: [{"item": e.get("item"), "count": e.get("count")} for e in v]
                                           for k, v in _core("inventory").bag_of(s).items()})),
   made("put", {"item": ITEM, "count": number(0, 60)},
        changes(lambda s, p, g: _core("inventory").put(s, p.battle, g["item"], g["count"])), 4),
   made("take", {"item": ITEM, "count": or_none(number(1, 5))},
        changes(lambda s, p, g: _core("inventory").take(s, p.battle, g["item"], g["count"])), 3),
   made("check", {}, reads(lambda s, p, _g: _core("inventory").check(s, p.battle)), 5),
   Call("save.create", {"name": one_of("new", "a b", ".x", "", "a/b", "one", "new.json", " two ")}, compared=False,
        runs=lambda p, g: _core("inventory").new_testsave(p, g["name"]) and None),
   Call("save.paths", {}, runs=lambda p, _g: [q.name for q in _core("inventory").testsave_paths(p)]),
   made("boxed", {}, reads(lambda s, _p,
                           _g: [[b.get("slot") if isinstance(b.get("slot"), int) else -1, str(b.get("species")),
                                 1 if b.get("level") is None else b["level"]]
                                for b in _core("structure.storage").boxed_of(s)])),
   made("max_level", {}, reads(lambda _s, p, _g: _core("structure.storage").max_level(p.battle))),
   made("put_creature", {"species": SPECIES, "level": LEVEL, "slot": or_none(number(-1, 400))}, changes(
      lambda s, p, g: _core("structure.storage").put_creature(s, p.battle, g["species"], g["level"], g["slot"])), 4),
   made("remove_creature", {"slot": SLOT},
        changes(lambda s, _p, g: _core("structure.storage").remove_creature(s, g["slot"]) and None), 2),
   made("set_boxed_egg", {"slot": number(0, 4), "hatch": HATCH}, changes(
      lambda s, p, g: _nursery("set_boxed_hatch")(s, p.battle, g["slot"], g["hatch"])), 3),
   made("set_current_box", {"box": number(-1, 9)},
        changes(lambda s, p, g: _core("structure.storage").set_current_box(s, p.battle, g["box"])), 2),
   made("counters", {}, reads(lambda s, p, _g: _core("structure.step_effects").counter_rows(s, p.battle))),
   made("set_counter", {"name": STEP, "steps": number(-1, 5)}, changes(
      lambda s, p, g: _core("structure.step_effects").set_counter(s, p.battle, g["name"], g["steps"])), 3),
   made("held", {"nursery": HOME},
        reads(lambda s, p, g: [[b.get("slot") if isinstance(b.get("slot"), int) else -1, str(b.get("species")),
                                b.get("level"), b.get("gained", 0)]
                                                       for b in _nursery("held_of")(s, p.battle, g.get("nursery"))])),
   made("result", {"nursery": HOME},
        reads(lambda s, p, g: (r := _nursery("result_of")(s, p.battle, g.get("nursery"))) and
                                           [str(r.get("species")), r.get("level", 1), r.get("hatch")]), 2),
   made("put_held", {"slot": SLOT, "species": SPECIES, "level": LEVEL, "gained": one_of(0, 9, -1, 1 << 32),
                     "nursery": HOME}, changes(
      lambda s, p, g: _nursery("put_held")(s, p.battle, g["slot"], g["species"], g["level"], g["gained"],
                                           g.get("nursery"))), 4),
   made("take_held", {"slot": SLOT, "nursery": HOME}, changes(
      lambda s, p, g: _nursery("take_held")(s, g["slot"], False, p.battle, g.get("nursery")) and None), 2),
   made("set_result", {"species": or_none(SPECIES), "hatch": HATCH, "level": LEVEL, "nursery": HOME}, changes(
      lambda s, p, g: _nursery("set_result")(s, p.battle, g["species"], g["hatch"], g["level"], g.get("nursery"))), 4),
   made("game_block", {}, reads(lambda s, _p, _g: block(s))),
   made("game_block_summary", {}, reads(lambda s, _p, _g: "; ".join(_core("game_block").lines(s)) or None)),
   made("set_game_block", {"version": one_of(0, 2, -1, 70000), "size": one_of(0, 4, 20),
                           "hex": one_of("", "0102", "00 00", "ff" * 12)}, changes(
      lambda s, _p, g: _core("game_block").set_game(s, g["version"], g["size"], bytes.fromhex(g["hex"]))), 2),
   made("clear_game_block", {}, changes(lambda s, _p, _g: _core("game_block").clear_game(s))),
   made("read_game_block", {}, changes(lambda s, p,
                                       _g: _core("game_block").from_image(s, p.battle.path.parent / IMAGE_FILE)), 2),
   made("image", {"platform": or_none(one_of("gba", "desktop", "x"))}, {"runs": image}, 8),
   Call("save.report", {"platform": maybe(one_of("gba", "gba_sram", "desktop"))}, weight=2,
        runs=lambda p, g: _core("structure.storage").save_report(p, g.get("platform"))),
   Call("save.history", {}, runs=history),
   Call("save.record_shapes", {}, runs=record),
]
