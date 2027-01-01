"""!D-36 package 3 step 3C: a game's build usage and its exclusion manifest (the engine's docs/USAGE.md "Exclusion
manifest"), for the project settings window's Build usage panel and `capsule-studio exclude`.

A build folder holds, for each game it built (the project's "name"):

- `usage/GAME.json`: the usage report (which engine modules and script ops the game's data uses);
- `usage/GAME.exclude.json`: what the build says the game can exclude (capsule.exclude/1: the excludable modules no
  record names and no object of the game's code calls, the script ops its scripts do not emit, and (engine D-52)
  the excludable effect VM items its battle logic does not use: ops, reads and hooks, effect_rows(); engine D-53:
  every op, read and hook of the effect VM is excludable, filter_effect_rows() narrows the list);
- `usage/GAME.exclude-check.txt`: the last check of the game's own manifest (errors, warnings, notes);
- for a GBA build, `capsule_GAME.nm`: the program's symbol listing, from which the engine's tools/usage.py tells the
  bytes each module links.

The game's own manifest is the file its project names under "exclude" (reference/exclude.json when the studio
creates it). The engine's tools/usage_exclude.py checks every manifest written here (validate()). Nothing here
imports Qt.
"""
from __future__ import annotations

import json
from dataclasses import dataclass, field
from pathlib import Path
from types import ModuleType
from typing import Any

from . import engine, project
from .document import Document, DocumentError

## The reports' folder in a build folder.
USAGE_FOLDER = "usage"
## The suggestion's and the findings' suffixes (the engine's cmake/usage.cmake).
SUGGESTION_SUFFIX, FINDINGS_SUFFIX = ".exclude.json", ".exclude-check.txt"
## The GBA program's symbol listing: capsule_GAME.nm (the engine's cmake/nm_listing.cmake).
NM_PREFIX, NM_SUFFIX = "capsule_", ".nm"
## The project key naming the manifest.
EXCLUDE_KEY = "exclude"
## The manifest the studio creates when the project names none (relative to the game folder).
DEFAULT_MANIFEST = "reference/exclude.json"
## The reason of an item chosen in the studio that the build did not suggest.
STUDIO_REASON = "chosen in the studio"
## The manifest's item lists.
MODULES, SCRIPT_OPS = "modules", "script_ops"
## The effect list whose items can be core ops (engine D-53).
EFFECT_CORE_LIST = "effect_ops"
## The usage category of the scripts' opcodes.
SCRIPT_OP_CATEGORY = "script.op"
## What an effect list's items are called (the engine's usage_exclude.EFFECT_WORDS; the lists are its EFFECT_LISTS).
EFFECT_LIST_TITLES = {"effect_ops": "op", "effect_refs": "read", "effect_hooks": "hook"}
## The states filter_effect_rows() can keep: the used items, the unused ones, the excluded ones, the ones the build
## offers to exclude that are not excluded yet.
EFFECT_STATES = ("used", "unused", "excluded", "suggested")
## The findings' line prefixes (tools/usage_exclude.py findings_text()).
ERROR_PREFIX, WARNING_PREFIX, NOTE_PREFIX = "error: ", "warning: ", "note: "
## The manifest's JSON indent (tools/usage_exclude.py).
JSON_INDENT = 1


class ExclusionError(ValueError):
   """!A build folder, report or manifest that cannot be read or written."""


def tools() -> tuple[ModuleType, ModuleType]:
   """!The engine's usage tools.
   @return (tools/usage.py, tools/usage_exclude.py)
   @throws ExclusionError when the engine in use has no exclusion manifest (before D-36 package 3)
   """
   try:
      return engine.tool("usage"), engine.tool("usage_exclude")
   except engine.EngineNotFound as e:
      raise ExclusionError(str(e)) from None
   except ImportError:
      raise ExclusionError(f"the engine at {engine.root()} has no exclusion manifest (tools/usage_exclude.py): "
                           f"update it") from None


