#!/usr/bin/env python3
"""!Compares what Jade does with a game's bestiary with the engine's bestiary_compiler and the Python editor's core
module bestiary (see parity.py for how to run it)."""
from __future__ import annotations

import copy
import json
import shutil
import sys
from collections.abc import Callable
from fractions import Fraction
from pathlib import Path
from typing import Any

import edits as runner
import parity
from worlds import Twins

## A parsed JSON object.
JsonDict = dict[str, Any]
## Edits per run.
EDITS = 40
## Damaged bestiaries compiled per sample and round.
CHECKS = 60
## Bestiaries compared, in the engine: the folder of each with its world.
SAMPLES = ["apps/sandbox_bestiary/data", "tests/data/bestiary", "apps/sandbox_map/data"]
## Names given to things.
NAMES = ["alpha", "beta", " gamma ", "habitat", "met", "meadow", "", "1st", "odd one"]
## The dex states a preview is asked for.
STATES = ("unseen", "seen", "caught")
## Values given to parameters.
VALUES: list[Any] = [None, 3, -1, 70000, "Seed", "green", ["footprint"], ["glows", "footprint"], ["glows", "glows"],
                     "Sproutle", "sproutle", "Nobody", "meadow", "pond", [1, 2], [], True, "a much longer text", 1.5]
## Texts typed into fields.
TEXTS = ["", "-", "3", "0x10", "-4", "1_0", "a, b", "a+b, c", "a+b", "20%", "1/5", "0.2", "true", "seen",
         "caught, met>=2",
         "met>=x", "research_level>=3", "seen, odd", "5, 6", "5, x", " Green ", "1e2", "[1]", "03", "met >= 4"]


# -- compiling ----------------------------------------------------------------------------------------------------


def fraction(value: Fraction) -> list[int]:
   """!A fraction as its two numbers.
   @param value  the fraction
   """
   return [value.numerator, value.denominator]


def dump(b: JsonDict) -> JsonDict:
   """!A compiled bestiary as Jade's probe gives it.
   @param b  compile_bestiary()'s result
   """
   import bestiary_compiler as bc
   habitat, held, research, places = b["habitat"], b["held_items"], b["research"], b["places"]

   def rows(records: Any, shares: Any, tiers: Any) -> list[Any]:
      """!An entry's habitat records."""
      return [[a, m, c, [fraction(x) for x in xs], list(ts)] for (a, m, c), xs, ts in zip(records, shares, tiers)]

   def value(given: Any) -> Any:
      """!A value as Jade holds it."""
      return list(given) if isinstance(given, (list, tuple)) else given
   none = bc.NO_LEVEL
   return {
      "entries": [[e["key"], e["species"]] for e in b["entries"]],
      "dexes": [[d["name"], d["entries"], d["scope"]] for d in b["dexes"]],
      "params": [[p["name"], p["storage"] == "save", p["list"], p["kind"], p["bytes"], p["signed"], p["min"], p["max"],
                  p.get("choices", []), p.get("flags", []), p.get("max_items", 0), p.get("text_max", 0), p["key"]]
                 for p in b["params"]],
      "areas": [[a["name"], a["maps"]] for a in b["areas"]],
      "functions": [[f["name"], f["kind"], [[t["name"], fraction(t["min"])] for t in f.get("tiers", [])]]
                    for f in b["functions"]],
      "species": b["species"], "values": [[value(v) for v in of] for of in b["values"]],
      "habitat": None if habitat is None else [
         [[rows(habitat["computed"][k], habitat["computed_shares"][k], habitat["computed_tiers"][k]),
           rows(habitat["records"][k], habitat["shares"][k], habitat["tiers"][k]), habitat["hidden"][k],
           None if habitat["overrides"][k] is None else [habitat["overrides"][k]["add"],
                                                         habitat["overrides"][k]["remove"]]]
          for k in range(len(b["entries"]))], habitat["methods"], habitat["conditions"], habitat["tier_names"]],
      "reveal": None if b["reveal"] is None else [
         [r["subjects"], [[bc.REVEAL_WHENS[k], p, n] for k, p, n in r["when"]]] for r in b["reveal"]["rules"]],
      "held": None if held is None else [held["out_of"], [
         [[held["items"][i - 1], i, share, bc.chance_text(c)] for (i, share), c in zip(rows_, chances)]
         for rows_, chances in zip(held["records"], held["chances"])]],
      "research": None if research is None else [
         [[t["name"], bc.TASK_EVENTS[t["event"]], t["move"], t["counter"], t["steps"], t["entries"]]
          for t in research["tasks"]], research["levels"]],
      "places": None if places is None else [
         [None if a is None
          else [*(None if a[k] == none else a[k] for k in ("subregion", "region")), a["world"], a["label"]]
          for a in places["areas"]],
         [None if d is None else [bc.SCOPE_LEVELS[d[0]], d[1]] for d in places["dexes"]]],
      "names": b["species_names"], "warnings": b["warnings"], "save": b["save_bytes"]}


