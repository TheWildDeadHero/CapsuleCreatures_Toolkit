#!/usr/bin/env python3
"""!Puts a Python of its own beside a native editor, with the Python code and the engine the editor reads, so its users
install no Python.

    python3 complete_editor.py TARGET FOLDER [--python-only] [--downloads FOLDER]

TARGET is windows-x64 (ProjectJade), windows-x86 (ProjectAgate), windows-arm64 or macos-universal (ProjectTurquoise).
FOLDER holds the editor's program; for a Mac application it is Contents/Resources. It gets:

- python/   Python without what an editor never uses (UNUSED), and the licences of the libraries in it
- toolkit/  the Python editor's code, which runs plugins
- engine/   the engine, from ../engine or the folder in CAPSULE_ENGINE

--python-only leaves out the last two. Downloads are kept in build/python (or --downloads) and checked by their hash.
The Mac's two builds become one for both processor types, which needs `lipo`, and `codesign` on a Mac.

On Linux the editors' Flatpaks bring Python already (flatpak/README.md).
"""
from __future__ import annotations

import argparse
import hashlib
import io
import shutil
import subprocess
import sys
import tarfile
import tempfile
import urllib.request
import zipfile
from collections.abc import Sequence
from dataclasses import dataclass
from pathlib import Path

import build_bundle

## The Python every editor gets: the newest one the engine's and the toolkit's own checks run on.
VERSION = "3.14.11"
## The same without its last number, as its folders have it.
SERIES = VERSION.rpartition(".")[0]
## The release of python-build-standalone that has it.
MAC_RELEASE = "20261215"
## python.org's own builds for Windows, as NuGet packages.
WINDOWS_URL = "https://api.nuget.org/v3-flatcontainer/{name}/{version}/{name}.{version}.nupkg"
## Builds for the Mac that run from any folder.
MAC_URL = ("https://github.com/astral-sh/python-build-standalone/releases/download/{release}/"
           "cpython-{version}%2B{release}-{name}-apple-darwin-install_only_stripped.tar.gz")
## The folder beside the editor.
PYTHON_FOLDER = "python"
## Where the licences of the libraries inside Python go, and where they are kept.
LICENCES_FOLDER = "licenses"
LICENCES = build_bundle.HERE / "notices" / "python"
## The toolkit's folders the editors use: the Python editor, its starters and the build targets it reads.
TOOLKIT_FOLDERS = (build_bundle.EDITOR_SOURCES, "toolkit", build_bundle.TARGET_PACKAGES)
## The Python editor's code beside an editor, and every folder that is compiled for a faster start, where it is there.
EDITOR_CODE = "toolkit/editor"
COMPILED = (EDITOR_CODE, "toolkit/peridot", "engine/tools")
## How a compiled file is used: without a look at its source, whose date changes as the editor is copied.
CACHE_MODE = "unchecked-hash"
## The first bytes of a program or library for one processor of a Mac.
MAC_PROGRAM = b"\xcf\xfa\xed\xfe"
## What a start of the finished Python tries: the modules with libraries of their own, an environment of its own for the
## Python editor's windows, and the code that runs plugins, where it is there.
CHECK = """
import ctypes, decimal, ensurepip, hashlib, lzma, multiprocessing, sqlite3, ssl, sys, venv, zlib, zoneinfo

sys.dont_write_bytecode = True
if len(sys.argv) > 1:
   sys.path.insert(0, sys.argv[1])
   import capsule_studio.core.targets, capsule_studio.plugins.loader, capsule_studio.plugins.native_remote
print(sys.version.split()[0])
"""
## Seconds a download may pause.
PATIENCE = 60
## What an editor never uses, as patterns below python/: windows of Tk, IDLE and its turtle, Python's own tests, files
## for compiling C code, and pip (a new environment gets its own from ensurepip).
UNUSED = {
   "windows": ("include", "libs", "DLLs/_tkinter.pyd", "DLLs/tcl*", "DLLs/tk*", "DLLs/libtommath.dll", "DLLs/_test*",
               "DLLs/_ctypes_test.pyd", "DLLs/xxlimited*", "Lib/tkinter", "Lib/idlelib", "Lib/turtledemo",
               "Lib/turtle.py", "Lib/test", "Lib/site-packages/pip*", "tcl"),
   # The Mac's python3 has all of libpython in itself; the library is for other programs.
   "macos": ("include", "share", "bin/idle*", "bin/pip*", "bin/pydoc*", "bin/python*-config", "lib/libpython*",
             "lib/itcl*", "lib/tcl*", "lib/thread*", "lib/tk*", "lib/libtcl*", "lib/*.tbd*", "lib/pkgconfig",
             "lib/python*/config-*", "lib/python*/tkinter", "lib/python*/idlelib", "lib/python*/turtledemo",
             "lib/python*/turtle.py", "lib/python*/test", "lib/python*/site-packages/pip*",
             "lib/python*/lib-dynload/_tkinter*", "lib/python*/lib-dynload/_xxtestfuzz*",
             "lib/python*/lib-dynload/xxsubtype*"),
}