@dataclass
class ModuleRow:
   """!One engine module of the Build usage table."""

   ## The module (a folder of the engine's src/).
   name: str
   ## The usage categories that use it (empty: no record names it).
   used_by: list[str]
   ## Whether a game can exclude it (tools/usage_exclude.py EXCLUDABLE_MODULES).
   excludable: bool
   ## Whether the build offers to exclude it (in the suggestion).
   suggested: bool
   ## An excludable module no record names that the build did not offer: the game's own code calls it.
   game_code: bool
   ## Whether the game's manifest excludes it.
   excluded: bool
   ## Bytes it links in the GBA program, or None without a listing.
   gba_bytes: int | None


@dataclass
class OpRow:
   """!One script op of the Build usage table."""

   ## The op.
   name: str
   ## Times the game's scripts emit it.
   emitted: int
   ## Whether the build offers to exclude it.
   suggested: bool
   ## Whether the game's manifest excludes it.
   excluded: bool


@dataclass
class EffectRow:
   """!One excludable effect VM item of the Build usage table (engine D-52)."""

   ## The manifest list it is in (effect_ops, effect_refs, effect_hooks).
   key: str
   ## The item (an op, a read or a hook, as the effect compiler spells it).
   name: str
   ## Times the game's battle logic uses it.
   uses: int
   ## Whether the build offers to exclude it.
   suggested: bool
   ## Whether the game's manifest excludes it.
   excluded: bool
   ## Engine D-53: an op nearly every effect program needs (usage_exclude.CORE_EFFECT_OPS): only a game without
   ## effect logic leaves it out.
   core: bool = False


def effect_kind(row: EffectRow) -> str:
   """!What an effect item is (op, read, hook; engine D-53).
   @param row  the item
   @return its kind's title
   """
   return EFFECT_LIST_TITLES.get(row.key, row.key)


def effect_state(row: EffectRow) -> str:
   """!An effect item in one word: excluded, used, suggested (the build offers it) or unused (engine D-53).
   @param row  the item
   @return one of EFFECT_STATES
   """
   return "excluded" if row.excluded else "used" if row.uses else "suggested" if row.suggested else "unused"


@dataclass
class BuildUsage:
   """!What a build folder says about one game."""

   ## The game (the project's name).
   game: str
   ## The usage report.
   report: dict[str, Any]
   ## The build's suggestion (capsule.exclude/1), or None (a build before package 3).
   suggestion: dict[str, Any] | None = None
   ## The last check's findings: (level, text), level "error", "warning" or "note".
   findings: list[tuple[str, str]] = field(default_factory=list)
   ## The link comparison (tools/usage.py compare()) of the GBA listing, or None.
   linked: dict[str, Any] | None = None
   ## The listing read, or None.
   nm_path: Path | None = None


def game_name(doc: Document) -> str:
   """!The game a project builds (its "name": the build's usage/NAME.json).
   @param doc  the project Document
   @return the name
   @throws ExclusionError when the project has none
   """
   name = doc.data.get("name")
   if not isinstance(name, str) or not name:
      raise ExclusionError("the project has no \"name\" (the build names its usage report after it)")
   return name


def parse_findings(text: str) -> list[tuple[str, str]]:
   """!The findings of a check's output.
   @param text  usage/GAME.exclude-check.txt
   @return (level, text) per finding, in order; the summary line is left out
   """
   out = []
   for line in text.splitlines():
      for level, prefix in (("error", ERROR_PREFIX), ("warning", WARNING_PREFIX), ("note", NOTE_PREFIX)):
         if line.startswith(prefix):
            out.append((level, line[len(prefix):]))
   return out


