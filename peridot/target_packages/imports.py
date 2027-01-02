"""!Importing target packages: each one is checked, then copied into a folder of the person's own, where every editor
finds it. Nothing of a package runs here.

A package comes as its folder, as the target.json in it, or as a .zip file with one package. An imported package with
the id of a built-in one takes its place as long as its version is newer, so a target can change without a new editor.
"""
from __future__ import annotations

import os
import shutil
import stat
import sys
import tempfile
import zipfile
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass
from pathlib import Path, PurePosixPath
from typing import TypeVar

from . import library, manifest
from .manifest import PackageError, TargetPackage

## The variable that names another folder for imported packages.
FOLDER_ENV = "CAPSULE_TARGETS"
## Where that folder is usually, below the person's data folder.
OWN_FOLDER = Path("CapsuleCreatures") / "targets"
## By sys.platform's start: the variable with the person's data folder, and its usual place in the home folder.
DATA_FOLDERS = (("win32", "LOCALAPPDATA", "AppData/Local"), ("darwin", "", "Library/Application Support"),
                ("haiku", "", "config/settings"), ("", "XDG_DATA_HOME", ".local/share"))
## The suffix of a packed package.
ZIP_SUFFIX = ".zip"
## The most a packed package may hold once unpacked, in bytes: room for an emulator, but not for a whole disk.
LARGEST = 2 * 1024**3
## The start of the names of folders a package is unpacked in; such folders are no packages.
STAGE_PREFIX = ".importing-"
## Folders of a package's author that are not part of it.
LEFT_OUT = (".git", "__pycache__")
## What a check of a package gives.
Checked = TypeVar("Checked")
## Bits to shift a zip entry's attributes by for its Unix mode.
MODE_SHIFT = 16
## The part of a mode that says who may do what.
PERMISSIONS = 0o777


class AlreadyThere(PackageError):
   """!The id is taken by another package, which the person may replace."""

   def __init__(self, old: TargetPackage, new: TargetPackage) -> None:
      """!Names both.
      @param old  the package that is there
      @param new  the one to import
      """
      super().__init__(f"{old.name} ({old.target_id}) is there already, version {old.data['version']}; "
                       f"the one to import is version {new.data['version']}")


@dataclass(frozen=True)
class Imported:
   """!The imported packages of this computer."""
   ## Their folders, each after those it needs.
   folders: tuple[Path, ...]
   ## Why others can't be used: a message each.
   problems: tuple[str, ...]


def user_folder(environment: Mapping[str, str] | None = None) -> Path:
   """!The person's folder of imported packages, the same for every editor.
   @param environment  environment variables, or None for this process's
   @return the folder, which may not exist yet
   """
   environment = os.environ if environment is None else environment
   if environment.get(FOLDER_ENV):
      return Path(environment[FOLDER_ENV])
   variable, usual = next((v, u) for start, v, u in DATA_FOLDERS if sys.platform.startswith(start))
   return Path(environment.get(variable) or Path.home() / usual) / OWN_FOLDER


def present(folder: Path) -> list[Path]:
   """!The packages in a folder of imported ones. One that was put there by hand counts too.
   @param folder  the folder
   @return package folders by name
   """
   if not folder.is_dir():
      return []
   return sorted(f for f in folder.iterdir()
                 if not f.name.startswith(".") and (f / manifest.MANIFEST_NAME).is_file())


def usable(folders: Sequence[Path], built_in: Path = library.BUILT_IN) -> Imported:
   """!Sorts out the packages that do not fit, so that one of them never stops an editor.
   @param folders   package folders
   @param built_in  the folder of built-in packages
   @return those that fit, and what is wrong with the others
   """
   good: list[Path] = []
   left = list(folders)
   while True:
      problems: dict[Path, str] = {}
      for folder in left:
         try:
            library.Library(built_in, imported=[*good, folder])
            good.append(folder)
         except PackageError as e:
            problems[folder] = str(e)
      # One may have needed another that came after it, so those left are tried again while any was taken.
      if len(problems) == len(left):
         return Imported(tuple(good), tuple(problems.values()))
      left = list(problems)


def _unpack(source: Path, into: Path) -> Path:
   """!Unpacks a zip file with one package.
   @param source  the file
   @param into    an empty folder
   @return the package's folder in it
   @throws PackageError when it is no such file
   """
   with zipfile.ZipFile(source) as packed:
      entries = packed.infolist()
      for entry in entries:
         path, mode = PurePosixPath(entry.filename.replace("\\", "/")), entry.external_attr >> MODE_SHIFT
         if path.is_absolute() or ".." in path.parts or ":" in entry.filename or stat.S_ISLNK(mode):
            raise PackageError(f"{source}: {entry.filename} would leave the package's folder")
      if sum(entry.file_size for entry in entries) > LARGEST:
         raise PackageError(f"{source}: holds more than {LARGEST} bytes")
      for entry in entries:
         written, mode = Path(packed.extract(entry, into)), entry.external_attr >> MODE_SHIFT & PERMISSIONS
         if mode and written.is_file():
            written.chmod(mode | stat.S_IRUSR | stat.S_IWUSR)   # an emulator has to stay a program
   found = [f.parent for f in (into / manifest.MANIFEST_NAME, *sorted(into.glob(f"*/{manifest.MANIFEST_NAME}")))
            if f.is_file()]
   if len(found) != 1:
      raise PackageError(f"{source}: has to hold one package, a folder with a {manifest.MANIFEST_NAME}")
   return found[0]


