"""!Puts the Python battle compiler's result into the shape of ProjectTurquoise's, and finds what differs."""
from __future__ import annotations

from collections.abc import Iterator, Mapping, Sequence
from typing import Any

## A parsed JSON object.
JsonDict = dict[str, Any]
## A list, or a tuple standing for one.
Many = (list, tuple)
## The members of small tuples.
AI_RULE, LEARNT, CELL = ("kind", "arg", "arg2"), ("level", "move"), ("a", "b", "value")
MATCHER, SHARE = ("kind", "field", "value"), ("item", "share")
PROGRAM = ("offset", "length", "max_stack", "locals", "flags", "events")
OWNER = ("hook_mask", "point_mask", "id", "first_handler", "tags", "count", "kind", "flags")
HANDLER = ("hook", "flags", "program")
## Owner lists: the effect language's word, and the compiled list (its first entry None: 1).
OWNERS = (("passive", "passives", 0), ("item", "items", 1), ("status", "statuses", 1), ("weather", "weathers", 0),
          ("move", "moves", 0), ("volatile", "volatiles", 0), ("side_condition", "side_conditions", 0))
## Where an entry's code is.
CODE_PLACES = {"first_handler", "handler_count", "point_mask", "owner"}
## Members only one side has, all of them made from others that are compared.
SKIPPED = {"tree", "words", "clamp_active", "constants", "scope", "on", "contract", "names_of", "transfer_key",
           "shared_name", "reaches", "layers", "range_spec", "symbol", "seq", "sequence", "used_bytes", "bytes_used",
           "bonus_range"}


def record(names: Sequence[str], values: Sequence[Any]) -> JsonDict:
   """!A tuple as an object.
   @param names   its members
   @param values  the tuple
   @return the object
   """
   return dict(zip(names, values, strict=True))


def plain(entries: Sequence[Mapping[str, Any]], names: Sequence[str] | None = None) -> list[JsonDict]:
   """!Compiled entries without where their code is, which spans() and the bank hold.
   @param entries  the entries (None: the empty first one, left out)
   @param names    their names, where the entries don't hold them
   @return the entries
   """
   found = [{k: v for k, v in e.items() if k not in CODE_PLACES} for e in entries if e is not None]
   return found if names is None else [{**e, "source_name": n} for e, n in zip(found, names, strict=True)]


def ruleset(data: Mapping[str, Any]) -> JsonDict:
   """!A loaded ruleset.
   @param data  ruleset_compiler.load()'s result
   @return it in the port's shape
   """
   def formula(f: Mapping[str, Any]) -> JsonDict:
      """!One formula."""
      return {**{k: f[k] for k in ("name", "inputs", "range", "bounds", "ranges")}, "expression": f["expr"]}
   return {"constants_list": data["constants"], "inputs": data["inputs"],
           "formulas": {k: formula(f) for k, f in data["formulas"].items()},
           "stat_formulas": {k: formula(f) for k, f in data["stat_formulas"].items()},
           "points": {k: point(p) for k, p in data["points"].items()},
           "pipelines": {k: {"steps": [step(s) for s in p["steps"]]} for k, p in data["pipelines"].items()}}


def point(p: Mapping[str, Any]) -> JsonDict:
   """!A point.
   @param p  the point
   @return it in the port's shape
   """
   return {k: p[k] for k in ("id", "holder", "sources")}


def step(s: Mapping[str, Any]) -> JsonDict:
   """!A pipeline's step.
   @param s  the step
   @return it in the port's shape
   """
   if s["kind"] == "point":
      return {"kind": "point", "variable": s["var"], "point": s["point"], "expression": ""}
   return {"kind": "assign" if s["kind"] == "let" else s["kind"], "variable": s["var"], "point": None,
           "expression": s["expr"]}


def bound(data: Mapping[str, Any]) -> JsonDict:
   """!The pipelines bound to the battle.
   @param data  ruleset_compiler.bind()'s result
   @return it in the port's shape
   """
   battle = dict(data["battle"])
   chart = battle["chart"]
   battle["chart"] = {**{k: chart[k] for k in ("combine", "factors", "types")}, "exponents": chart["exps"]}
   return {"battle": battle,
           "points": {k: {"range": p["range"], "point": point(p)} for k, p in data["points"].items()},
           "pipelines": {k: {"ranges": p["ranges"], "steps": [{"step": step(s), "bounds": s["bounds"],
                                                             "analysed": s.get("analysed"), "range": s.get("range")}
                                                  for s in p["steps"]]}
                         for k, p in data["pipelines"].items()}}