def read_build(build: str | Path, game: str) -> BuildUsage:
   """!Reads what a build folder says about a game.
   @param build  the build folder
   @param game   the game's name
   @return BuildUsage
   @throws ExclusionError when the folder has no report for the game
   """
   usage, usage_exclude = tools()
   folder = Path(build) / USAGE_FOLDER
   report_path = folder / f"{game}.json"
   if not report_path.is_file():
      raise ExclusionError(f"no usage report at {report_path} (build the game: its target capsule_{game}_usage)")
   try:
      out = BuildUsage(game, usage.read_report(report_path))
      suggestion = folder / f"{game}{SUGGESTION_SUFFIX}"
      if suggestion.is_file():
         out.suggestion = usage_exclude.load(suggestion)
      findings = folder / f"{game}{FINDINGS_SUFFIX}"
      if findings.is_file():
         out.findings = parse_findings(findings.read_text(encoding="utf-8", errors="replace"))
      listing = next(Path(build).glob(f"**/{NM_PREFIX}{game}{NM_SUFFIX}"), None)
      if listing is not None:
         out.nm_path = listing
         out.linked = usage.compare(out.report, usage.read_linked(listing.read_text(encoding="utf-8",
                                                                                     errors="replace")))
   except (usage.UsageError, usage_exclude.ExcludeError, OSError) as e:
      raise ExclusionError(str(e)) from None
   return out


def manifest_path(doc: Document) -> Path | None:
   """!The manifest the project names.
   @param doc  the project Document
   @return its path, or None when the project names none
   @throws ExclusionError when "exclude" is not a relative path
   """
   rel = doc.data.get(EXCLUDE_KEY)
   if rel is None:
      return None
   if not isinstance(rel, str) or not rel:
      raise ExclusionError(f"{EXCLUDE_KEY!r} must be a path relative to the game folder")
   return (project.game_folder(doc) / rel).resolve()


def read_manifest(doc: Document) -> dict[str, Any] | None:
   """!The game's own manifest.
   @param doc  the project Document
   @return it, or None when the project names none or the file does not exist yet
   @throws ExclusionError when it does not read or is not a manifest
   """
   path = manifest_path(doc)
   if path is None or not path.is_file():
      return None
   _usage, usage_exclude = tools()
   try:
      return usage_exclude.load(path)
   except usage_exclude.ExcludeError as e:
      raise ExclusionError(str(e)) from None


def names(manifest: dict[str, Any] | None, key: str) -> list[str]:
   """!The names a manifest's list holds.
   @param manifest  the manifest, or None
   @param key       MODULES, SCRIPT_OPS or an effect list (effect_lists())
   @return them
   """
   return [item["name"] for item in (manifest or {}).get(key, [])]


def effect_lists() -> dict[str, tuple[str, tuple[str, ...]]]:
   """!The manifest's effect VM item lists (engine D-52): list key -> (its usage category, the excludable names).
   @return them ({} for an engine before D-52)
   """
   _usage, usage_exclude = tools()
   return dict(getattr(usage_exclude, "EFFECT_LISTS", {}))


def core_effect_ops() -> tuple[str, ...]:
   """!The ops nearly every effect program needs (engine D-53).
   @return them (() for an engine before D-53)
   """
   _usage, usage_exclude = tools()
   return tuple(getattr(usage_exclude, "CORE_EFFECT_OPS", ()))


def effect_rows(usage: BuildUsage, manifest: dict[str, Any] | None) -> list[EffectRow]:
   """!The effect items table: each list's excludable items, in the engine's order.
   @param usage     read_build()'s result
   @param manifest  the game's manifest, or None
   @return the rows
   """
   used = usage.report.get("used", {})
   core = set(core_effect_ops())
   rows = []
   for key, (category, excludable) in effect_lists().items():
      counts = used.get(category, {})
      suggested = set(names(usage.suggestion, key))
      excluded = set(names(manifest, key))
      rows += [EffectRow(key, n, int(counts.get(n, 0)), n in suggested, n in excluded,
                         key == EFFECT_CORE_LIST and n in core) for n in excludable]
   return rows


def filter_effect_rows(rows: list[EffectRow], text: str = "", kind: str = "", state: str = "") -> list[EffectRow]:
   """!The effect items that match a filter (engine D-53: a game may have some 200; the panel's and the command's
   filter).
   @param rows   effect_rows()
   @param text   a part of the name (any case), or "": any
   @param kind   op, read or hook (EFFECT_LIST_TITLES), or "": any
   @param state  one of EFFECT_STATES, or "": any (unused: neither used nor excluded)
   @return the rows that match, in order
   @throws ExclusionError for a kind or a state that is none of them
   """
   if kind and kind not in EFFECT_LIST_TITLES.values():
      raise ExclusionError(f"unknown effect item kind {kind!r} (one of {', '.join(EFFECT_LIST_TITLES.values())})")
   if state and state not in EFFECT_STATES:
      raise ExclusionError(f"unknown effect item state {state!r} (one of {', '.join(EFFECT_STATES)})")
   needle = text.strip().lower()

   def keeps(row: EffectRow) -> bool:
      """!Whether a row matches.
      @param row  the row
      @return True when it does
      """
      if needle and needle not in row.name.lower():
         return False
      if kind and effect_kind(row) != kind:
         return False
      if state == "unused":
         return not row.uses and not row.excluded
      return not state or effect_state(row) == state

   return [row for row in rows if keeps(row)]


