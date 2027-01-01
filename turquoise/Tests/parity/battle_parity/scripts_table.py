"""!What the game's scripts take from the battle data, and whether they compile against it. Both read the files."""
from __future__ import annotations

from typing import Any

from .edit_table import Call


def _compiler() -> Any:
   """!The engine's script compiler."""
   from capsule_studio.core import engine
   return engine.tool("script_compiler")


def names(project: Any, _given: dict[str, Any]) -> Any:
   """!The names and records scripts take from the battle manifest, in the port's words.
   @param project  the project
   @return them
   """
   from battlec.combine import expression_texts
   from battlec.field import prompt_text
   from capsule_studio.core.document import DocumentError
   sc, path = _compiler(), project.battle.path
   try:
      layout = sc.load_record_layout(path)
      roles, party_size = sc.record_roles(layout)
      items, shops = sc.load_inventory_names(path)
      effects, actions = sc.load_field_effects(path), sc.load_field_actions(path)
      methods, steps = sc.load_combine_methods(path), sc.load_step_effects(path)
      eggs, calls = sc.load_eggs(path), sc.load_calls(path)
   except sc.ScriptError as e:
      raise DocumentError(e.message) from None
   return {
      "party_size": party_size, "items": [str(i) for i in items], "shops": [str(s) for s in shops],
      "roles": [{"name": n, "id": i, "width": w, "count": c} for n, (i, w, c) in roles.items()],
      "field_effects": [{"name": e["name"], "label": e["label"], "expiry": e["expiry"], "unit": e["unit_id"],
                         "stacking": e["stack_id"],
                         "flags": e["flags"]} for e in effects],
      "step_effects": [{"name": e["name"], "label": e["label"], "every": e["every"], "script": e["script"],
                        "damage": e["damage_id"],
                        "messages": e["message_ids"]} for e in steps],
      "field_actions": [{"name": a["name"], "label": a["label"], "target_name": a["target_name"] or "",
                         "script": a["script"],
                         "question": prompt_text(a) if a["ask"] else None, "requirement": a["requires"] or ""}
                        for a in actions],
      "combine_methods": [{"name": m["name"], "inputs": f"{m['min']}...{m['max']}", "offers_results": m["offers"],
                           "takes_from_boxes": m["from_boxes"], "are_items": [r is None for r in m["records"]]}
                          for m in methods],
      "eggs": {"has_eggs": eggs["eggs"], "nurseries": eggs["nurseries"], "hatch_script": eggs["hatch_script"]},
      "calls": {"lists": calls["lists"], "scripts": calls["scripts"]},
      "incoming": [m["incoming"] for m in calls["methods"]],
      "expressions": [*expression_texts([m["source"] for m in methods]), *eggs["texts"], *calls["texts"]]}


def check(project: Any, _given: dict[str, Any]) -> Any:
   """!The errors and warnings of the game's scripts.
   @param project  the project
   @return them, or None without scripts
   """
   manifest = project.scripts_manifest()
   if manifest is None:
      return None
   done = _compiler().compile_file(manifest)
   return [[d.severity == "error", d.message, d.line] for d in done.diags]


CALLS = [Call("scripts.names", {}, runs=names, weight=2), Call("scripts.check", {}, runs=check, weight=2)]