@dataclass(frozen=True)
class Download:
   """!One build of Python."""

   ## Where it is.
   url: str
   ## The SHA-256 of its archive.
   sha256: str
   ## The folder in the archive that becomes python/.
   root: str


@dataclass(frozen=True)
class Target:
   """!A kind of computer an editor runs on."""

   ## Its system, which says what is left out (UNUSED).
   system: str
   ## The Python program, below python/.
   program: str
   ## Python's own library, below python/.
   library: str
   ## Its builds: one, or one for each processor type that are then joined.
   builds: tuple[Download, ...]


def windows(name: str, sha256: str) -> Target:
   """!A Windows computer.
   @param name    the NuGet package with its Python
   @param sha256  the package's hash
   @return Target
   """
   return Target("windows", "python.exe", "Lib",
                 (Download(WINDOWS_URL.format(name=name, version=VERSION), sha256, "tools"),))


def mac_build(name: str, sha256: str) -> Download:
   """!The build for one processor type of the Mac.
   @param name    the processor type
   @param sha256  the archive's hash
   @return Download
   """
   return Download(MAC_URL.format(name=name, version=VERSION, release=MAC_RELEASE), sha256, "python")


## The targets by their word on the command line.
TARGETS = {
   "windows-x64": windows("python", "8a4fa1ea5416120d30b6488ac4757cd0ccca3f132e3b7da22d696ccad30090ae"),
   "windows-x86": windows("pythonx86", "048a63373fbc7e4f8602b2bbeb22ccabf1319720fd9bd470812993db9b4df8e0"),
   "windows-arm64": windows("pythonarm64", "489926ee800e40f04a1f1193c781747cc6d19e226a97c7ad41f1fd1d247676f4"),
   "macos-universal": Target("macos", "bin/python3", f"lib/python{SERIES}", (
      mac_build("aarch64", "31560ea435133f1f81691492e56a84471e618ce242a835eb87e24c79c57c993c"),
      mac_build("x86_64", "9e108fdb39f20ebcd1e618c3ece8d34e9b98731429e5f81729c867e94604b191"))),
}


def fetch(build: Download, downloads: Path) -> bytes:
   """!An archive, from the folder of earlier downloads or from its address.
   @param build      what to fetch
   @param downloads  the folder
   @return its bytes, checked
   """
   kept = downloads / Path(build.url).name
   if kept.is_file():
      data = kept.read_bytes()
   else:
      build_bundle.say(f"downloading {build.url}")
      with urllib.request.urlopen(build.url, timeout=PATIENCE) as answer:
         data = answer.read()
   found = hashlib.sha256(data).hexdigest()
   if found != build.sha256:
      build_bundle.fail(f"{kept.name} has the hash {found}, not {build.sha256}")
   downloads.mkdir(parents=True, exist_ok=True)
   kept.write_bytes(data)
   return data


def unpack(data: bytes, build: Download, dest: Path) -> Path:
   """!Unpacks an archive.
   @param data   its bytes
   @param build  what it is
   @param dest   a new folder
   @return the folder in it that has Python
   """
   if build.url.endswith(".nupkg"):
      with zipfile.ZipFile(io.BytesIO(data)) as packed:
         packed.extractall(dest)
   else:
      with tarfile.open(fileobj=io.BytesIO(data)) as packed:
         # Python before 3.10.12 has no filters; the archive is the one whose hash is known there too.
         packed.extraction_filter = getattr(tarfile, "data_filter", None)
         packed.extractall(dest)
   return dest / build.root


def trim(folder: Path, system: str) -> None:
   """!Removes what an editor never uses.
   @param folder  the unpacked Python
   @param system  its system
   @return None
   """
   for pattern in UNUSED[system]:
      for path in sorted(folder.glob(pattern)):
         if path.is_dir() and not path.is_symlink():
            shutil.rmtree(path)
         else:
            path.unlink()


def mac_programs(folder: Path) -> list[Path]:
   """!The programs and libraries of a Mac's Python.
   @param folder  the unpacked Python
   @return their files, without the links to them
   """
   files = [path for path in sorted(folder.rglob("*")) if path.is_file() and not path.is_symlink()]
   found = []
   for path in files:
      with path.open("rb") as opened:
         if opened.read(len(MAC_PROGRAM)) == MAC_PROGRAM:
            found.append(path)
   return found