def layout(lay: Mapping[str, Any]) -> JsonDict:
   """!The record layout.
   @param lay  battlec.layout.compile_layout()'s result
   @return it in the port's shape
   """
   return {k: v for k, v in lay.items() if k not in ("ids", "custom_ids", "unstored_ids")}


def combine(c: Mapping[str, Any]) -> JsonDict:
   """!The combination methods.
   @param c  compile_battle()'s "combine"
   @return them in the port's shape
   """
   def method(m: Mapping[str, Any]) -> JsonDict:
      """!One method."""
      tables = {k: {**{x: v for x, v in t.items() if x != "names"}, "cells": [record(CELL, x) for x in t["cells"]]}
                for k, t in m["tables"].items()}
      rules = [{"result_name": None, "table_name": None, **r,
                "matchers": [record(MATCHER, x) for x in r.get("matchers", [])]} for r in m["rules"]]
      return {**m, "tables": tables, "rules": rules}
   keep = {k: v for k, v in c.items() if k not in ("nurseries_named", "nursery", "transfer_flags")}
   exprs = [{k: e[k] for k in ("expr", "used", "range", "owner")} for e in c["exprs"]]
   return {**keep, "exprs": exprs, "methods": [method(m) for m in c["methods"]]}


def spans(c: Mapping[str, Any]) -> JsonDict:
   """!The point handlers of each owner.
   @param c  compile_battle()'s result
   @return {"kind name": {"first", "count", "points"}}
   """
   found = {}
   for kind, key, first in OWNERS:
      for name, e in zip(c["names"][key], c[key][first:], strict=True):
         start, count = (e["first"], e["count"]) if "first" in e else (e["first_handler"], e["handler_count"])
         mask = 0
         for h in c["handlers"][start:start + count]:
            mask |= 1 << (h["hook"] - 16)
         found[f"{kind} {name}"] = {"first": start if count else 0, "count": count, "points": mask}
   return found


def battle(c: Mapping[str, Any]) -> JsonDict:
   """!A compiled battle.
   @param c  battle_compiler.compile_battle()'s result
   @return it in the port's shape
   """
   names, bank, field, transform = c["names"], c["effects"]["bank"], c["field"], c["transform"]
   lists = {k: v for k, v in names.items() if k not in ("messages", "combine_slots", "combine_items")}
   lists["stages"] = [s["name"] for s in c["stages"]]
   profiles = [{**p, **{k: [record(AI_RULE, r) for r in p[k]] for k in ("rules", "switching", "items") if k in p}}
               for p in c["ai"]["profiles"]]
   progress = c["rules"]["progress"]
   storage = c["storage"] if c["storage"] and c["storage"]["box_count"] else None
   unowned = c["unowned_items"]
   if unowned:
      unowned = {"out_of": unowned["out_of"], "empty_first": unowned["empty_first"],
                 "by_species": {s["name"]: [record(SHARE, x) for x in v]
                                for s, v in zip(c["species"], unowned["species"], strict=True) if v}}
   own = {k: v for k, v in c.items() if k in (
      "stats", "stages", "resources", "passive_slots", "resource_formulas", "types", "chart", "categories",
      "hit_categories", "traits", "growth", "growth_names", "species_fields", "formats", "presenters", "parties",
      "messages", "terms",
      "delayed_hits", "recruit", "weather_suppress_tags", "calls", "battle_context")}
   rules = [{k: v for k, v in r.items() if k != "id"} for r in transform["rules"]]
   return {
      **own, **{k: plain(c[k]) for k in ("moves", "volatiles", "side_conditions", "field_conditions")},
      **{k: plain(c[k], names[k]) for k in ("statuses", "weathers")}, "ruleset": ruleset(c["ruleset"]),
      "pipelines": bound(c["pipelines"]), "layout": layout(c["layout"]),
      "rules": {k: v for k, v in c["rules"].items() if k not in ("turn", "progress")}, "turn": c["rules"]["turn"],
      "learn": progress["learn"], "exp_policy": progress["exp"], "generation": progress["generation"],
      "passives": [holder(h) for h in c["passives"]], "items": [holder(h) for h in c["items"][1:]],
      "species": [{**s, "learnset": [record(LEARNT, x) for x in s["learnset"]]} for s in c["species"]],
      "inventory": {k: v for k, v in c["inventory"].items() if k != "slot_count"},
      "ai": {**c["ai"], "profiles": profiles}, "storage": storage, "unowned_items": unowned,
      "names": {"lists": lists, "messages": names["messages"],
                "combine_slots": [[e["name"], e["input"]] for e in names["combine_slots"]],
                "combine_items": [[e["name"], e["input"]] for e in names["combine_items"]]},
      "handlers": {"table": [{"hook": h["hook"], "first": h["first"]} for h in c["handlers"]],
                   "entries": [{"label": e["label"], "point": e["point"], "list": e["owner"][0],
                                "owner": e["owner"][1]} for e in c["point_handlers"]]},
      "spans_list": spans(c), "texts": [list(t)
                                        for t in zip(c["effect_catalog"].entries["texts"], c["texts"], strict=True)],
      "logic": {"bank": {"code": list(bank.code), "programs": [record(PROGRAM, p) for p in bank.programs],
                         "labels": bank.labels, "handlers": [record(HANDLER, h) for h in bank.handlers],
                         "owners": [record(OWNER, o) for o in bank.owners]},
                "owners": [o.split(" ", 1) for o in bank.owner_names]},
      "transform": {**{k: v for k, v in transform.items() if k != "scope"}, "rules": rules,
                    "ranges": transform["scope"].ranges,
                    "words": transform["scope"].constants},
      "lead_rule": field["lead_rule"], "hook_lead_rule": field["hook_lead_rule"], "field_effects": field["effects"],
      "step_effects": field["steps"], "field_actions": {
         **field["actions"], "refs": [record(("kind", "name"), r) for r in field["actions"]["refs"]]},
      "combine": combine(c["combine"]),
      "transfer_flags": c["combine"]["transfer_flags"]}


