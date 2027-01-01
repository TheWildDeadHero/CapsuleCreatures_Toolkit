"""!Registers the sample's panel and its commands (plugin API 4)."""
from __future__ import annotations

import argparse
from typing import TYPE_CHECKING

from capsule_studio.core import project as project_core
from capsule_studio.core.document import Document, DocumentError
from capsule_studio.plugins.registry import BATTLE_EDITOR

from . import opponents
from .panel import OpponentsPanel

if TYPE_CHECKING:
   from capsule_studio.plugins.registry import ExtensionContext


def _open(project: str) -> Document:
   """!A game's battle manifest.
   @param project  its reference/project.json
   @return Document
   @throws DocumentError when the game has none
   """
   path = project_core.game_files(Document.open(project, project_core.SCHEMA)).get("battle")
   if path is None:
      raise DocumentError("this game has no battle data")
   return Document.open(path, opponents.BATTLE_SCHEMA, keep_layout=True)


def _list(args: argparse.Namespace) -> int:
   """!`capsule-studio example.opponents_sample list PROJECT`: the panel's table.
   @param args  parsed arguments
   @return exit status
   """
   for o in opponents.opponents(_open(args.project).data):
      print(f"{o.name}: {len(o.members)} creatures, highest level {o.highest_level()}, reward {o.reward}, "
            f"{'can' if o.escape else 'cannot'} run away")
   return 0


def _raise(args: argparse.Namespace) -> int:
   """!`capsule-studio example.opponents_sample raise PROJECT PERCENT`: the panel's button.
   @param args  parsed arguments
   @return exit status
   """
   if args.percent <= 0:
      raise DocumentError("the percentage is a whole number above 0")
   doc = _open(args.project)
   with doc.edit("Raise rewards"):
      changed = opponents.raise_rewards(doc.data, args.percent)
   doc.save()
   print(f"{changed} rewards raised by {args.percent} %")
   return 0


def _raise_arguments(parser: argparse.ArgumentParser) -> None:
   """!Adds the arguments of `raise`.
   @param parser  the command's parser
   @return None
   """
   parser.add_argument("project", help="the game's reference/project.json")
   parser.add_argument("percent", type=int, help="by how many percent")


def register(ctx: ExtensionContext) -> None:
   """!Adds the panel and the commands.
   @param ctx  ExtensionContext
   @return None
   """
   ctx.add_native_panel("opponents", "Opponents", OpponentsPanel, hosts=(BATTLE_EDITOR,))
   ctx.add_command("list", "every opponent (the Opponents panel's table)",
                   lambda q: q.add_argument("project", help="the game's reference/project.json"), _list)
   ctx.add_command("raise", "raise every opponent's reward", _raise_arguments, _raise)
