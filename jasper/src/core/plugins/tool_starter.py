"""!Starts one of the Python editor's tools with the Python that runs this, where its packages come from the system.

On Haiku there are no PySide6 wheels to install into an environment of the toolkit's own (toolkit/env.py); the package
pyside6 of HaikuPorts takes their place. ProjectJasper hands this text to the interpreter with:

    python3 -c TEXT TOOLKIT_FOLDER TOOL [ARGS...]
"""
from __future__ import annotations

import importlib.util
import os
import runpy
import sys
from pathlib import Path

## The group of packages with windows, in the launcher's table of tools.
WINDOWS = "ui"


def main(folder: Path, tool: str, arguments: list[str]) -> None:
   """!Runs the tool in this process.
   @param folder     the toolkit's folder
   @param tool       the tool, such as "plugin-panel"
   @param arguments  what it is given
   @return None
   """
   editor = str(folder / "editor")
   sys.path[:0] = [editor, str(folder / "toolkit")]

   # Programs the tool starts itself need the editor too.
   os.environ["PYTHONPATH"] = os.pathsep.join(filter(None, (editor, os.environ.get("PYTHONPATH"))))

   import env

   module, groups = env.TOOLS[tool]

   if WINDOWS in groups and importlib.util.find_spec("PySide6") is None:
      version = f"{sys.version_info.major}.{sys.version_info.minor}"
      sys.exit(f"The Python editor's windows need PySide6: install the package pyside6_python{version} "
               "with HaikuDepot or pkgman.")

   sys.argv = [tool, *arguments]
   runpy.run_module(module, run_name="__main__", alter_sys=True)


toolkit_folder, tool_name, *tool_arguments = sys.argv[1:]
main(Path(toolkit_folder), tool_name, tool_arguments)