def checked(both: parity.Both, call: str, python: Callable[[], Any], note: str, **given: Any) -> None:
   """!Compares a compile. Words are compared where the engine refuses; where Python stumbles, Jade must refuse too.
   @param both    both sides
   @param call    Jade's probe
   @param python  the engine's call
   @param note    what is compared
   @param given   the probe's arguments
   """
   import bestiary_compiler as bc
   try:
      result, error = python(), None
   except Exception as e:
      result, error = None, e

   def told() -> Any:
      """!What the engine said."""
      if error is not None:
         raise error
      return result
   both.check(call, told, exact_errors=error is None or isinstance(error, bc.ManifestError), note=note, **given)


def add_scopes(both: parity.Both, data: JsonDict, world: JsonDict) -> None:
   """!Gives a bestiary dexes of the worlds tree, so their places are compared.
   @param both   both sides
   @param data   the bestiary, changed in place
   @param world  its world
   """
   r = both.random
   levels = [("world", w["name"]) for w in world.get("worlds", [])]
   levels += [("region", g["name"]) for w in world.get("worlds", []) for g in w.get("regions", [])]
   levels += [("subregion", s["name"]) for w in world.get("worlds", []) for g in w.get("regions", [])
              for s in g.get("subregions", [])]
   for i in range(r.randrange(3)):
      kind, name = r.choice([*levels * 3, ("region", "nowhere")])
      data["dexes"].append({"name": f"scoped {i}", "entries": r.choice(["all", "habitat", "habitat"]),
                            "scope": {kind: name}})


def compare_compile(both: parity.Both, folder: Path) -> None:
   """!Compiles a sample as it is, then damaged.
   @param both    both sides
   @param folder  the sample's folder
   """
   import bestiary_compiler as bc
   path, world = folder / "bestiary.json", folder / "world.json"
   for i in range(CHECKS):
      data = json.loads(path.read_text(encoding="utf-8"))
      add_scopes(both, data, json.loads(world.read_text(encoding="utf-8")))
      if i % 3 == 0:
         data.setdefault("functions", []).append({"name": "holds", "kind": "held_items"})
      for _ in range(both.random.choice([0, 0, 1, 2]) if i else 0):
         both.damage(data)
      given: JsonDict = {"path": str(path), "data": data, "world": None if i % 7 == 6 else str(world),
                         "dex": both.random.choice([None] * 6 + [len(data["entries"])
                                                                 if isinstance(data.get("entries"), list) else 1, 3])}
      checked(both, "bestiary.compile",
              lambda: dump(bc.compile_bestiary(path, given["world"], None, dex_entries=given["dex"],
                                               sources={path.resolve(): data})),
              f"{folder.name} {i}", **given)
      checked(both, "bestiary.names", lambda: bc.script_names(path, {path.resolve(): data}), f"{folder.name} {i}",
              path=str(path), data=data)
      name, new = both.random.choice(["Sproutle", "Duskowl", "Strike"]), both.random.choice([None, "Other"])
      if i % 5 == 0:
         compare_uses(both, json.loads(path.read_text(encoding="utf-8")), name, new)


def compare_uses(both: parity.Both, data: JsonDict, name: str, new: str | None) -> None:
   """!Finds and renames a species and a move in a bestiary.
   @param both  both sides
   @param data  the bestiary
   @param name  the species or move
   @param new   its new name, or None
   """
   from capsule_studio.core import bestiary as model
   given = copy.deepcopy(data)
   both.check("bestiary.uses",
              lambda: [model.species_uses(data, "b", name, new), model.move_uses(data, "b", name, new), data],
              note=name, data=given, name=name, new=new)


# -- edits ----------------------------------------------------------------------------------------------------------


