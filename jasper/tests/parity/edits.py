"""!Runs random edits on the Python side as Jasper's EditRunner runs them."""
from __future__ import annotations

import copy
from collections.abc import Callable
from typing import Any

## An edit: its name, then its arguments.
Edit = list[Any]


def run(doc: Any, edits: list[Edit], calls: dict[str, Callable[..., Any]]) -> list[Any]:
   """!Runs edits of a document one after another.
   @param doc    the Python editor's Document
   @param edits  the edits
   @param calls  per name what makes the edit
   @return per edit its result or {"refused": why}
   """
   from capsule_studio.core.document import DocumentError
   outcome: list[Any] = []
   for name, *given in edits:
      try:
         with doc.edit("edit"):
            result = calls[name](*copy.deepcopy(given))
         outcome.append(result)
      except (ValueError, DocumentError) as e:
         outcome.append({"refused": str(e)})
   return outcome
