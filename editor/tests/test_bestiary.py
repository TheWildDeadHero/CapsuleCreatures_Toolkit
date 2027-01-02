#!/usr/bin/env python3
"""!The bestiary (core.bestiary, `capsule-studio bestiary`, the plugin points of plugin API 3) on copies of the
engine's bestiary sandbox (apps/sandbox_bestiary: every parameter kind, two dexes, the habitat with overrides and
spawn-rarity tiers, the reveal rules; the map tint's maps and minimaps) and
the map sample (apps/sandbox_map: the Starter's bestiary); no Qt. Also the reference rules' workspace locator
(core.templates.reference_candidates(): a second work copy finds its own PocketProject copy first).
"""
from __future__ import annotations

import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.cli.main import main as cli  # noqa: E402
from capsule_studio.core import bestiary as bs  # noqa: E402
from capsule_studio.core import project as project_core  # noqa: E402
from capsule_studio.core import templates  # noqa: E402
from capsule_studio.core.battle import BattleProject, references, remove_entry, rename_entry  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.world import Project  # noqa: E402
from capsule_studio.plugins import loader, registry  # noqa: E402
from sample_data import copy_engine_apps, make_field_game  # noqa: E402

## The toolkit's example plugins.
EXAMPLES = Path(__file__).resolve().parents[2] / "examples" / "plugins"
## The sample plugin of the Bestiary page's points.
SAMPLE_PLUGIN = EXAMPLES / "bestiary_sample"


class BestiaryGame(unittest.TestCase):
   """!Base: a copy of the bestiary sandbox (and the map sample) with the Starter they name, per test.

   @var root
   The temporary apps folder.
   @var game
   The bestiary sandbox's game folder.
   @var project
   Its reference/project.json.
   """

   def setUp(self) -> None:
      """!Copies the sandboxes.
      @return None
      """
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_bestiary_")),
                                   ["sandbox_bestiary", "sandbox_map"], ("data", "reference"))
      self.game = self.root / "sandbox_bestiary"
      self.project = self.game / "reference" / "project.json"

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.root.parent, ignore_errors=True)

   def open(self) -> bs.Bestiary:
      """!Opens the sandbox's bestiary.
      @return Bestiary
      """
      return bs.Bestiary.open(self.project)

   def saved(self) -> dict:
      """!The bestiary file as saved.
      @return its JSON
      """
      return json.loads((self.game / "data" / "bestiary.json").read_text(encoding="utf-8"))

   def run_cli(self, *args: object) -> tuple[int, str]:
      """!Runs capsule-studio.
      @param args  arguments
      @return (status, stdout and stderr)
      """
      out, err = io.StringIO(), io.StringIO()
      with redirect_stdout(out), redirect_stderr(err):
         status = cli([str(a) for a in args])
      return status, out.getvalue() + err.getvalue()