def settle(folder: Path, engine: Path) -> None:
   """!Gives a copied world a game of its own: its project must not be the sample's.
   @param folder  the copy's folder
   @param engine  the engine's folder
   """
   beside = folder.parent / "reference"
   if beside.is_symlink():
      source = beside.resolve()
      beside.unlink()
      shutil.copytree(source, beside)
      return
   (folder / "reference").mkdir()
   (folder / "reference" / "project.json").write_text(json.dumps(
      {"schema": "capsule.project/1", "maps": "world.json",
       "bestiary": "bestiary.json"}, indent=1) + "\n", encoding="utf-8")


def edit_of(both: parity.Both, b: Any) -> runner.Edit:
   """!A random edit.
   @param both  both sides
   @param b     the bestiary
   """
   r = both.random

   def name(names: list[Any]) -> Any:
      """!A name there is, or another."""
      return r.choice([*names * 3, *NAMES[:3]])
   entry, area = name(b.entry_keys()), name(b.area_names())
   dex = name([d["name"] for d in b.dexes()])
   param = name([p["name"] for p in b.params()])
   function = name([f["name"] for f in b.functions()])
   tier, task = name([t["name"] for t in b.tiers()]), name(b.task_names())
   new, by, at = r.choice(NAMES), r.choice([-1, 1, 1, 3]), r.choice([None, 0, 2, 99])
   keys = r.sample(b.entry_keys(), r.randrange(min(4, len(b.entry_keys()) + 1)))
   kind = r.choice(["number", "text", "choice", "flags", "species", "area", "list", "color"])
   settings = r.choice([{}, {"storage": "save"}, {"choices": ["a", "b"]}, {"flags": ["x", "y"]}, {"of": "number"},
                        {"of": "area", "length": 2}, {"min": -4, "max": 9}, {"bits": 8,
                                                                             "default": 3}, {"default": "meadow"},
                        {"storage": "save", "min": 0, "max": 9}, {"max": 5}])
   counter = name(b.counters())
   shown = r.sample(b.subjects(), r.randrange(min(3, len(b.subjects()) + 1)))
   when = r.choice(["seen", "caught", f"{counter}>=2", "research_level>=1", f"seen, {counter} >= 3", "odd", "x>=y"])
   areas = [r.sample(b.area_names(), r.randrange(min(3, len(b.area_names()) + 1))) for _ in range(3)]
   rule = r.randrange(5)
   given = [r.choice(["seen", "defeated", "move_used", "x"]), counter, r.choice([[1], [2, 5], [5, 2], []]),
            r.choice([10, [1, 2], -1]), r.choice([None, "", "Strike", "Odd"]), r.choice([None, [], keys])]
   changed = {k: v if r.random() < .7 else None for k, v in settings.items()}
   # The engine's compiler has no words for a list where it looks a name up: it stops with Python's own error.
   looked_up = {p["name"] for p in b.params() if {p.get("kind"), p.get("of")} & {"species", "area"}}
   values = [v for v in VALUES if param not in looked_up or not isinstance(v, list)]
   return r.choice([
      ["add_entry", new, r.choice([None, "Sproutle", "Nobody"]), at], ["remove_entry", entry], ["move_entry", entry,
                                                                                                by],
      ["set_entry", entry, r.choice([None, new]), r.choice([None, "Duskowl", "Nobody"]),
       r.random() < .3], ["fill_entries"],
      ["add_dex", new, r.choice([None, keys])], ["remove_dex", dex], ["rename_dex", dex, new], ["move_dex", dex, by],
      ["set_dex", dex, r.choice([None, keys])], ["dex_add_entry", dex, entry, at], ["dex_remove_entry", dex, entry],
      ["dex_move_entry", dex, entry, by], ["add_param", new, kind, settings, at], ["remove_param", param],
      ["rename_param", param, new], ["move_param", param, by],
      ["set_param", param, r.choice([None, None, kind]), changed, r.random() < .5],
      ["set_value", entry, param, r.choice(values)], ["set_value", entry, param, r.choice(values)],
      ["set_value", entry, param, r.choice(values)], ["add_area", new, r.choice([None, ["pond"], ["nowhere"]])],
      ["remove_area", area], ["rename_area", area, new], ["move_area", area, by],
      ["set_area_map", area, r.choice([*b.map_names(), "nowhere"]), r.random() < .6],
      ["add_function", new, r.choice(["habitat", "reveal", "held_items", "research", "odd"])], ["remove_function",
                                                                                                function],
      ["rename_function", function, new], ["set_override", entry, *areas, r.choice([None, True, False])],
      ["set_override", entry, *areas, r.choice([None, True, False])], ["add_tier", new,
                                                                       r.choice(["0", "1%", "2/3", "x", ""]), at],
      ["remove_tier", tier], ["set_tier", tier, r.choice([None, new]), r.choice([None, "35%", "0", "0.5"])],
      ["move_tier", tier, by], ["clear_tiers"], ["add_rule", shown, when, at], ["remove_rule", rule],
      ["set_rule", rule, r.choice([None, shown]), r.choice([None, when])], ["move_rule", rule, by],
      ["add_task", new, *given, at], ["remove_task", task], ["set_task", task, r.choice([None, new]), *given],
      ["move_task", task, by], ["set_levels", r.choice([[], [5, 10], [10, 5], [1, 2, 3]])]])