def module_rows(usage: BuildUsage, manifest: dict[str, Any] | None) -> list[ModuleRow]:
   """!The modules table: every module the report lists, by name.
   @param usage     read_build()'s result
   @param manifest  the game's manifest, or None
   @return the rows
   """
   _usage, usage_exclude = tools()
   suggested = set(names(usage.suggestion, MODULES))
   excluded = set(names(manifest, MODULES))
   linked = (usage.linked or {}).get("modules", {})
   rows = []
   for name, entry in sorted(usage.report.get("modules", {}).items()):
      excludable = name in usage_exclude.EXCLUDABLE_MODULES
      used = bool(entry.get("used"))
      rows.append(ModuleRow(name, list(entry.get("by", [])), excludable, name in suggested,
                            excludable and not used and usage.suggestion is not None and name not in suggested,
                            name in excluded,
                            linked[name]["bytes"] if name in linked else (0 if usage.linked is not None else None)))
   return rows


def op_rows(usage: BuildUsage, manifest: dict[str, Any] | None) -> list[OpRow]:
   """!The script ops table: the script VM's ops, in id order.
   @param usage     read_build()'s result
   @param manifest  the game's manifest, or None
   @return the rows
   """
   _usage, usage_exclude = tools()
   emitted = usage.report.get("used", {}).get(SCRIPT_OP_CATEGORY, {})
   suggested = set(names(usage.suggestion, SCRIPT_OPS))
   excluded = set(names(manifest, SCRIPT_OPS))
   return [OpRow(op, int(emitted.get(op, 0)), op in suggested, op in excluded) for op in usage_exclude.script_ops()]


def build_manifest(usage: BuildUsage, modules: list[str], ops: list[str],
                   old: dict[str, Any] | None = None, effect: dict[str, list[str]] | None = None) -> dict[str, Any]:
   """!A manifest of the chosen items, each with its reason: the build's, the old manifest's, else STUDIO_REASON.
   @param usage    read_build()'s result
   @param modules  the modules to exclude
   @param ops      the script ops to exclude
   @param old      the game's manifest before, or None
   @param effect   the effect items to exclude by list (engine D-52), or None: the old manifest's
   @return the manifest
   """
   _usage, usage_exclude = tools()

   def reasons(key: str) -> dict[str, str]:
      """!Known reasons of a list, the build's over the old manifest's.
      @param key  MODULES or SCRIPT_OPS
      @return name -> reason
      """
      known = {i["name"]: i.get("reason", "") for i in (old or {}).get(key, [])}
      known.update({i["name"]: i.get("reason", "") for i in (usage.suggestion or {}).get(key, [])})
      return known

   def items(key: str, chosen: list[str]) -> list[dict[str, str]]:
      """!A list's items, in the order chosen, without repeats.
      @param key     MODULES or SCRIPT_OPS
      @param chosen  the names
      @return the items
      """
      known = reasons(key)
      return [{"name": n, "reason": known.get(n) or STUDIO_REASON} for n in dict.fromkeys(chosen)]

   generated_from = (usage.suggestion or {}).get("generated_from", f"{USAGE_FOLDER}/{usage.game}.json")
   out = {"schema": usage_exclude.SCHEMA, "game": usage.game, "generated_from": generated_from,
          MODULES: items(MODULES, modules), SCRIPT_OPS: items(SCRIPT_OPS, ops)}
   for key in effect_lists():   # D-52: kept from the old manifest unless chosen
      chosen = (effect or {}).get(key, []) if effect is not None else names(old, key)
      out[key] = items(key, chosen)
   return out