class CoreTests(BestiaryGame):
   """!core.bestiary on the sandbox."""

   def test_opens_and_computes_the_habitat(self) -> None:
      """!The sandbox compiles; the habitat comes from the compiler (computed, override, result, names).
      @return None
      """
      b = self.open()
      self.assertIsNone(b.error())
      self.assertEqual(b.warnings(), [])
      self.assertEqual(b.entry_keys()[:3], ["sproutle", "sproutle_bloom", "duskowl"])
      self.assertEqual(b.area_names(), ["meadow", "pond", "cave", "ridge"])
      self.assertEqual(b.habitat_name(), "habitat")
      self.assertIn("Sproutle", b.species_names())
      dusk = b.habitat("duskowl")
      self.assertEqual([(r.area, r.methods, r.conditions) for r in dusk.computed],
                       [("meadow", ["walk"], ["night"]), ("cave", ["walk"], ["night"])])
      volt = b.habitat("voltmink")
      self.assertEqual([r.area for r in volt.computed], ["meadow", "pond"])
      self.assertEqual([r.area for r in volt.records], ["meadow"])
      self.assertEqual(volt.removed, ["pond"])
      glim = b.habitat("glimmet")
      self.assertEqual(([r.area for r in glim.records], glim.added, glim.records[0].methods),
                       (["ridge"], ["ridge"], []))
      self.assertTrue(b.habitat("starmote").hidden)
      self.assertEqual(b.habitat("starmote").records, [])
      self.assertEqual(b.encounter_maps(), ["meadow_east", "meadow_west", "pond", "cave"])
      self.assertEqual(b.unplaced_maps(), [])

   def test_a_change_that_stops_compiling_is_refused(self) -> None:
      """!A value out of range is refused with the compiler's message; nothing changes, no undo step.
      @return None
      """
      b = self.open()
      before = json.dumps(b.data)
      with self.assertRaisesRegex(DocumentError, "entry 'duskowl' height: expected an integer 0 to 1023"):
         bs.set_value(b, "duskowl", "height", 5000)
      self.assertEqual(json.dumps(b.data), before)
      self.assertIsNone(b.doc.undo_label())
      self.assertFalse(b.doc.dirty)
      bs.set_value(b, "duskowl", "height", 1000)
      self.assertEqual(b.value("duskowl", "height"), 1000)
      self.assertEqual(b.doc.undo_label(), "duskowl height")
      b.doc.undo()
      self.assertEqual(b.value("duskowl", "height"), 9)

   def test_entries(self) -> None:
      """!Add, move, rename (dexes and values follow), species, remove (values and dex places go), fill.
      @return None
      """
      b = self.open()
      self.assertEqual(bs.add_entry(b, "mossle", "Sproutle", 1), 1)
      self.assertEqual(b.entry_keys()[1], "mossle")
      with self.assertRaisesRegex(DocumentError, "already"):
         bs.add_entry(b, "mossle")
      self.assertEqual(bs.move_entry(b, "mossle", -1), 0)
      self.assertEqual(bs.move_entry(b, "mossle", -1), 0)   # at the top already
      bs.set_entry(b, "duskowl", "nightowl")
      self.assertIn("nightowl", b.dex_entries("valley"))
      self.assertEqual(b.value("nightowl", "category"), "Dusk Owl")
      self.assertEqual(list(b.data["values"])[2], "nightowl")   # in the old key's place
      bs.set_entry(b, "nightowl", clear_species=True)
      self.assertNotIn("species", b.entry("nightowl"))
      self.assertEqual(b.habitat("nightowl").computed, [])
      bs.remove_entry(b, "nightowl")
      self.assertNotIn("nightowl", b.dex_entries("valley"))
      self.assertNotIn("nightowl", b.data["values"])
      added = bs.fill_entries(b)
      self.assertIn("duskowl", added)   # its species has no entry any more
      species = b.species_names()
      self.assertEqual([b.entry(k)["species"] for k in added],
                       [x for x in species if x not in {"Sproutle", "Tidepup", "Voltmink", "Clodbun", "Glimmet",
                                                         "Starmote"}])   # the battle data's order
      self.assertEqual(bs.fill_entries(b), [])
      self.assertEqual(bs.key_for("Mr. Mime", []), "mr_mime")
      self.assertEqual(bs.key_for("Mr. Mime", ["mr_mime"]), "mr_mime_2")
      self.assertEqual(bs.key_for("123", []), "entry_123")

   def test_last_entry_is_kept(self) -> None:
      """!Removing every entry is refused by the compiler (a bestiary has 1 to N entries).
      @return None
      """
      b = self.open()
      bs.remove_dex(b, "valley")   # a dex with its own list keeps at least one entry
      for key in b.entry_keys()[:-1]:
         bs.remove_entry(b, key)
      with self.assertRaisesRegex(DocumentError, "entries lists 1 to"):
         bs.remove_entry(b, b.entry_keys()[0])

   def test_dexes(self) -> None:
      """!Add, rename, set, the entries' order in a dex, all, remove (one is kept).
      @return None
      """
      b = self.open()
      bs.add_dex(b, "ridge", ["glimmet", "starmote"])
      self.assertEqual(b.dex_entries("ridge"), ["glimmet", "starmote"])
      bs.dex_move_entry(b, "ridge", "starmote", -1)
      self.assertEqual(b.dex_entries("ridge"), ["starmote", "glimmet"])
      bs.dex_add_entry(b, "ridge", "duskowl", 1)
      self.assertEqual(b.dex_entries("ridge"), ["starmote", "duskowl", "glimmet"])
      with self.assertRaisesRegex(DocumentError, "already"):
         bs.dex_add_entry(b, "ridge", "duskowl")
      bs.dex_remove_entry(b, "ridge", "starmote")
      bs.rename_dex(b, "ridge", "heights")
      self.assertEqual(b.dex("heights")["entries"], ["duskowl", "glimmet"])
      bs.dex_move_entry(b, "national", "duskowl", 1)   # a dex of every entry gets its own list
      self.assertEqual(b.dex_entries("national")[2:4], ["tidepup", "duskowl"])
      bs.set_dex(b, "national", bs.ALL)
      self.assertEqual(b.dex("national")["entries"], bs.ALL)
      self.assertEqual(bs.move_dex(b, "heights", -1), 1)
      for name in ("heights", "valley"):
         bs.remove_dex(b, name)
      with self.assertRaisesRegex(DocumentError, "dexes lists 1 to"):
         bs.remove_dex(b, "national")
      with self.assertRaisesRegex(DocumentError, "listed twice"):
         bs.set_dex(b, "national", ["duskowl", "duskowl"])

   def test_parameters(self) -> None:
      """!Add, rename (values follow), a kind change that values do not fit (refused, or with their values
      dropped), settings taken away, move, remove (values go).
      @return None
      """
      b = self.open()
      bs.add_param(b, "weight", "number", {"bits": 12}, 1)
      self.assertEqual([p["name"] for p in b.params()][:2], ["category", "weight"])
      with self.assertRaisesRegex(DocumentError, "has no choices"):
         bs.add_param(b, "bad", "number", {"choices": ["a"]})
      with self.assertRaisesRegex(DocumentError, "unknown parameter kind"):
         bs.add_param(b, "bad", "colour")
      self.assertEqual(bs.rename_param(b, "height", "size"), 8)
      self.assertEqual(b.value("duskowl", "size"), 9)
      self.assertIsNone(b.value("duskowl", "height"))
      with self.assertRaisesRegex(DocumentError, "unknown choice 4"):
         bs.set_param(b, "size", "choice", {"choices": ["small", "large"]})
      self.assertEqual(b.param("size")["kind"], "number")
      self.assertEqual(bs.set_param(b, "size", "choice", {"choices": ["small", "large"]}, clear_values=True), 8)
      self.assertEqual(b.param("size"), {"name": "size", "kind": "choice", "choices": ["small", "large"]})
      bs.set_value(b, "duskowl", "size", "large")
      bs.set_param(b, "weight", settings={"bits": None, "max": 500})
      self.assertEqual(b.param("weight"), {"name": "weight", "kind": "number", "max": 500})
      self.assertEqual(bs.move_param(b, "weight", 1), 2)
      self.assertEqual(bs.remove_param(b, "size"), 1)
      self.assertNotIn("size", b.values("duskowl"))
      with self.assertRaisesRegex(DocumentError, "save parameter"):
         bs.set_value(b, "duskowl", "met", 3)

   def test_values_as_text(self) -> None:
      """!parse_value() and format_value() for every kind; shown_value() marks a default.
      @return None
      """
      b = self.open()
      cases = {"height": ("0x10", 16), "category": ("Seed, Big", "Seed, Big"), "color": ("blue", "blue"),
               "marks": ("glows, flies", ["glows", "flies"]), "rival": ("Glimmet", "Glimmet"),
               "home": ("pond", "pond"), "sizes": ("1, 2, 3", [1, 2, 3])}
      for name, (text, want) in cases.items():
         self.assertEqual(bs.parse_value(b.param(name), text), want, name)
         self.assertEqual(bs.parse_value(b.param(name), bs.format_value(b.param(name), want)), want, name)
      self.assertEqual(bs.parse_value({"kind": "list", "of": "flags"}, "a+b, c"), [["a", "b"], ["c"]])
      self.assertEqual(bs.parse_value(b.param("marks"), "-"), [])
      with self.assertRaisesRegex(DocumentError, "a number"):
         bs.parse_value(b.param("height"), "tall")
      bs.set_param(b, "height", settings={"default": 2})
      bs.set_value(b, "duskowl", "height", None)
      self.assertEqual(bs.shown_value(b, "duskowl", "height"), "(2)")
      self.assertEqual(bs.shown_value(b, "sproutle", "height"), "4")

   def test_areas(self) -> None:
      """!Add, maps, rename (values, defaults and overrides follow), remove (refused while a value names it;
      overrides drop it), maps with encounter tables in no area.
      @return None
      """
      b = self.open()
      bs.add_area(b, "lake", ["pond"])
      self.assertEqual(b.area_of_maps()["pond"], ["pond", "lake"])
      with self.assertRaisesRegex(DocumentError, "unknown map 'nowhere'"):
         bs.set_area_maps(b, "lake", ["nowhere"])
      bs.set_area_map(b, "lake", "house", True)
      self.assertEqual(b.area("lake")["maps"], ["pond", "house"])
      bs.set_area_map(b, "lake", "pond", False)
      self.assertEqual(b.area("lake")["maps"], ["house"])
      bs.set_override(b, "glimmet", add=["lake"])
      self.assertEqual(bs.rename_area(b, "meadow", "fields"), 2)   # sproutle's and sproutle_bloom's home
      self.assertEqual(b.value("sproutle", "home"), "fields")
      bs.rename_area(b, "lake", "loch")
      self.assertEqual(bs.override(b, "glimmet")["add"], ["ridge", "loch"])
      with self.assertRaisesRegex(DocumentError, "still used by: tidepup home"):
         bs.remove_area(b, "pond")
      bs.remove_area(b, "loch")
      self.assertEqual(bs.override(b, "glimmet")["add"], ["ridge"])
      bs.set_area_maps(b, "pond", [])
      self.assertEqual(b.unplaced_maps(), ["pond"])
      self.assertIn("map 'pond' has encounter tables but is in no area", b.warnings()[0])
      self.assertEqual([d.level for d in b.diagnostics()], ["warning"])
      self.assertTrue(b.diagnostics()[0].message.startswith("bestiary.json: map 'pond'"))
      self.assertEqual(bs.move_area(b, "ridge", -1), 2)

   def test_habitat_overrides(self) -> None:
      """!Add, take out, clear, hidden; an empty override leaves the manifest.
      @return None
      """
      b = self.open()
      o = bs.set_override(b, "duskowl", add=["pond"], remove=["cave"])
      self.assertEqual(o, {"add": ["pond"], "remove": ["cave"], "hidden": False})
      self.assertEqual([r.area for r in b.habitat("duskowl").records], ["meadow", "pond"])
      bs.set_override(b, "duskowl", remove=["pond"])   # leaves the add list
      self.assertEqual(bs.override(b, "duskowl"), {"add": [], "remove": ["cave", "pond"], "hidden": False})
      bs.set_override(b, "duskowl", clear=["cave", "pond"], hidden=True)
      self.assertEqual(b.value("duskowl", "habitat"), {"hidden": True})
      bs.set_override(b, "duskowl", hidden=False)
      self.assertNotIn("habitat", b.values("duskowl"))
      with self.assertRaisesRegex(DocumentError, "no area 'moon'"):
         bs.set_override(b, "duskowl", add=["moon"])

   def test_functions(self) -> None:
      """!Rename (overrides follow), remove (overrides go), add again; one habitat function at most.
      @return None
      """
      b = self.open()
      self.assertEqual(bs.rename_function(b, "habitat", "range"), 3)
      self.assertEqual(b.value("starmote", "range"), {"hidden": True})
      with self.assertRaisesRegex(DocumentError, "at most one habitat"):
         bs.add_function(b, "habitat")
      self.assertEqual(bs.remove_function(b, "range"), 3)
      self.assertIsNone(b.habitat_name())
      self.assertIsNone(b.habitat("duskowl"))
      bs.add_function(b, "habitat")
      self.assertEqual(b.habitat("glimmet").records, [])

   def test_tiers(self) -> None:
      """!The habitat's tiers: each record's per method, edits checked by the compiler, the map tint.
      @return None
      """
      b = self.open()
      self.assertEqual([t["name"] for t in b.tiers()], ["common", "uncommon", "rare"])
      cave = next(r for r in b.habitat("duskowl").records if r.area == "cave")
      self.assertEqual((cave.methods, cave.tiers, cave.shares), (["walk"], ["uncommon"], [bs.Fraction(1, 2)]))
      self.assertEqual(b.habitat("glimmet").records[0].tiers, [])   # added: no tier
      self.assertEqual(b.area_tiers("duskowl"), {"meadow": 0, "cave": 1})
      self.assertEqual(b.area_tiers("glimmet"), {"ridge": None})
      self.assertEqual(b.area_tiers("starmote"), {})   # hidden
      self.assertEqual(b.map_tints("duskowl"), {"meadow_east": 0, "meadow_west": 0, "cave": 1})
      self.assertEqual(b.map_tints("voltmink"), {"meadow_east": 2, "meadow_west": 2})
      # a map in two areas: the most common tier of the two
      bs.set_area_maps(b, "ridge", ["cave"])
      bs.set_override(b, "duskowl", add=["ridge"])
      self.assertEqual(b.map_tints("duskowl")["cave"], 1)   # the ridge has no tier
      with self.assertRaisesRegex(DocumentError, "min must be below"):
         bs.add_tier(b, "mythic", bs.parse_share("1%"))
      bs.set_tier(b, "rare", minimum=bs.parse_share("1/20"))
      bs.add_tier(b, "mythic", bs.parse_share("0"))
      self.assertEqual(b.tiers()[-2:], [{"name": "rare", "min": "1/20"}, {"name": "mythic", "min": 0}])
      with self.assertRaisesRegex(DocumentError, "min must be below"):
         bs.move_tier(b, "mythic", -1)   # up past the rare tier: out of order
      self.assertEqual(bs.move_tier(b, "mythic", 1), 3)   # already the last
      bs.set_tier(b, "mythic", new_name="legend")
      with self.assertRaisesRegex(DocumentError, "a tier 'common' already"):
         bs.set_tier(b, "legend", new_name="common")
      bs.remove_tier(b, "legend")
      self.assertEqual(bs.clear_tiers(b), 3)
      self.assertNotIn("tiers", b.habitat_function())
      self.assertEqual(b.area_tiers("duskowl"), {"meadow": None, "cave": None, "ridge": None})
      with self.assertRaisesRegex(DocumentError, "no tier 'rare'"):
         bs.remove_tier(b, "rare")
      self.assertEqual((bs.parse_share("0.25"), bs.parse_share("20%"), bs.format_share(0.25)), (0.25, "20%", "0.25"))
      self.assertEqual(bs.percent(bs.Fraction(2, 7)), "28.6%")

   def test_reveal(self) -> None:
      """!Reveal rules: added, changed, moved, removed (each checked); renames and removals follow; the preview.
      @return None
      """
      b = self.open()
      self.assertEqual(len(b.reveal_rules()), 4)   # D-52: the sandbox's color rule asks research level 1
      self.assertEqual(b.counters(), ["met", "defeated"])
      self.assertIn("habitat", b.subjects())
      self.assertNotIn("reveal", b.subjects())
      shown = dict(b.reveal_preview("seen"))
      self.assertEqual((shown["category"], shown["habitat"], shown["height"], shown["met"]), (True, True, False, True))
      self.assertFalse(dict(b.reveal_preview("caught"))["sizes"])
      self.assertTrue(dict(b.reveal_preview("caught", {"met": 2}))["sizes"])
      self.assertFalse(dict(b.reveal_preview("unseen"))["category"])
      self.assertEqual(bs.parse_when("caught, met>=2"), ["caught", {"param": "met", "at_least": 2}])
      self.assertEqual(bs.format_when(["caught", {"param": "met", "at_least": 2}]), "caught, met>=2")
      with self.assertRaisesRegex(DocumentError, "a condition is seen, caught"):
         bs.parse_when("heard")
      self.assertEqual(bs.add_rule(b, ["color"], bs.parse_when("met>=1"), index=0), 0)
      self.assertTrue(dict(b.reveal_preview("unseen", {"met": 1}))["color"])
      with self.assertRaisesRegex(DocumentError, "save number parameter"):
         bs.set_rule(b, 0, when=bs.parse_when("height>=1"))
      with self.assertRaisesRegex(DocumentError, "no parameter or function 'moon'"):
         bs.add_rule(b, ["moon"], "seen")
      bs.set_rule(b, 0, params=["color", "marks"])
      self.assertEqual(bs.move_rule(b, 0, 1), 1)
      self.assertEqual(b.reveal_rules()[1]["params"], ["color", "marks"])
      # renames follow into the rules (shown subjects and counters); a removed subject leaves them
      bs.rename_param(b, "met", "times_met")
      self.assertEqual(b.reveal_rules()[1]["when"], {"param": "times_met", "at_least": 1})
      self.assertEqual(b.task("sightings")["counter"], "times_met")   # D-52: the research task's counter
      bs.rename_function(b, "habitat", "range")
      self.assertEqual(b.reveal_rules()[0]["params"], ["category", "range"])
      bs.remove_param(b, "color")   # D-52: the research rule showing only it goes too
      self.assertEqual(b.reveal_rules()[1]["params"], ["marks"])
      bs.remove_param(b, "marks")   # the rule showing only it goes
      self.assertEqual(len(b.reveal_rules()), 3)
      with self.assertRaisesRegex(DocumentError, "save number parameter"):
         bs.remove_param(b, "times_met")   # a condition counts it: refused
      bs.remove_rule(b, 2)
      with self.assertRaisesRegex(DocumentError, "no reveal rule 9"):
         bs.remove_rule(b, 8)
      self.assertEqual(bs.remove_function(b, "reveal"), 0)
      self.assertEqual(b.reveal_rules(), [])
      with self.assertRaisesRegex(DocumentError, "no reveal function"):
         bs.add_rule(b, ["category"], "seen")
      bs.add_function(b, "reveal", bs.REVEAL_KIND)
      self.assertEqual(b.reveal_function(), {"name": "reveal", "kind": "reveal", "rules": []})
      self.assertTrue(all(on for _n, on in b.reveal_preview("unseen")))

   def test_research(self) -> None:
      """!D-52: the research tasks (added, changed, moved, removed: each checked), the levels, the preview as the engine
      counts it; entry and parameter renames and removals follow; research_level in a reveal rule.
      @return None
      """
      b = self.open()
      self.assertEqual(b.task_names(), ["sightings", "defeats"])
      self.assertEqual(b.research_levels(), [20, 40, 60])
      self.assertIn("move_used", bs.task_events())
      view = b.research_preview("tidepup", {"met": 2, "defeated": 3})
      self.assertEqual((view.points, view.level), (10 + 10 + 10 + 20, 2))
      self.assertEqual([(x.task, x.reached, x.points) for x in view.tasks], [("sightings", 2, 20), ("defeats", 2, 30)])
      self.assertEqual(b.research_preview("tidepup").level, 0)
      self.assertTrue(dict(b.reveal_preview("unseen", {"met": 2}, "tidepup"))["color"])   # research level 1
      self.assertFalse(dict(b.reveal_preview("caught", {"met": 1}, "tidepup"))["color"])
      with self.assertRaisesRegex(DocumentError, "no entry 'nobody'"):
         b.research_preview("nobody")
      # a task of two entries on a new counter, counting one move
      bs.add_param(b, "sparks", "number", {"bits": 8, "storage": "save"})
      self.assertEqual(bs.add_task(b, "arcs", "move_used", "sparks", [1, 3], [5, 15], move="Arc Bolt",
                                   entries=["voltmink", "duskowl"], index=0), 0)
      self.assertEqual(b.task("arcs"), {"name": "arcs", "event": "move_used", "counter": "sparks", "steps": [1, 3],
                                        "points": [5, 15], "move": "Arc Bolt", "entries": ["voltmink", "duskowl"]})
      self.assertEqual([x.task for x in b.research_preview("voltmink").tasks], ["arcs", "sightings", "defeats"])
      self.assertEqual([x.task for x in b.research_preview("tidepup").tasks], ["sightings", "defeats"])
      for bad, needle in (({"move": "Nothing"}, "unknown move 'Nothing'"), ({"steps": [3, 1]}, "steps must rise"),
                          ({"counter": "height"}, "save number parameter"), ({"event": "heard"}, "event is one of"),
                          ({"counter": "met"}, "share the counter 'met'")):
         with self.subTest(bad=bad), self.assertRaisesRegex(DocumentError, needle):
            bs.set_task(b, "arcs", **bad)
      with self.assertRaisesRegex(DocumentError, "a research task 'defeats' already"):
         bs.add_task(b, "defeats", "seen", "sparks", [1], 1)
      bs.set_task(b, "arcs", new_name="bolts", move="", entries=[])
      self.assertEqual(b.task("bolts"), {"name": "bolts", "event": "move_used", "counter": "sparks", "steps": [1, 3],
                                         "points": [5, 15]})
      self.assertEqual(bs.move_task(b, "bolts", 1), 1)
      self.assertEqual(b.task_names(), ["sightings", "bolts", "defeats"])
      bs.set_task(b, "bolts", entries=["voltmink"])
      # renames and removals follow
      bs.set_entry(b, "voltmink", new_key="sparkmink")
      self.assertEqual(b.task("bolts")["entries"], ["sparkmink"])
      bs.rename_param(b, "sparks", "zaps")
      self.assertEqual(b.task("bolts")["counter"], "zaps")
      with self.assertRaisesRegex(DocumentError, "entries lists entry keys"):
         bs.remove_entry(b, "sparkmink")   # the task would name no entry
      bs.remove_task(b, "bolts")
      bs.remove_entry(b, "sparkmink")
      with self.assertRaisesRegex(DocumentError, "levels must rise"):
         bs.set_levels(b, [10, 5])
      bs.set_levels(b, [10])
      self.assertEqual(b.research_preview("tidepup", {"met": 1}).level, 1)
      # a research_level condition in a reveal rule
      self.assertEqual(bs.parse_when("caught, research_level>=1"), ["caught", {"research_level": 1}])
      self.assertEqual(bs.format_when({"research_level": 2}), "research_level>=2")
      bs.add_rule(b, ["height"], bs.parse_when("research_level>=1"))
      self.assertTrue(dict(b.reveal_preview("unseen", {"met": 1}, "tidepup"))["height"])
      with self.assertRaisesRegex(DocumentError, "no research task 'moon'"):
         bs.remove_task(b, "moon")
      # the function: removed (its level condition refused first), added back empty
      with self.assertRaisesRegex(DocumentError, "no research function"):
         bs.remove_function(b, "research")
      for k in reversed(range(len(b.reveal_rules()))):
         if "research_level" in bs.format_when(b.reveal_rules()[k]["when"]):
            bs.remove_rule(b, k)
      bs.remove_function(b, "research")
      with self.assertRaisesRegex(DocumentError, "no research function"):
         bs.add_task(b, "t", "seen", "met", [1], 1)
      bs.add_function(b, bs.DEFAULT_RESEARCH_NAME, bs.RESEARCH_KIND)
      self.assertEqual(b.research_function(), {"name": "research", "kind": "research", "tasks": [], "levels": []})
      self.assertEqual(b.research_preview("tidepup").level, 0)

   def test_minimap(self) -> None:
      """!core.mapview.minimap(): one pixel per metatile, the backdrop under the layers.
      @return None
      """
      from capsule_studio.core import mapview
      world = Project.open(self.game / "data" / "world.json")
      mp, error = world.compiled_map("cave")
      self.assertIsNone(error)
      w, h, rgba = mapview.minimap(mp)
      _x0, _y0, bw, bh = mapview.map_bounds(mp)
      self.assertEqual((w, h, len(rgba)), (bw, bh, bw * bh * 4))
      self.assertTrue(all(rgba[k] == mapview.OPAQUE for k in range(3, len(rgba), 4)))

   def test_saved_with_the_world(self) -> None:
      """!The bestiary is a Document of the world Project: saved by its save_all(), counted unsaved.
      @return None
      """
      world = Project.open(self.game / "data" / "world.json")
      b = bs.Bestiary.for_world(world)
      self.assertIn(b.doc, world.documents())
      bs.set_value(b, "duskowl", "height", 10)
      self.assertTrue(world.dirty)
      world.save_all()
      self.assertEqual(self.saved()["values"]["duskowl"]["height"], 10)
      self.assertIs(bs.Bestiary.for_world(world).doc, b.doc)   # opened once
      self.assertIsNone(bs.Bestiary.for_world(Project.open(self.root / "sandbox_map" / "data" / "world.json"))
                        .error())

   def test_new_bestiary(self) -> None:
      """!create(): project.json names it, an entry per species, one dex, the habitat function; one undo step of
      both files; refused when the project names one already or the file exists.
      @return None
      """
      game = self.root / "sandbox_map"
      pj = game / "reference" / "project.json"
      data = json.loads(pj.read_text(encoding="utf-8"))
      del data["bestiary"]
      pj.write_text(json.dumps(data), encoding="utf-8")
      with self.assertRaisesRegex(DocumentError, "exists already"):
         bs.create(pj)
      (game / "data" / "bestiary.json").unlink()
      world = Project.open(game / "data" / "world.json")
      b = bs.create(pj, world)
      self.assertIsNone(b.error())
      self.assertEqual(len(b.entries()), len(b.species_names()))
      self.assertEqual(b.dexes(), [{"name": bs.DEFAULT_DEX_NAME, "entries": bs.ALL}])
      self.assertEqual(b.habitat_name(), bs.DEFAULT_HABITAT_NAME)
      self.assertEqual(len(b.warnings()), len(b.encounter_maps()))   # no area yet
      self.assertIn(b.doc, world.documents())
      b.project_doc.undo()
      self.assertNotIn("bestiary", b.project_doc.data)
      self.assertNotIn(b.doc, world.documents())
      b.project_doc.redo()
      self.assertIn(b.doc, world.documents())
      world.save_all()
      self.assertEqual(json.loads(pj.read_text(encoding="utf-8"))["bestiary"], "data/bestiary.json")
      self.assertTrue((game / "data" / "bestiary.json").is_file())
      with self.assertRaisesRegex(DocumentError, "names a bestiary already"):
         bs.create(pj)

   def test_game_files(self) -> None:
      """!The project manifest's data files include the bestiary.
      @return None
      """
      self.assertIn("bestiary", dict(project_core.GAME_FILES))
      files = project_core.game_files(project_core.open_project(self.project))
      self.assertEqual(files["bestiary"], (self.game / "data" / "bestiary.json").resolve())