def join(first: Path, others: Sequence[Path]) -> None:
   """!Makes the programs of one Mac build run on the other builds' processors too, and signs them again.
   @param first   the unpacked build that is changed
   @param others  the other builds
   @return None
   """
   joiner = shutil.which("lipo") or shutil.which("llvm-lipo")
   if joiner is None:
      build_bundle.fail("lipo is needed to join the Mac's two builds of Python (Xcode's command line tools have it)")
   programs = mac_programs(first)
   for other in others:
      if [path.relative_to(first) for path in programs] != [path.relative_to(other) for path in mac_programs(other)]:
         build_bundle.fail("the Mac's builds of Python have different programs")
   for path in programs:
      parts = [str(folder / path.relative_to(first)) for folder in (first, *others)]
      joined = path.with_name(path.name + ".joined")
      subprocess.run([joiner, "-create", *parts, "-output", str(joined)], check=True)
      shutil.copymode(path, joined)
      joined.replace(path)
   if sys.platform == "darwin":
      # Joining breaks the signatures, and Apple processors run nothing unsigned.
      subprocess.run(["codesign", "--force", "--sign", "-", *map(str, programs)], check=True)


def put_python(target: Target, folder: Path, downloads: Path) -> Path:
   """!Puts Python beside an editor, in the place of an earlier one.
   @param target     the editor's computer
   @param folder     the editor's folder
   @param downloads  the folder of downloads
   @return Python's folder
   """
   dest = folder / PYTHON_FOLDER
   if dest.exists() and not (dest / LICENCES_FOLDER).is_dir():
      build_bundle.fail(f"{dest} is there already and was not made by this program")
   with tempfile.TemporaryDirectory(dir=folder) as work:
      unpacked = []
      for number, build in enumerate(target.builds):
         found = unpack(fetch(build, downloads), build, Path(work) / str(number))
         trim(found, target.system)
         unpacked.append(found)
      first, *others = unpacked
      if others:
         join(first, others)
      shutil.copytree(LICENCES, first / LICENCES_FOLDER)
      if dest.exists():
         shutil.rmtree(dest)
      shutil.move(first, dest)
   return dest


def put_code(folder: Path, engine: Path) -> None:
   """!Puts the toolkit's Python code and the engine beside an editor.
   @param folder  the editor's folder
   @param engine  the engine's checkout
   @return None
   """
   if not (engine / "tools").is_dir():
      build_bundle.fail(f"no engine at {engine}: name its folder in CAPSULE_ENGINE")
   files = [name for below in TOOLKIT_FOLDERS for name in build_bundle.tracked_files(build_bundle.TOOLKIT, below)]
   files += [path.name for path in build_bundle.root_files(
      build_bundle.TOOLKIT, build_bundle.LICENCE_PATTERNS + build_bundle.NOTICE_PATTERNS)]
   number = build_bundle.copy_files(build_bundle.TOOLKIT, files, folder / "toolkit")
   files = [name for name in build_bundle.tracked_files(engine)
            if name.split("/")[0] not in build_bundle.ENGINE_SKIPPED]
   number += build_bundle.copy_files(engine, files, folder / "engine")
   build_bundle.say(f"copied {number} files of the toolkit and the engine")


def compile_and_check(target: Target, folder: Path) -> bool:
   """!Compiles the Python code once, so that no start has to, and tries the result. The editor's own Python does it,
   where this computer runs that one.
   @param target  the editor's computer
   @param folder  the editor's folder
   @return whether it did
   """
   python = folder / PYTHON_FOLDER
   code = [python / target.library, *(folder / name for name in COMPILED if (folder / name).is_dir())]
   program = str(python / target.program)
   try:
      # A file for another version of Python may not compile; nothing that runs here needs it.
      subprocess.run([program, "-I", "-m", "compileall", "-q", "--invalidation-mode", CACHE_MODE, *map(str, code)],
                     check=False, stdout=subprocess.DEVNULL)
   except OSError:
      build_bundle.say("not compiled and not tried: this computer does not run that Python")
      return False
   editor = folder / EDITOR_CODE
   tried = subprocess.run([program, "-I", "-c", CHECK, *([str(editor)] if editor.is_dir() else [])],
                          capture_output=True, text=True, check=False)
   if tried.stdout.strip() != VERSION:
      build_bundle.fail(f"the finished Python does not work: {tried.stdout}{tried.stderr}")
   return True


def main(words: Sequence[str] | None = None) -> int:
   """!The command line.
   @param words  its words, or None for the program's own
   @return the exit status
   """
   parser = argparse.ArgumentParser(description="puts a Python beside a native editor")
   parser.add_argument("target", choices=sorted(TARGETS))
   parser.add_argument("folder", type=Path, help="the folder with the editor's program")
   parser.add_argument("--python-only", action="store_true", help="without the toolkit's code and the engine")
   parser.add_argument("--downloads", type=Path, default=build_bundle.TOOLKIT / "build" / "python",
                       help="where downloads are kept")
   options = parser.parse_args(words)
   folder = options.folder.resolve()
   if not folder.is_dir():
      build_bundle.fail(f"no folder {folder}")
   target = TARGETS[options.target]
   python = put_python(target, folder, options.downloads)
   if not options.python_only:
      put_code(folder, build_bundle.engine_dir())
   compile_and_check(target, folder)
   build_bundle.say(f"{python} has Python {VERSION} for {options.target}")
   return 0


if __name__ == "__main__":
   sys.exit(main())