def save(doc: Document, manifest: dict[str, Any]) -> tuple[Path, bool]:
   """!Writes the game's manifest: the file the project names, or reference/exclude.json, which the project then
   names (one undo step; the project is saved with the project window).
   @param doc       the project Document
   @param manifest  the manifest
   @return (the file written, whether the project's "exclude" was added)
   @throws ExclusionError when the manifest does not validate or the file cannot be written
   """
   _usage, usage_exclude = tools()
   try:
      usage_exclude.validate(manifest)
   except usage_exclude.ExcludeError as e:
      raise ExclusionError(str(e)) from None
   path = manifest_path(doc)
   added = path is None
   if added:
      path = (project.game_folder(doc) / DEFAULT_MANIFEST).resolve()
   try:
      path.parent.mkdir(parents=True, exist_ok=True)
      path.write_text(json.dumps(manifest, indent=JSON_INDENT, ensure_ascii=False) + "\n", encoding="utf-8",
                      newline="\n")
   except OSError as e:
      raise ExclusionError(f"cannot write {path}: {e}") from None
   if added:
      try:
         with doc.edit("Name the exclusion manifest") as data:
            data[EXCLUDE_KEY] = DEFAULT_MANIFEST
      except DocumentError as e:
         raise ExclusionError(str(e)) from None
   return path, added


def summary(usage: BuildUsage, manifest: dict[str, Any] | None, text: str = "", kind: str = "",
            state: str = "") -> str:
   """!The build usage as text (the command line).
   @param usage     read_build()'s result
   @param manifest  the game's manifest, or None
   @param text      the effect items listed: a part of their name (filter_effect_rows())
   @param kind      ... their kind
   @param state     ... their state
   @return the lines
   @throws ExclusionError for an unknown kind or state
   """
   effect_filter = (text, kind, state)   # the module lines below reuse the name state
   rows = module_rows(usage, manifest)
   ops = op_rows(usage, manifest)
   lines = [f"Build usage of {usage.game}"]
   if usage.suggestion is None:
      lines.append("   (the build wrote no suggestion: build with an engine that has the exclusion manifest)")
   lines.append("Modules (excludable):")
   for r in (r for r in rows if r.excludable):
      state = ("excluded" if r.excluded else "can be excluded" if r.suggested else
               "called by the game's code" if r.game_code else "used by " + ", ".join(r.used_by) if r.used_by else
               "kept")
      size = f", {r.gba_bytes} B on the GBA" if r.gba_bytes else ""
      lines.append(f"   {r.name}: {state}{size}")
   lines.append(f"Script ops: {sum(o.excluded for o in ops)} excluded, "
                f"{sum(o.suggested and not o.excluded for o in ops)} more can be, "
                f"{sum(o.emitted > 0 for o in ops)} used by the scripts")
   effect = effect_rows(usage, manifest)
   if effect:
      # engine D-53: a count per kind, then the items the filter keeps (every one without a filter)
      lines.append("Effect items (excludable):")
      for title in dict.fromkeys(effect_kind(r) for r in effect):
         of_kind = [r for r in effect if effect_kind(r) == title]
         lines.append(f"   {len(of_kind)} {title}s: {sum(r.uses > 0 for r in of_kind)} used, "
                      f"{sum(r.excluded for r in of_kind)} excluded, "
                      f"{sum(r.suggested and not r.excluded for r in of_kind)} more can be")
      shown = filter_effect_rows(effect, *effect_filter)
      if len(shown) < len(effect):
         lines.append(f"   ({len(shown)} of {len(effect)} shown)")
      for r in shown:
         item_state = "excluded" if r.excluded else "can be excluded" if r.suggested else \
            f"used {r.uses} time(s)" if r.uses else "kept"
         lines.append(f"   {effect_kind(r)} {r.name}: {item_state}" + (" (core)" if r.core else ""))
   if usage.findings:
      lines.append("The last build's check:")
      lines += [f"   {level}: {text}" for level, text in usage.findings]
   return "\n".join(lines) + "\n"