class SpeciesRenameTests(unittest.TestCase):
   """!A species rename in the battle data follows into the game's bestiary (the map sample as one game)."""

   def setUp(self) -> None:
      """!The map sample with the Starter inside one game folder.
      @return None
      """
      ## The game folder.
      self.game = Path(tempfile.mkdtemp(prefix="capsule_bestiary_field_"))
      ## The battle data's file.
      self.battle = make_field_game(self.game)

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.game, ignore_errors=True)

   def test_rename_follows_and_removal_is_refused(self) -> None:
      """!The entry's species follows in the rename's undo step and is saved with the battle data; removing a
      species the bestiary names is refused.
      @return None
      """
      p = BattleProject.open(self.battle)
      self.assertIn("bestiary.json: entry duskowl", references(p.battle, "species", "Duskowl"))
      with p.battle.edit("Rename species"):
         rename_entry(p.battle, "species", "Duskowl", "Nightowl")
      follower = p.follower(self.game / "data" / "bestiary.json", bs.SCHEMA)
      self.assertEqual(next(e for e in follower.data["entries"] if e["key"] == "duskowl")["species"], "Nightowl")
      self.assertTrue(p.dirty)
      p.battle.undo()
      self.assertEqual(next(e for e in follower.data["entries"] if e["key"] == "duskowl")["species"], "Duskowl")
      p.battle.redo()
      p.save_all()
      saved = json.loads((self.game / "data" / "bestiary.json").read_text(encoding="utf-8"))
      self.assertEqual(next(e for e in saved["entries"] if e["key"] == "duskowl")["species"], "Nightowl")
      # (the world's encounter tables do not follow species renames: the habitat's compile reports them)
      self.assertEqual(bs.species_uses(saved, "bestiary.json", "Duskowl"), [])
      with self.assertRaisesRegex(DocumentError, "still used by"):
         with p.battle.edit("Remove species"):
            remove_entry(p.battle, "species", "Nightowl")


