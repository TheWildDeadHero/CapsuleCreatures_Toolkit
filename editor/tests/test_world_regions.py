#!/usr/bin/env python3
"""!The worlds tree in the studio's core and command line (no Qt; core.world_regions, cli/region_cmds.py), on copies
of the engine's map sandbox (its world has one world of two regions) and bestiary sandbox (its areas under the tree):
the tree's reading and edits (levels added, renamed, removed only when empty, maps moved), rules set and cleared with
each level's own and inherited values, every map's resolved values and their sources from the engine, a new map
filed into a subregion, one map compiled as resolved, the tree built from map groups, the map list's nodes, the
Bestiary's habitat by level, and every `regions` command.
"""
from __future__ import annotations

import contextlib
import io
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.cli.main import main as cli  # noqa: E402
from capsule_studio.core import bestiary as bs  # noqa: E402
from capsule_studio.core import world_regions as wr  # noqa: E402
from capsule_studio.core.world import Project  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## Exit status of a command that worked.
OK = 0


def run(*args: str) -> tuple[int, str, str]:
   """!Runs a command line.
   @param args  the words after capsule-studio
   @return (status, stdout, stderr)
   """
   out, err = io.StringIO(), io.StringIO()
   with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
      try:
         status = cli(list(args))
      except SystemExit as e:
         status = e.code
   return status or OK, out.getvalue(), err.getvalue()