def edit_calls(b: Any) -> dict[str, Callable[..., Any]]:
   """!What makes each edit in the Python editor.
   @param b  the bestiary
   """
   from capsule_studio.core import bestiary as model

   def every(keys: Any) -> Any:
      """!A dex's entries as the module takes them."""
      return "all" if keys is None else keys

   def share(text: str | None) -> Any:
      """!A share typed, or None."""
      return None if text is None else model.parse_share(text)

   def quiet(call: Callable[..., Any]) -> Callable[..., None]:
      """!Drops a result Jade does not give."""
      def run(*given: Any) -> None:
         call(b, *given)
      return run
   calls: dict[str, Callable[..., Any]] = {
      name: (lambda *given, name=name: getattr(model, name)(b, *given)) for name in (
         "add_entry", "remove_entry", "move_entry", "set_entry", "fill_entries", "remove_dex", "rename_dex", "move_dex",
         "dex_add_entry", "dex_remove_entry", "dex_move_entry", "add_param", "remove_param", "rename_param",
         "move_param",
         "set_param", "set_value", "remove_area", "rename_area", "move_area", "set_area_map", "add_function",
         "remove_function", "rename_function", "remove_tier", "move_tier", "clear_tiers", "remove_rule", "move_rule",
         "remove_task", "set_task", "move_task", "set_levels", "add_task")}
   calls |= {
      "add_dex": lambda n, k: model.add_dex(b, n, every(k)), "set_dex": lambda n, k: model.set_dex(b, n, every(k)),
      "add_area": lambda n, maps: model.add_area(b, n, maps or ()),
      "set_override": quiet(model.set_override),
      "add_tier": lambda n, least, at: model.add_tier(b, n, share(least), at),
      "set_tier": lambda n, new, least: model.set_tier(b, n, new, share(least)),
      "add_rule": lambda shown, when, at: model.add_rule(b, shown, model.parse_when(when), at),
      "set_rule": lambda i, shown, when: model.set_rule(b, i, shown, None if when is None else model.parse_when(when))}
   return calls


def shown(b: Any) -> list[Any]:
   """!What the panel shows of a bestiary.
   @param b  the bestiary
   """
   from capsule_studio.core import bestiary as model
   areas = b.area_of_maps()
   return [b.error(), [[d.level == "error", d.message] for d in b.diagnostics()], b.unplaced_maps(), b.subjects(),
           b.counters(),
           [areas[m] for m in b.map_names()], [model.format_when(r.get("when")) for r in b.reveal_rules()],
           [model.format_share(t.get("min")) for t in b.tiers()],
           [[model.shown_value(b, k, p["name"]) for p in b.params()] for k in b.entry_keys()]]


def told(call: Callable[[], Any]) -> Any:
   """!A result, or why it was refused.
   @param call  gives it
   """
   from capsule_studio.core.document import DocumentError
   try:
      return call()
   except DocumentError as e:
      return {"refused": str(e)}