class MoveRenameTests(unittest.TestCase):
   """!D-52: a move rename in the battle data follows into the game's bestiary research tasks (the map sample)."""

   def setUp(self) -> None:
      """!The map sample with the Starter inside one game folder, its bestiary given a task counting a move.
      @return None
      """
      ## The game folder.
      self.game = Path(tempfile.mkdtemp(prefix="capsule_bestiary_moves_"))
      ## The battle data's file.
      self.battle = make_field_game(self.game)
      path = self.game / "data" / "bestiary.json"
      data = json.loads(path.read_text(encoding="utf-8"))
      data["parameters"].append({"name": "bolts", "kind": "number", "bits": 8, "storage": "save"})
      data["functions"].append({"name": "research", "kind": "research", "tasks": [
         {"name": "bolts", "event": "move_used", "move": "Arc Bolt", "counter": "bolts", "steps": [1], "points": 1}],
         "levels": [1]})
      path.write_text(json.dumps(data), encoding="utf-8")

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.game, ignore_errors=True)

   def test_rename_follows_and_removal_is_refused(self) -> None:
      """!The task's move follows in the rename's undo step; removing the move is refused while a task counts it.
      @return None
      """
      p = BattleProject.open(self.battle)
      self.assertIn("bestiary.json: research task bolts", references(p.battle, "moves", "Arc Bolt"))
      with p.battle.edit("Rename move"):
         rename_entry(p.battle, "moves", "Arc Bolt", "Arc Lance")
      follower = p.follower(self.game / "data" / "bestiary.json", bs.SCHEMA)
      self.assertEqual(follower.data["functions"][-1]["tasks"][0]["move"], "Arc Lance")
      p.battle.undo()
      self.assertEqual(follower.data["functions"][-1]["tasks"][0]["move"], "Arc Bolt")
      p.battle.redo()
      p.save_all()
      saved = json.loads((self.game / "data" / "bestiary.json").read_text(encoding="utf-8"))
      self.assertEqual(saved["functions"][-1]["tasks"][0]["move"], "Arc Lance")
      self.assertEqual(bs.move_uses(saved, "bestiary.json", "Arc Bolt"), [])
      with self.assertRaisesRegex(DocumentError, "still used by"):
         with p.battle.edit("Remove move"):
            remove_entry(p.battle, "moves", "Arc Lance")