def _copy(source: Path, folder: Path, stage: Path) -> Path:
   """!Puts a package's files into the folder they are checked in.
   @param source  the package's folder, its target.json or a zip file
   @param folder  the folder of imported packages
   @param stage   an empty folder
   @return the copy
   @throws PackageError when there is no package
   """
   copy = stage / "package"
   if source.suffix.lower() == ZIP_SUFFIX and source.is_file():
      copy.mkdir()
      return _unpack(source, copy)
   source = (source.parent if source.name == manifest.MANIFEST_NAME else source).resolve()
   if not (source / manifest.MANIFEST_NAME).is_file():
      raise PackageError(f"{source} is no target package (it has no {manifest.MANIFEST_NAME})")
   if folder.resolve().is_relative_to(source):
      raise PackageError(f"{source} holds the folder of imported packages itself")
   return Path(shutil.copytree(source, copy, ignore=shutil.ignore_patterns(*LEFT_OUT)))


def _named(check: Callable[[], Checked], copy: Path, source: Path) -> Checked:
   """!Checks a package's copy; an error names the file the person knows instead.
   @param check   the check
   @param copy    the copy
   @param source  what the person gave
   @return what the check returns
   @throws PackageError when the package does not fit
   """
   try:
      return check()
   except PackageError as e:
      raise PackageError(str(e).replace(str(copy), str(source))) from None


def _ids(folder: Path) -> dict[str, TargetPackage]:
   """!The imported packages whose manifests can be read.
   @param folder  the folder of imported packages
   @return packages by id
   """
   found = {}
   for path in present(folder):
      try:
         package = manifest.read(path)
      except PackageError:
         continue
      found[package.target_id] = package
   return found


def add(source: Path, folder: Path, replace: bool = False, built_in: Path = library.BUILT_IN) -> TargetPackage:
   """!Imports a package.
   @param source    its folder, its target.json or a zip file
   @param folder    the folder of imported packages (made when it isn't there)
   @param replace   True to take the place of a package with the same id
   @param built_in  the folder of built-in packages
   @return the package, as it is written
   @throws AlreadyThere for an id that is taken, PackageError for a package that does not fit
   """
   try:
      folder.mkdir(parents=True, exist_ok=True)
      with tempfile.TemporaryDirectory(prefix=STAGE_PREFIX, dir=folder) as stage:
         copy = _copy(source, folder, Path(stage))
         package = _named(lambda: manifest.read(copy), copy, source)
         target_id, there = package.target_id, _ids(folder)
         own = library.Library(built_in).packages.get(target_id)
         if own is not None and not library.newer(package, own):
            raise PackageError(f"the built-in {own.name} ({target_id}) is as new or newer: version "
                               f"{own.data['version']}, the one to import is version {package.data['version']}")
         others = [p.folder for i, p in there.items() if i != target_id]
         together = [*usable(others, built_in).folders, copy]
         _named(lambda: library.Library(built_in, imported=together), copy, source)
         old = there.get(target_id, own)
         if old is not None and not replace:
            raise AlreadyThere(old, package)
         place = there[target_id].folder if target_id in there else folder / target_id
         before = Path(stage) / "before"
         if place.exists():
            place.rename(before)
         try:
            copy.rename(place)
         except OSError:
            if before.exists():
               before.rename(place)
            raise
         return manifest.read(place)
   except (OSError, zipfile.BadZipFile, RuntimeError) as e:   # RuntimeError: a zip file with a password
      raise PackageError(f"cannot import {source}: {e}") from None


def remove(target_id: str, folder: Path) -> Path:
   """!Removes an imported package; a built-in one it replaced is used again.
   @param target_id  its id
   @param folder     the folder of imported packages
   @return the folder that is gone
   @throws PackageError when no imported package has the id
   """
   package = _ids(folder).get(target_id)
   if package is None:
      raise PackageError(f"no imported target {target_id!r} (imported: {', '.join(_ids(folder)) or 'none'})")
   try:
      shutil.rmtree(package.folder)
   except OSError as e:
      raise PackageError(f"cannot remove {package.folder}: {e}") from None
   return package.folder