def holder(h: Mapping[str, Any]) -> JsonDict:
   """!A passive or an item as an owner of code.
   @param h  the compiled entry
   @return it in the port's shape
   """
   return {k: h[k] for k in ("source", "name", "announce")}


def ported(answer: JsonDict) -> JsonDict:
   """!The port's answer with the parts moved that values.battle() puts apart.
   @param answer  the port's compiled battle
   @return the answer
   """
   scope = answer["transform"].pop("scope")
   answer["transform"].update(ranges=scope["ranges"], words=scope["constants"])
   answer["ruleset"]["constants_list"] = answer["ruleset"].pop("constants")
   answer["spans_list"] = {k: ({**v, "first": v["first"] if v["count"] else 0}) for k, v in answer.pop("spans").items()}
   for key in ("platform", "name", "structure_name", "ruleset_name", "effect_catalog"):
      answer.pop(key)
   answer["pipelines"].pop("ruleset")
   answer["handlers"].pop("points")
   answer["handlers"].pop("catalog")
   for entry in answer["handlers"]["entries"]:
      entry.pop("code")
   answer["combine"]["exprs"] = answer["combine"]["exprs"]["all"]
   return answer


def differences(python: Any, swift: Any, at: str = "") -> Iterator[str]:
   """!What differs between two values.
   @param python  the Python editor's or engine's
   @param swift   the port's
   @param at      where they are
   @return one line per difference
   """
   if isinstance(python, dict) and isinstance(swift, dict):
      given = {str(k): v for k, v in python.items() if k not in SKIPPED}
      for key in sorted(set(given) | (set(swift) - SKIPPED)):
         if key in given and key in swift:
            yield from differences(given[key], swift[key], f"{at}.{key}")
         elif given.get(key, swift.get(key)) is not None:
            yield f"{at}.{key}: only {'Python' if key in given else 'the port'} has it: " \
                  f"{str(given.get(key, swift.get(key)))[:80]}"
      return
   if isinstance(python, (set, frozenset)):
      python = sorted(python)
   if isinstance(python, Many) and isinstance(swift, list):
      if swift is not None and len(python) == len(swift) + 1 and python[0] is None:
         python = python[1:]   # statuses count from 1
      if len(python) != len(swift):
         yield f"{at}: {len(python)} entries, the port has {len(swift)}"
         return
      for i, (a, b) in enumerate(zip(python, swift, strict=True)):
         yield from differences(a, b, f"{at}[{i}]")
      return
   # The engine takes true as the number 1 in a range and carries it on; the port has the number.
   if python != swift or isinstance(swift, bool) and not isinstance(python, bool):
      yield f"{at}: {str(python)[:120]} != {str(swift)[:120]}"