class RegionsTests(unittest.TestCase):
   """!The tree, its rules, the commands."""

   def setUp(self) -> None:
      """!Copies the two sandboxes.
      @return None
      """
      ## Temporary root.
      self.tmp = Path(tempfile.mkdtemp(prefix="capsule_regions_"))
      apps = copy_engine_apps(self.tmp, ["sandbox_map", "sandbox_bestiary"], ("data", "reference"))
      ## The map sandbox's world.
      self.world = apps / "sandbox_map" / "data" / "world.json"
      ## The bestiary sandbox's project.
      self.bestiary_project = apps / "sandbox_bestiary" / "reference" / "project.json"

   def tearDown(self) -> None:
      """!Removes the copies.
      @return None
      """
      shutil.rmtree(self.tmp, ignore_errors=True)

   def test_reading(self) -> None:
      """!Levels, parents, a map's chain and the map list's nodes."""
      p = Project.open(self.world)
      d = p.world.data
      self.assertTrue(wr.has_tree(d))
      self.assertEqual([lv.get("name") for lv, _ in wr.levels(d, "region")], ["surface", "underground"])
      self.assertEqual(wr.parent_of(d, "subregion", "echo_cave").get("name"), "underground")
      self.assertEqual(wr.chain(d, "hut"), ("sandbox", "surface", "hut"))
      self.assertEqual(wr.subregion_of(d, "nowhere"), None)
      tree = wr.map_tree(d, p.map_names())
      self.assertEqual(tree[0][:2], ("world", "sandbox"))
      self.assertEqual([r[1] for r in tree[0][2]], ["surface", "underground"])
      self.assertEqual(tree[0][2][1][2], [("subregion", "echo_cave", [("map", "cave")])])

   def test_edits(self) -> None:
      """!Add, rename, move a map, remove an emptied level; the refusals keep every map in one subregion."""
      p = Project.open(self.world)
      with p.world.edit("Add"):
         wr.add_level(p.world, "subregion", "grotto", "underground")
      with self.assertRaises(ValueError):
         wr.add_level(p.world, "subregion", "grotto", "underground")   # taken
      with self.assertRaises(ValueError):
         wr.add_level(p.world, "region", "9th", "sandbox")             # not a name
      with self.assertRaises(ValueError):
         wr.add_level(p.world, "subregion", "x", "moon")                # no such region
      with p.world.edit("Move"):
         wr.move_map(p.world, "cave", "grotto")
      self.assertEqual(wr.subregion_of(p.world.data, "cave"), "grotto")
      with self.assertRaises(ValueError):
         wr.remove_level(p.world, "region", "underground")             # it holds the cave
      with p.world.edit("Remove"):
         wr.remove_level(p.world, "subregion", "echo_cave")
         wr.rename_level(p.world, "subregion", "grotto", "deep_cave")
      self.assertIsNone(p.validate())
      self.assertEqual(wr.chain(p.world.data, "cave"), ("sandbox", "underground", "deep_cave"))

   def test_rules(self) -> None:
      """!A level's own and inherited rules; set and clear; a map's resolved values from the engine."""
      p = Project.open(self.world)
      rows = {key: (value, src) for _g, key, value, src in wr.level_rows(p.world.data, "subregion", "echo_cave")}
      self.assertEqual(rows["darkness"], (3, "region 'underground'"))
      self.assertEqual(rows["tags"], (["dark"], "region 'underground'"))
      self.assertEqual(rows["can_run"], (None, ""))
      with p.world.edit("Set"):
         wr.set_rule(p.world, "subregion", "echo_cave", "darkness", 1)
         wr.set_rule(p.world, "world", "sandbox", "tags", ["dark"])
      rows = {key: (value, src) for _g, key, value, src in wr.level_rows(p.world.data, "subregion", "echo_cave")}
      self.assertEqual(rows["darkness"], (1, "here"))
      self.assertEqual(rows["tags"][0], ["dark"])
      resolved = {key: (value, src) for _g, key, value, src in wr.map_rows(p, "cave")}
      self.assertEqual(resolved["darkness"], (3, "map"))   # the cave's own wins
      with p.world.edit("Hut"):
         wr.set_rule(p.world, "subregion", "hut", "location", "park")
      resolved = {key: (value, src) for _g, key, value, src in wr.map_rows(p, "hut")}
      self.assertEqual(resolved["location"], ("park", "subregion 'hut'"))
      self.assertEqual(resolved["escape_point"], (False, "subregion 'hut'"))
      with p.world.edit("Clear"):
         wr.set_rule(p.world, "subregion", "echo_cave", "darkness", None)
      self.assertNotIn("rules", wr.find(p.world.data, "subregion", "echo_cave"))
      with self.assertRaises(ValueError):
         wr.set_rule(p.world, "region", "surface", "music", "town")   # no such rule

   def test_renames_follow(self) -> None:
      """!A renamed map tag or location follows into the levels' rules; a removal names the levels using it."""
      from capsule_studio.core import locations, map_field
      p = Project.open(self.world)
      map_field.rename_name(p, map_field.TAGS_KEY, "dark", "gloom")
      self.assertEqual(wr.rule_of(wr.find(p.world.data, "region", "underground"), "tags"), ["gloom"])
      with self.assertRaises(Exception) as e:
         map_field.remove_name(p, map_field.TAGS_KEY, "gloom")
      self.assertIn("region 'underground' tags", str(e.exception))
      locations.rename_location(p, "cave", "grotto")
      self.assertEqual(wr.rule_of(wr.find(p.world.data, "region", "underground"), "location"), "grotto")
      with self.assertRaises(Exception):
         locations.remove_location(p, "grotto")
      self.assertIsNone(p.validate())

   def test_new_map_and_resolved_compile(self) -> None:
      """!A new map goes into the start map's subregion; one map compiles with its levels' values."""
      p = Project.open(self.world)
      p.add_map("annex")
      self.assertEqual(wr.subregion_of(p.world.data, "annex"), wr.subregion_of(p.world.data, "showcase"))
      p.add_map("pit", subregion="echo_cave")
      self.assertEqual(wr.subregion_of(p.world.data, "pit"), "echo_cave")
      self.assertIsNone(p.validate())
      compiled, error = p.compiled_map("cave")
      self.assertIsNone(error)
      self.assertEqual(compiled["darkness"], 3)   # the underground region's

   def test_from_map_groups(self) -> None:
      """!A world without a tree: the tree from its map groups (a region per top-level group, the rest in other)."""
      p = Project.open(self.world)
      with p.world.edit("No tree"):
         del p.world.data["worlds"]
         p.world.data["map_groups"] = [{"name": "Outside", "maps": ["meadow"],
                                        "groups": [{"name": "Park area", "maps": ["showcase"]}]}]
      with p.world.edit("Convert"):
         wr.from_map_groups(p.world)
      d = p.world.data
      self.assertEqual(wr.chain(d, "meadow"), ("sandbox_map", "Outside", "Outside"))
      self.assertEqual(wr.chain(d, "showcase")[2], "Park_area")
      self.assertEqual(wr.chain(d, "cave")[1:], ("other", "other"))
      self.assertIn("map_groups", d)
      with self.assertRaises(ValueError):
         wr.from_map_groups(p.world)   # it has a tree now

   def test_habitat_by_level(self) -> None:
      """!The Bestiary's habitat rolled up by level, and each area's place."""
      b = bs.Bestiary.open(self.bestiary_project)
      levels = {(kind, name): (lives, areas) for kind, name, lives, areas in b.habitat_levels("duskowl")}
      self.assertTrue(levels[("region", "highlands")][0])
      self.assertEqual(levels[("subregion", "caves")][1], ["cave"])
      self.assertEqual(levels[("region", "lowlands")][1], ["meadow", "pond"])   # its own and its subregions'
      self.assertEqual(levels[("subregion", "east_meadow")][1], [])   # the meadow spans two subregions
      self.assertEqual(b.area_places()["meadow"], "region 'lowlands'")

   def test_labels_and_repeated_names(self) -> None:
      """!Levels' labels; a repeat within a kind refused until the world's advanced configuration allows it; the
      switch off drops the setting (and the emptied block)."""
      p = Project.open(self.world)
      with p.world.edit("Labels"):
         wr.set_label(p.world, "region", "surface", "The Surface")
         wr.set_label(p.world, "region", "underground", "The Surface")
      self.assertEqual(wr.label_of(wr.find(p.world.data, "region", "surface")), "The Surface")
      error = p.validate()
      self.assertIn("region 'underground' shows the same name 'The Surface' as region 'surface'", error or "")
      with p.world.edit("Allow"):
         wr.set_duplicates_allowed(p.world, True)
      self.assertTrue(wr.duplicates_allowed(p.world.data))
      self.assertIsNone(p.validate())
      with p.world.edit("Disallow"):
         wr.set_duplicates_allowed(p.world, False)
         wr.set_label(p.world, "region", "underground", "  ")   # blank: no label
      self.assertNotIn(wr.ADVANCED_KEY, p.world.data)
      self.assertNotIn(wr.LABEL_KEY, wr.find(p.world.data, "region", "underground"))
      self.assertIsNone(p.validate())

   def test_map_advanced_rules(self) -> None:
      """!A map's own flight menu scope, transition and fade rules (advanced configuration): set, resolved as the
      map's, checked by the engine, cleared; other rules are not set here."""
      p = Project.open(self.world)
      self.assertEqual(wr.advanced_map_rules(), ["flight_menu", "transition", "fade_rules"])
      cave = p.map("cave")
      with cave.edit("Own scope"):
         wr.set_map_rule(cave, "flight_menu", "subregion")
         wr.set_map_rule(cave, "transition", "white")
      self.assertEqual(wr.map_rule_of(cave.data, "flight_menu"), "subregion")
      resolved = {key: (value, src) for _g, key, value, src in wr.map_rows(p, "cave")}
      self.assertEqual(resolved["flight_menu"], ("subregion", "map"))
      self.assertEqual(resolved["transition"], ("white", "map"))
      self.assertIsNone(p.validate())
      with cave.edit("Bad"):
         wr.set_map_rule(cave, "transition", "spin")
      self.assertIn("map 'cave' transition", p.validate() or "")
      with cave.edit("Clear"):
         wr.set_map_rule(cave, "transition", None)
      self.assertIsNone(p.validate())
      with self.assertRaises(ValueError):
         wr.set_map_rule(cave, "darkness", 1)   # a map's ordinary rules are set on its own tabs

   def test_map_kind_rename_follows_own_fades(self) -> None:
      """!A renamed map kind follows into a map's own fade rules; a removal names the map using it."""
      from capsule_studio.core import map_field
      p = Project.open(self.world)
      map_field.add_name(p, map_field.MAP_KINDS_KEY, "town")
      cave = p.map("cave")
      with cave.edit("Own fade"):
         wr.set_map_rule(cave, "fade_rules", [{"to": "town", "out": "white"}])
      self.assertIsNone(p.validate())
      self.assertIn("cave fade rules", map_field.map_kind_users(p, "town"))
      map_field.rename_name(p, map_field.MAP_KINDS_KEY, "town", "village")
      self.assertEqual(wr.map_rule_of(p.map("cave").data, "fade_rules"), [{"to": "village", "out": "white"}])
      self.assertIsNone(p.validate())

   def test_advanced_commands(self) -> None:
      """!`regions label`, `regions advanced` and `regions map-set` / `map-clear`."""
      w = str(self.world)
      self.assertEqual(run("regions", "label", w, "region", "surface", "Up Top")[0], OK)
      self.assertNotEqual(run("regions", "label", w, "region", "underground", "Up Top")[0], OK)   # a repeat
      status, out, _ = run("regions", "advanced", w, "--duplicate-display-names", "on")
      self.assertEqual(status, OK)
      self.assertIn("duplicate_display_names: on", out)
      self.assertEqual(run("regions", "label", w, "region", "underground", "Up Top")[0], OK)
      status, out, _ = run("regions", "show", w)
      self.assertIn("region surface ('Up Top')", out)
      self.assertEqual(run("regions", "label", w, "region", "underground")[0], OK)   # cleared
      self.assertIn("duplicate_display_names: on", run("regions", "advanced", w)[1])
      self.assertEqual(run("regions", "advanced", w, "--duplicate-display-names", "off")[0], OK)
      self.assertEqual(run("regions", "map-set", w, "cave", "flight_menu", "region")[0], OK)
      status, out, _ = run("regions", "explain", w, "cave")
      self.assertIn('field.flight_menu = "region"   (map)', out)
      self.assertNotEqual(run("regions", "map-set", w, "cave", "flight_menu", "galaxy")[0], OK)
      self.assertNotEqual(run("regions", "map-set", w, "cave", "darkness", "1")[0], OK)       # not advanced
      self.assertNotEqual(run("regions", "map-set", w, "nowhere", "flight_menu", "all")[0], OK)
      self.assertEqual(run("regions", "map-clear", w, "cave", "flight_menu")[0], OK)
      cave = json.loads(Project.open(self.world).map_path("cave").read_text(encoding="utf-8"))
      self.assertNotIn("flight_menu", cave)

   def test_commands(self) -> None:
      """!Every `regions` command."""
      w = str(self.world)
      status, out, _ = run("regions", "show", w)
      self.assertEqual(status, OK)
      self.assertIn("subregion echo_cave", out)
      status, out, _ = run("regions", "explain", w, "cave")
      self.assertEqual(status, OK)
      self.assertIn("field.darkness = 3   (map)", out)
      self.assertIn('field.tags = ["dark"]   (region \'underground\')', out)
      status, out, _ = run("regions", "rules", w, "region", "underground")
      self.assertIn('field.tags = ["dark"]   (here)', out)
      self.assertEqual(run("regions", "add", w, "subregion", "grotto", "--in", "underground")[0], OK)
      self.assertEqual(run("regions", "move", w, "cave", "grotto")[0], OK)
      self.assertEqual(run("regions", "remove", w, "subregion", "echo_cave")[0], OK)
      self.assertEqual(run("regions", "rename", w, "subregion", "grotto", "deep")[0], OK)
      self.assertEqual(run("regions", "set", w, "subregion", "deep", "kind", "cave")[0] != OK, True)   # no kinds
      self.assertEqual(run("regions", "set", w, "subregion", "deep", "darkness", "2")[0], OK)
      self.assertEqual(run("regions", "set", w, "region", "surface", "flight_menu", "region")[0], OK)
      data = json.loads(self.world.read_text(encoding="utf-8"))
      self.assertEqual(wr.find(data, "subregion", "deep")["rules"], {"field": {"darkness": 2}})
      self.assertEqual(run("regions", "clear", w, "subregion", "deep", "darkness")[0], OK)
      self.assertNotEqual(run("regions", "remove", w, "region", "underground")[0], OK)   # it holds the cave
      self.assertNotEqual(run("regions", "add", w, "region", "x")[0], OK)                # no --in
      self.assertNotEqual(run("regions", "from-groups", w)[0], OK)                       # a tree already


if __name__ == "__main__":
   unittest.main()
