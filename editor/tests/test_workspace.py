#!/usr/bin/env python3
"""!Tests for the open game's shared documents (capsule_studio.core.workspace): one Document per file whichever page
or plugin opens it, holders and release, unsaved files nobody holds, and the loaders that open through a workspace
(the world's Project, BattleProject, the project manifest). No Qt needed.
"""
from __future__ import annotations

import gc
import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from capsule_studio.core import project as project_core  # noqa: E402
from capsule_studio.core.battle import BATTLE_SCHEMA, BattleProject  # noqa: E402
from capsule_studio.core.document import DocumentError  # noqa: E402
from capsule_studio.core.workspace import Holder, Workspace  # noqa: E402
from capsule_studio.core.world import Project  # noqa: E402
from sample_data import copy_engine_apps  # noqa: E402

## The project manifest's schema.
PROJECT_SCHEMA = project_core.SCHEMA


class WorkspaceTests(unittest.TestCase):
   """!A copy of the map sandbox game (its world and the Starter's battle data)."""

   def setUp(self) -> None:
      """!Copies the game.
      @return None
      """
      ## Temporary root.
      self.root = copy_engine_apps(Path(tempfile.mkdtemp(prefix="capsule_workspace_")), ["sandbox_map"],
                                   ("data", "reference"))
      ## The project manifest.
      self.project = self.root / "sandbox_map" / "reference" / "project.json"
      ## The world.
      self.world = self.root / "sandbox_map" / "data" / "world.json"
      ## The battle data the project names.
      self.battle = project_core.game_files(project_core.open_project(self.project))["battle"]

   def tearDown(self) -> None:
      """!Removes the copy.
      @return None
      """
      shutil.rmtree(self.root.parent, ignore_errors=True)

   def test_one_document_per_file(self) -> None:
      """!Opening a file twice gives one Document; another schema is refused; adopt() keeps the open one.
      @return None
      """
      ws = Workspace(self.project)
      a, b = Holder(), Holder()
      first = ws.open(self.project, PROJECT_SCHEMA, a)
      self.assertIs(ws.open(self.project.parent / ".." / "reference" / "project.json", PROJECT_SCHEMA, b), first)
      self.assertIs(ws.find(self.project), first)
      with self.assertRaises(DocumentError):
         ws.open(self.project, BATTLE_SCHEMA, a)
      other = project_core.open_project(self.project)
      self.assertIs(ws.adopt(other, b), first)

   def test_release_and_orphans(self) -> None:
      """!A file leaves when its last holder lets go, unless it has unsaved changes: then it is an orphan until
      save_dirty() writes it; a holder that is gone holds nothing.
      @return None
      """
      ws = Workspace(self.project)
      a, b = Holder(), Holder()
      doc = ws.open(self.project, PROJECT_SCHEMA, a)
      ws.open(self.project, PROJECT_SCHEMA, b)
      ws.release(a)
      self.assertIs(ws.find(self.project), doc)   # b still holds it
      with doc.edit("Rename"):
         doc.data["name"] = "Renamed"
      ws.release(b)
      self.assertEqual(ws.orphans(), [doc])
      self.assertEqual(ws.save_dirty(), [doc.path])
      self.assertIsNone(ws.find(self.project))
      self.assertEqual(json.loads(self.project.read_text(encoding="utf-8"))["name"], "Renamed")
      # A holder that is gone (a page closed) holds nothing.
      gone = Holder()
      ws.open(self.project, PROJECT_SCHEMA, gone)
      del gone
      gc.collect()
      ws.open(self.world, "capsule.world/1", Holder())   # any open() drops what nobody holds
      self.assertIsNone(ws.find(self.project))
      # release(keep=) keeps what the holder still shows.
      page = Holder()
      kept = ws.open(self.project, PROJECT_SCHEMA, page)
      ws.release(page, keep=[kept])
      self.assertIs(ws.find(self.project), kept)

   def test_pages_share_the_game_files(self) -> None:
      """!The world's Project, the battle data and the project manifest open through one workspace: the World page's
      battle.json (a plugin's, the Bestiary tab's) is the Battle page's.
      @return None
      """
      ws = Workspace(self.project)
      world = Project.open(self.world, ws)
      self.assertIs(ws.find(self.world), world.world)
      from_world = world.document(self.battle, BATTLE_SCHEMA)
      battle = BattleProject.open(self.battle, ws)
      self.assertIs(battle.battle, from_world)
      self.assertIs(ws.find(battle.structure.path), battle.structure)
      page = Holder()
      self.assertIs(project_core.open_project(self.project, ws, page), ws.find(self.project))
      # An edit made through one shows in the other, as one unsaved change.
      with from_world.edit("Rename the battle"):
         from_world.data["id"] = "renamed"
      self.assertTrue(battle.dirty)
      self.assertEqual(ws.orphans(), [])   # both still hold it: each page asks about it
      # A world made outside the workspace (New world) shares what it opened once share() runs.
      plain = Project.open(self.world)
      plain.share(ws)
      self.assertIs(plain.world, world.world)
      # Without a workspace, the loaders open their own Documents (a standalone tool).
      self.assertIsNot(BattleProject.open(self.battle).battle, from_world)


if __name__ == "__main__":
   unittest.main()