def of_entry(b: Any, key: str, counters: dict[str, int]) -> list[Any]:
   """!What the panel shows of an entry.
   @param b         the bestiary
   @param key       the entry
   @param counters  the counters' values
   """
   from capsule_studio.core import bestiary as model

   def habitat() -> Any:
      """!Its habitat."""
      view = b.habitat(key)
      return None if view is None else [
         *([[r.area, r.methods, r.conditions, r.tiers, [model.percent(x) for x in r.shares]] for r in rows]
           for rows in (view.computed, view.records)), view.added, view.removed, view.hidden]

   def held() -> Any:
      """!Its held items."""
      items = b.held_items(key)
      return None if items is None else [[h.item, h.chance, h.share, h.out_of] for h in items]

   def research() -> Any:
      """!Its research."""
      view = b.research_preview(key, counters)
      return None if view is None else [[[t.task, t.counter, t.value, t.reached, t.steps, t.points]
                                         for t in view.tasks],
                                        view.points, view.level, len(view.levels)]
   return [told(habitat), told(lambda: b.map_tints(key)), told(held),
           told(lambda: [b.reveal_preview(state, counters, key) for state in STATES]), told(research),
           told(lambda: [list(level) for level in b.habitat_levels(key)]), told(b.area_places)]


def compare_edits(both: parity.Both, folder: str) -> None:
   """!Edits a sample in both editors and compares the files saved.
   @param both    both sides
   @param folder  the sample's folder
   """
   from capsule_studio.core import bestiary as model
   with Twins(both, both.engine / folder / "world.json") as twins:
      for path in twins.paths:
         settle(path.parent, both.engine)
      b = model.Bestiary.for_world(twins.project)
      assert b is not None and twins.paths[0].parent.parent in [*b.path.parents], b.path if b else None
      calls = edit_calls(b)
      edits: list[runner.Edit] = []
      outcome: list[Any] = []
      for _ in range(EDITS):
         edits.append(json.loads(json.dumps(edit_of(both, b))))
         outcome += runner.run(b.doc, edits[-1:], calls)
      counters = {n: both.random.randrange(8) for n in both.random.sample(b.counters(), min(2, len(b.counters())))}
      outcome += [shown(b), [of_entry(b, key, counters) for key in b.entry_keys()[:4]]]
      twins.check("bestiary.edits", outcome, edits=edits, counters=counters)


def compare_create(both: parity.Both, folder: str) -> None:
   """!Makes a game's bestiary in both editors.
   @param both    both sides
   @param folder  the sample's folder
   """
   from capsule_studio.core import bestiary as model
   with Twins(both, both.engine / folder / "world.json") as twins:
      for path in twins.paths:
         settle(path.parent, both.engine)
         (path.parent / "bestiary.json").unlink(missing_ok=True)
         project = next(p for p in (path.parent / "reference", path.parent.parent / "reference")
                        if p.is_dir()) / "project.json"
         data = json.loads(project.read_text(encoding="utf-8"))
         data.pop("bestiary", None)
         project.write_text(json.dumps(data, indent=1) + "\n", encoding="utf-8")
      made = lambda: shown(model.create(twins.project.world.path, twins.project))   # noqa: E731
      outcome = runner.run(twins.project.world, [["create"], ["create"]], {"create": made})
      twins.check("bestiary.create", outcome)


def compare_texts(both: parity.Both) -> None:
   """!Reads the texts of fields.
   @param both  both sides
   """
   from capsule_studio.core import bestiary as model
   for declaration in [{"kind": k} for k in ("number", "text", "choice", "flags", "species")] + \
         [{"kind": "list", "of": k} for k in ("number", "flags", "area")]:
      def read() -> list[Any]:
         rows = []
         for text in TEXTS:
            value = told(lambda: model.parse_value(declaration, text))
            rows.append([value, told(lambda: model.parse_share(text)), told(lambda: model.parse_when(text)),
                         told(lambda: model.parse_points(text)), model.format_value(declaration, value)])
         return rows
      both.check("bestiary.texts", read, note=str(declaration), declaration=declaration, texts=TEXTS)
   for above, below in [(1, 16), (1, 3), (2, 3), (1, 1), (0, 1), (1, 80), (3, 80), (7, 2000), (1, 7)]:
      both.check("bestiary.percent", lambda: model.percent(Fraction(above, below)), note=f"{above}/{below}",
                 above=above,
                 below=below)


def compare(both: parity.Both) -> None:
   """!Compares the sample bestiaries.
   @param both  both sides
   """
   compare_texts(both)
   for folder in SAMPLES:
      compare_create(both, folder)
   for _ in range(both.rounds):
      for folder in SAMPLES:
         compare_compile(both, both.engine / folder)
         compare_edits(both, folder)


if __name__ == "__main__":
   sys.exit(parity.main(compare))