class CommandTests(BestiaryGame):
   """!`capsule-studio bestiary PROJECT ...`."""

   def test_show_and_check(self) -> None:
      """!show prints the outline and every habitat; check says the bestiary compiles.
      @return None
      """
      status, out = self.run_cli("bestiary", self.project, "show")
      self.assertEqual(status, 0, out)
      self.assertIn("dex valley: 5 entries", out)
      self.assertIn("param sizes: list", out)
      self.assertIn("duskowl: meadow (walk: common; requires night), cave (walk: uncommon; requires night)", out)
      self.assertIn("glimmet: ridge (added)", out)
      self.assertIn("starmote: hidden", out)
      status, out = self.run_cli("bestiary", self.game, "check")   # the game folder works too
      self.assertEqual((status, out.strip()), (0, "ok: the bestiary compiles"))

   def test_every_action(self) -> None:
      """!entry / dex / param / value / area / habitat / function, saved after each; a refused change exits 1.
      @return None
      """
      steps = [("entry", "add", "mossle", "--species", "Sproutle", "--at", "2"),
               ("entry", "move", "mossle", "up"),
               ("entry", "set", "mossle", "--key", "moss"),
               ("entry", "set", "moss", "--species", "-"),
               ("dex", "add", "moss", "--entries", "moss,duskowl"),
               ("dex", "set", "moss", "duskowl,moss"),
               ("dex", "rename", "moss", "mossy"),
               ("dex", "move", "mossy", "up"),
               ("param", "add", "weight", "number", "--bits", "12", "--default", "5"),
               ("param", "rename", "weight", "mass"),
               ("param", "set", "mass", "--bits", "-", "--max", "900"),
               ("param", "move", "mass", "up"),
               ("value", "duskowl", "mass", "800"),
               ("value", "duskowl", "marks", "glows,flies"),
               ("value", "duskowl", "sizes", "--json", "[1, 2]"),
               ("area", "add", "lake", "--maps", "pond"),
               ("area", "maps", "lake", "--add", "house", "--remove", "pond"),
               ("area", "rename", "lake", "loch"),
               ("habitat", "duskowl", "--add", "loch", "--remove", "cave"),
               ("habitat", "starmote", "--hidden", "off"),
               ("function", "rename", "habitat", "range"),
               ("entry", "remove", "moss"),
               ("dex", "remove", "mossy"),
               ("area", "remove", "loch")]
      for step in steps:
         status, out = self.run_cli("bestiary", self.project, *step)
         self.assertEqual(status, 0, f"{step}: {out}")
      d = self.saved()
      self.assertEqual(d["values"]["duskowl"]["mass"], 800)
      self.assertEqual(d["values"]["duskowl"]["marks"], ["glows", "flies"])
      self.assertEqual(d["values"]["duskowl"]["sizes"], [1, 2])
      self.assertEqual(d["values"]["duskowl"]["range"], {"remove": ["cave"]})   # the removed area left the override
      self.assertNotIn("range", d["values"].get("starmote", {}))
      self.assertEqual(next(p for p in d["parameters"] if p["name"] == "mass"),
                       {"name": "mass", "kind": "number", "default": 5, "max": 900})
      self.assertEqual([x["name"] for x in d["dexes"]], ["national", "valley"])
      self.assertNotIn("moss", [e["key"] for e in d["entries"]])
      status, out = self.run_cli("bestiary", self.project, "value", "duskowl", "mass")
      self.assertEqual(out.strip(), "duskowl mass: 800")
      status, out = self.run_cli("bestiary", self.project, "value", "duskowl", "mass", "5000")
      self.assertEqual(status, 1)
      self.assertIn("expected an integer 0 to 900", out)
      self.assertEqual(self.saved()["values"]["duskowl"]["mass"], 800)
      status, out = self.run_cli("bestiary", self.project, "habitat", "duskowl")
      self.assertIn("override: add -; remove cave; hidden off", out)
      self.assertIn("habitat: meadow (walk: common 100%; requires night)", out)
      status, out = self.run_cli("bestiary", self.project, "param", "set", "mass", "--kind", "text")
      self.assertEqual(status, 1, out)
      status, out = self.run_cli("bestiary", self.project, "param", "set", "mass", "--kind", "text",
                                 "--clear-values")
      self.assertEqual(status, 0, out)
      self.assertIn("value(s) removed", out)

   def test_tiers_and_reveal(self) -> None:
      """!habitat-tiers and reveal: every action, refusals with the compiler's message.
      @return None
      """
      run = lambda *a: self.run_cli("bestiary", self.project, *a)   # noqa: E731
      status, out = run("habitat-tiers", "list")
      self.assertEqual(status, 0, out)
      self.assertIn("2. uncommon: from 40%", out)
      self.assertIn("duskowl: meadow common, cave uncommon", out)
      self.assertIn("glimmet: ridge (added)", out)
      status, out = run("habitat", "duskowl")
      self.assertIn("cave (walk: uncommon 50%; requires night)", out)
      status, out = run("habitat-tiers", "add", "mythic", "1%")
      self.assertEqual(status, 1)
      self.assertIn("min must be below", out)
      self.assertEqual(run("habitat-tiers", "set", "rare", "--min", "5%")[0], 0)
      self.assertEqual(run("habitat-tiers", "add", "mythic", "0")[0], 0)
      self.assertEqual(run("habitat-tiers", "set", "mythic", "--name", "legend")[0], 0)
      status, out = run("habitat-tiers", "move", "common", "down")
      self.assertEqual(status, 1, out)
      self.assertEqual(run("habitat-tiers", "remove", "legend")[0], 0)
      self.assertEqual([t["name"] for t in self.saved()["functions"][0]["tiers"]], ["common", "uncommon", "rare"])
      status, out = run("show")
      self.assertIn("tiers: common 60%, uncommon 40%, rare 5%", out)
      self.assertIn("reveal 3: sizes when caught, met>=2", out)
      status, out = run("reveal", "list")
      self.assertIn("2. height, marks, rival, home, held when caught", out)
      self.assertIn("4. color when research_level>=1", out)
      status, out = run("reveal", "preview", "seen")
      self.assertIn("shown: category, met, defeated, habitat, research", out)
      self.assertIn("held", out.split("hidden:")[1])   # the held items function, once caught
      status, out = run("reveal", "preview", "caught", "--counter", "met=2")
      self.assertIn("hidden: -", out)
      status, out = run("reveal", "add", "color", "seen, met>=1", "--at", "1")
      self.assertEqual((status, out.strip()), (0, "rule 1"))
      self.assertEqual(self.saved()["functions"][1]["rules"][0], {"params": ["color"],
                                                                   "when": ["seen", {"param": "met", "at_least": 1}]})
      self.assertEqual(run("reveal", "set", "1", "--params", "color,marks", "--when", "caught")[0], 0)
      self.assertEqual(run("reveal", "move", "1", "down")[1].strip(), "rule 2")
      status, out = run("reveal", "set", "2", "--when", "height>=1")
      self.assertEqual(status, 1)
      self.assertIn("save number parameter", out)
      status, out = run("reveal", "add", "color", "heard")
      self.assertEqual(status, 1)
      self.assertEqual(run("reveal", "remove", "2")[0], 0)
      self.assertEqual(len(self.saved()["functions"][1]["rules"]), 4)
      self.assertEqual(run("habitat-tiers", "clear")[1].strip(), "3 tier(s) removed")
      self.assertEqual(run("function", "remove", "reveal")[0], 0)
      self.assertIn("no reveal function", run("reveal", "list")[1])
      self.assertEqual(run("function", "add", "reveal", "--kind", "reveal")[0], 0)
      self.assertIn("no rules: every parameter shows", run("reveal", "list")[1])

   def test_research(self) -> None:
      """!D-52: research: every action, the preview, refusals with the compiler's message; reveal preview --entry.
      @return None
      """
      run = lambda *a: self.run_cli("bestiary", self.project, *a)   # noqa: E731
      status, out = run("research", "list")
      self.assertEqual(status, 0, out)
      self.assertIn("1. sightings: seen raises met; steps 1, 2, 5; points 10", out)
      self.assertIn("levels: 20, 40, 60", out)
      status, out = run("research", "preview", "tidepup", "--counter", "met=2", "--counter", "defeated=1")
      self.assertEqual(status, 0, out)
      self.assertIn("sightings: met 2, steps 2/3, 20 points", out)
      self.assertIn("tidepup: 30 points, level 1 of 3", out)
      self.assertEqual(run("param", "add", "bolts", "number", "--bits", "8", "--storage", "save")[0], 0)
      status, out = run("research", "add", "arcs", "move_used", "bolts", "1,3", "5,15", "--move", "Arc Bolt",
                        "--entries", "voltmink", "--at", "1")
      self.assertEqual((status, out.strip()), (0, "task 1"))
      self.assertEqual(self.saved()["functions"][3]["tasks"][0],
                       {"name": "arcs", "event": "move_used", "counter": "bolts", "steps": [1, 3], "points": [5, 15],
                        "move": "Arc Bolt", "entries": ["voltmink"]})
      status, out = run("research", "set", "arcs", "--steps", "3,1")
      self.assertEqual(status, 1)
      self.assertIn("steps must rise", out)
      self.assertEqual(run("research", "set", "arcs", "--name", "bolts", "--move", "-", "--entries", "-",
                           "--points", "7")[0], 0)
      self.assertEqual(self.saved()["functions"][3]["tasks"][0],
                       {"name": "bolts", "event": "move_used", "counter": "bolts", "steps": [1, 3], "points": 7})
      self.assertEqual(run("research", "move", "bolts", "down")[1].strip(), "task 2")
      status, out = run("research", "levels", "30,10")
      self.assertEqual(status, 1)
      self.assertIn("levels must rise", out)
      self.assertEqual(run("research", "levels", "5,10")[0], 0)
      self.assertEqual(self.saved()["functions"][3]["levels"], [5, 10])
      self.assertEqual(run("research", "remove", "bolts")[0], 0)
      self.assertIn("research task sightings:", run("show")[1])
      status, out = run("reveal", "preview", "unseen", "--counter", "met=1", "--entry", "tidepup")
      self.assertIn("color", out.split("hidden:")[0])   # 10 points: level 1 of the new levels
      status, out = run("research", "preview", "nobody")
      self.assertEqual(status, 1)
      self.assertIn("no entry 'nobody'", out)

   def test_lists(self) -> None:
      """!The list actions print what the page shows.
      @return None
      """
      _s, out = self.run_cli("bestiary", self.project, "entry", "list")
      self.assertIn("   3 duskowl: Duskowl  [category Dusk Owl; height 9;", out)
      _s, out = self.run_cli("bestiary", self.project, "dex", "list")
      self.assertIn("valley: tidepup, sproutle, duskowl, clodbun, glimmet", out)
      _s, out = self.run_cli("bestiary", self.project, "param", "list")
      self.assertIn('color: choice (choices ["green", "brown", "blue", "yellow", "white"])', out)
      self.assertIn('met: number (bits 16, storage "save")', out)
      _s, out = self.run_cli("bestiary", self.project, "area", "list")
      self.assertIn("meadow: meadow_east, meadow_west", out)
      _s, out = self.run_cli("bestiary", self.project, "function", "list")
      self.assertEqual(out.strip(), "habitat: habitat\nreveal: reveal\nheld: held_items\nresearch: research")
      _s, out = self.run_cli("bestiary", self.project, "area", "maps", "meadow")
      self.assertEqual(out.strip(), "meadow: meadow_east, meadow_west")

   def test_new_and_fill(self) -> None:
      """!new names a bestiary in project.json; fill adds what the battle data adds later.
      @return None
      """
      game = self.root / "sandbox_map"
      pj = game / "reference" / "project.json"
      data = json.loads(pj.read_text(encoding="utf-8"))
      del data["bestiary"]
      pj.write_text(json.dumps(data), encoding="utf-8")
      (game / "data" / "bestiary.json").unlink()
      status, out = self.run_cli("bestiary", pj, "new", "--file", "data/dex.json", "--no-fill")
      self.assertEqual(status, 0, out)
      self.assertEqual(json.loads(pj.read_text(encoding="utf-8"))["bestiary"], "data/dex.json")
      status, out = self.run_cli("bestiary", pj, "entry", "fill")
      self.assertTrue(out.startswith("added: glimmet, clodbun, tidepup, breezle"), out)   # the battle data's order
      status, out = self.run_cli("bestiary", pj, "new")
      self.assertEqual(status, 1)
      self.assertIn("names a bestiary already", out)

   def test_no_bestiary(self) -> None:
      """!A project without one says how to make one.
      @return None
      """
      pj = self.root / "sandbox_map" / "reference" / "project.json"
      data = json.loads(pj.read_text(encoding="utf-8"))
      del data["bestiary"]
      pj.write_text(json.dumps(data), encoding="utf-8")
      status, out = self.run_cli("bestiary", pj, "show")
      self.assertEqual(status, 1)
      self.assertIn("names no bestiary", out)
      status, out = self.run_cli("project", "files", pj)
      self.assertIn("bestiary: (none)", out)


class PluginTests(BestiaryGame):
   """!Plugin API 3: the Bestiary page's tabs, importers and validators; the sample plugin."""

   def sample_registry(self) -> registry.Registry:
      """!A registry with the sample plugin.
      @return Registry
      """
      reg = registry.Registry()
      self.assertEqual(loader.load_folders(reg, [SAMPLE_PLUGIN]), ["example.bestiary_sample"], reg.errors)
      return reg

   def test_api(self) -> None:
      """!The plugin API is 4 (and still loads 1).
      @return None
      """
      self.assertEqual((registry.MIN_API, registry.API), (1, 4))

   def test_sample_registers(self) -> None:
      """!The sample's importer, validator, tab and command.
      @return None
      """
      reg = self.sample_registry()
      self.assertEqual([i.id for i in reg.bestiary_importers()], ["example.bestiary_sample/csv_values"])
      self.assertIs(reg.bestiary_importer("csv_values"), reg.bestiary_importers()[0])
      self.assertIsNone(reg.bestiary_importer("nothing"))
      self.assertEqual([(t.tab_id, t.title) for t in reg.bestiary_tabs()], [("summary", "Summary")])
      self.assertEqual([c.name for c in reg.commands()], ["summary"])
      b = self.open()
      bs.set_entry(b, "duskowl", clear_species=True)
      found = b.diagnostics(reg)
      self.assertEqual([(d.level, d.plugin) for d in found], [("info", "example.bestiary_sample")])
      self.assertIn("duskowl has no species", found[0].message)

   def test_importer_is_one_refusable_step(self) -> None:
      """!run_importer(): one undo step; a result that stops compiling is refused and rolled back.
      @return None
      """
      reg = self.sample_registry()
      good = self.game / "values.csv"
      good.write_text("key,species,height,marks\nduskowl,,11,glows+flies\nmossle,Sproutle,3,\n", encoding="utf-8")
      b = self.open()
      self.assertEqual(bs.run_importer(b, reg, "csv_values", good), ["values.csv: 1 entries added, 3 values set"])
      self.assertEqual((b.value("duskowl", "height"), b.value("mossle", "height")), (11, 3))
      self.assertEqual(b.doc.undo_label(), "Entry values from CSV...")
      b.doc.undo()
      self.assertNotIn("mossle", b.entry_keys())
      bad = self.game / "bad.csv"
      bad.write_text("key,height\nduskowl,4000\n", encoding="utf-8")
      with self.assertRaisesRegex(DocumentError, "expected an integer 0 to 1023"):
         bs.run_importer(b, reg, "csv_values", bad)
      self.assertEqual(b.value("duskowl", "height"), 9)
      with self.assertRaisesRegex(DocumentError, "no bestiary importer 'other'"):
         bs.run_importer(b, reg, "other", good)

   def test_commands_load_the_projects_plugins(self) -> None:
      """!`bestiary PROJECT import` and `check` load the plugins the project lists; the sample's own command.
      @return None
      """
      shutil.copytree(SAMPLE_PLUGIN, self.game / "plugins" / "bestiary_sample")
      data = json.loads(self.project.read_text(encoding="utf-8"))
      data["plugins"] = ["plugins/bestiary_sample"]
      self.project.write_text(json.dumps(data), encoding="utf-8")
      csv = self.game / "values.csv"
      csv.write_text("key,species,category\nmossle,,Moss\n", encoding="utf-8")
      status, out = self.run_cli("bestiary", self.project, "import", "--list")
      self.assertIn("example.bestiary_sample/csv_values: Entry values from CSV...", out)
      status, out = self.run_cli("bestiary", self.project, "import", "csv_values", csv)
      self.assertEqual(status, 0, out)
      self.assertEqual(self.saved()["values"]["mossle"], {"category": "Moss"})
      status, out = self.run_cli("bestiary", self.project, "check")
      self.assertEqual(status, 0, out)
      self.assertIn("info: entry mossle has no species (it is in no habitat) [example.bestiary_sample]", out)
      status, out = self.run_cli("--project", self.project, "example.bestiary_sample", "summary", self.project)
      self.assertEqual(status, 0, out)
      self.assertIn("meadow: 4 entries", out)
      self.assertIn("hidden: 1 entries", out)

   def test_registration_errors(self) -> None:
      """!A tab id twice, an importer that is no BestiaryImporter, an importer id twice: the plugin is refused.
      @return None
      """
      root = Path(tempfile.mkdtemp(prefix="capsule_bestiary_plugins_"))
      self.addCleanup(shutil.rmtree, root, True)

      def plugin(pid: str, body: str) -> Path:
         """!Writes a plugin.
         @param pid   its id
         @param body  register()'s body
         @return its folder
         """
         folder = root / pid
         (folder / "ext").mkdir(parents=True)
         (folder / "plugin.json").write_text(json.dumps({
            "schema": "capsule.plugin/1", "id": pid, "version": "2026.12.26.0600", "api": registry.API,
            "extension": {"module": "ext.extension"}}), encoding="utf-8")
         (folder / "ext" / "__init__.py").write_text("", encoding="utf-8")
         (folder / "ext" / "extension.py").write_text(
            "from capsule_studio.plugins.registry import BestiaryImporter\n"
            "class Imp(BestiaryImporter):\n   id = 'imp'\n"
            "def register(ctx):\n" + "".join(f"   {line}\n" for line in body.splitlines()), encoding="utf-8")
         return folder

      reg = registry.Registry()
      loaded = loader.load_folders(reg, [
         plugin("acme.tabs", "ctx.add_bestiary_tab('t', 'T', lambda page: None)\n"
                             "ctx.add_bestiary_tab('t', 'T', lambda page: None)"),
         plugin("acme.old", "ctx.plugin.api = 3\nctx.add_bestiary_tab('t', 'T', lambda page: None)"),
         plugin("acme.notimp", "ctx.add_bestiary_importer(object())"),
         plugin("acme.twice", "ctx.add_bestiary_importer(Imp())\nctx.add_bestiary_importer(Imp())"),
         plugin("acme.good", "ctx.add_bestiary_importer(Imp())\nctx.add_bestiary_validator(lambda b: 1 / 0)")])
      self.assertEqual(loaded, ["acme.good"])
      messages = " ".join(msg for _w, msg in reg.errors)
      for needle in ("bestiary tab id 't' is taken", "bestiary tabs need plugin API 4",
                      "subclass registry.BestiaryImporter",
                     "'acme.twice/imp' is registered already"):
         self.assertIn(needle, messages)
      found = reg.validate_bestiary(self.open())
      self.assertEqual([(d.level, d.plugin) for d in found], [("error", "acme.good")])
      self.assertIn("bestiary validator failed", found[0].message)


class ReferenceLocatorTests(unittest.TestCase):
   """!core.templates.reference_candidates(): CAPSULE_REFERENCE, then the PocketProject copy matching the work copy
   the toolkit is in, then the editable copy, then the read-only one."""

   def setUp(self) -> None:
      """!A made-up workspace folder.
      @return None
      """
      ## The workspace folder.
      self.ws = Path(tempfile.mkdtemp(prefix="capsule_workspace_"))

   def tearDown(self) -> None:
      """!Removes it.
      @return None
      """
      shutil.rmtree(self.ws, ignore_errors=True)

   def rules(self, copy: str) -> Path:
      """!A PocketProject copy with a rules/templates folder.
      @param copy  the copy's folder name
      @return its rules folder
      """
      folder = self.ws / copy / templates.REFERENCE_RULES
      (folder / templates.REFERENCE_TEMPLATES).mkdir(parents=True)
      return folder

   def test_matching_copy_first(self) -> None:
      """!A toolkit in CapsuleCreatures-work2 finds CapsuleCreatures_PocketProject-work2 first, then the usual order.
      @return None
      """
      work2 = self.ws / "CapsuleCreatures-work2" / "toolkit"
      work = self.ws / "CapsuleCreatures-work" / "toolkit"
      reference = self.ws / "CapsuleCreatures" / "toolkit"
      clone = self.ws / "CapsuleCreatures_Toolkit-work2"
      self.assertEqual(templates.workspace_copy(work2), (self.ws, "-work2"))
      self.assertEqual(templates.workspace_copy(clone), (self.ws, "-work2"))
      self.assertEqual(templates.workspace_copy(reference), (self.ws, ""))
      ref = self.rules("CapsuleCreatures_PocketProject")
      edit = self.rules("CapsuleCreatures_PocketProject-work")
      env = {k: v for k, v in os.environ.items() if k != templates.REFERENCE_ENV}
      with mock.patch.dict(os.environ, env, clear=True):
         self.assertEqual([p.name for p in templates.reference_candidates(work2)], ["rules"] * 3)
         self.assertEqual([p.parent.name for p in templates.reference_candidates(work2)],
                          ["CapsuleCreatures_PocketProject-work2", "CapsuleCreatures_PocketProject-work",
                           "CapsuleCreatures_PocketProject"])
         self.assertEqual(templates.reference_root(work2), edit.resolve())   # no -work2 copy yet
         second = self.rules("CapsuleCreatures_PocketProject-work2")
         self.assertEqual(templates.reference_root(work2), second.resolve())
         self.assertEqual(templates.reference_root(work), edit.resolve())
         self.assertEqual(templates.reference_root(reference), edit.resolve())   # the usual order
         shutil.rmtree(edit.parent)
         self.assertEqual(templates.reference_root(reference), ref.resolve())
      own = self.ws / "elsewhere"
      (own / templates.REFERENCE_TEMPLATES).mkdir(parents=True)
      with mock.patch.dict(os.environ, {templates.REFERENCE_ENV: str(own)}):
         self.assertEqual(templates.reference_root(work2), own.resolve())   # the variable comes first


if __name__ == "__main__":
   unittest.main()
