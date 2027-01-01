#!/usr/bin/env python3
"""!Tests of target packages (peridot/): the format, `extends`, a game's combined limits, and finding a toolchain and
an emulator. The built-in packages are compared with the targets built into the editor (core.game_build) and with the
engine's limits and presets."""
from __future__ import annotations

import contextlib
import copy
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from typing import Any
from unittest import mock

## Repository root.
ROOT = Path(__file__).resolve().parent.parent.parent
sys.path.insert(0, str(ROOT / "editor"))
sys.path.insert(0, str(ROOT / "peridot"))

import peridot  # noqa: E402
from capsule_studio.core import engine, game_build  # noqa: E402
from target_packages import hosts, library, limits, manifest  # noqa: E402

## A program's suffix on the computer the tests run on.
EXE = ".exe" if os.name == "nt" else ""
## What every test package says.
COMMON = {"schema": manifest.SCHEMA, "version": "2027.01.01.0000", "api": manifest.API}
## The built-in GBA package's manifest, without its README, for tests that change it.
GBA = {k: v for k, v in json.loads((library.BUILT_IN / "gba" / manifest.MANIFEST_NAME).read_text(
   encoding="utf-8")).items() if k != "docs"}
## A base, and a target for this computer that extends it.
DESKTOP = {**COMMON, "id": "desktop-sdl2", "name": "Desktop", "kind": "base", "platform": "desktop",
           "presets": {"debug": "desktop-debug", "release": "desktop-release"}, "run": {"kind": "native"},
           "input": "input.json", "limits": {"max_party_size": 8, "max_stats": 32, "canvas_min": [320, 200]}}
## What the GBA package misses on a computer with nothing installed.
TOOLS_OF_GBA = ["CMake 3.24 or newer", "devkitARM (set DEVKITPRO)", "libgba (set LIBGBA)", "gbafix (set DEVKITPRO)"]
## The target that extends it.
LINUX = {**COMMON, "id": "linux", "name": "Linux", "kind": "game", "extends": "desktop-sdl2", "hosts": ["linux"],
         "outputs": [{"kind": "program", "suffix": "", "run": True}], "limits": {"max_stats": 24}}


class TargetPackageTests(unittest.TestCase):
   """!Packages in a temporary folder."""

   def setUp(self) -> None:
      """!Makes the folder.
      @return None
      """
      ## Temporary root.
      self.root = Path(tempfile.mkdtemp(prefix="capsule_targets_")).resolve()
      ## The built-in packages.
      self.targets = self.root / "targets"
      self.targets.mkdir()

   def tearDown(self) -> None:
      """!Removes it.
      @return None
      """
      shutil.rmtree(self.root, ignore_errors=True)

   def write(self, data: dict[str, Any], folder: Path | None = None) -> Path:
      """!Writes a package.
      @param data    its manifest
      @param folder  its folder, or None for one among the built-in packages
      @return the folder
      """
      folder = folder or self.targets / data["id"]
      folder.mkdir(parents=True, exist_ok=True)
      (folder / manifest.MANIFEST_NAME).write_text(json.dumps(data), encoding="utf-8")
      return folder

   def program(self, path: Path) -> Path:
      """!Makes a program that does nothing.
      @param path  where
      @return the path
      """
      path.parent.mkdir(parents=True, exist_ok=True)
      path.write_text("#!/bin/sh\n", encoding="utf-8")
      path.chmod(0o755)
      return path

   def gba(self, change: dict[str, Any] | None = None) -> manifest.TargetPackage:
      """!The GBA package, its first emulator changed.
      @param change  keys over the first emulator's, or None
      @return the package
      """
      data = copy.deepcopy(GBA)
      data["run"]["emulators"][0].update(change or {})
      self.write(data)
      return library.Library(self.targets).game("gba")

   def refused(self, data: dict[str, Any], message: str) -> None:
      """!Expects a package to be refused.
      @param data     its manifest
      @param message  part of the message
      @return None
      """
      self.write(data)
      with self.assertRaises(manifest.PackageError) as caught:
         library.Library(self.targets)
      self.assertIn(message, str(caught.exception))

   # ---- the built-in packages, against the editor and the engine --------------------------------------------------

   def test_same_targets_as_the_editor(self) -> None:
      """!On each system the packages offer the editor's targets, with the same presets and result files."""
      known = library.Library()
      for system, host in (("linux", "linux"), ("darwin", "macos"), ("win32", "windows")):
         with mock.patch.object(sys, "platform", system):
            today = {host if t.target_id == "desktop" else t.target_id: t for t in game_build.targets()}
         self.assertEqual({p.target_id for p in known.games(host)}, set(today))
         for target_id, target in today.items():
            with self.subTest(system=system, target=target_id):
               data = known.game(target_id).data
               self.assertEqual(data["presets"], {"debug": target.debug_preset, "release": target.release_preset})
               suffixes = [target.output_suffix] + ([target.fallback_suffix] if target.fallback_suffix else [])
               self.assertEqual([o["suffix"] for o in data["outputs"] if o.get("run")], suffixes)
               self.assertEqual(data["run"]["kind"] == manifest.RUN_NATIVE, target.run_kind == game_build.RUN_NATIVE)

   def test_same_limits_and_presets_as_the_engine(self) -> None:
      """!Every package has its platform's limits in the engine, and presets that the engine has."""
      settings = engine.tool("build_settings")
      presets = json.loads((engine.root() / "CMakePresets.json").read_text(encoding="utf-8"))["configurePresets"]
      names = {p["name"] for p in presets}
      for package in library.Library().games():
         with self.subTest(package=package.target_id):
            limits_of_engine = settings.platform_limits(package.data["platform"])
            self.assertEqual({k: package.limits.get(k) for k in limits_of_engine}, limits_of_engine)
            self.assertLessEqual(set(package.data["presets"].values()), names)

   def test_new_games(self) -> None:
      """!A new game starts with the five targets of D-1 section 7."""
      found = {p.target_id for p in library.Library().games() if p.data.get("default_for_new_games")}
      self.assertEqual(found, {"gba", "dreamcast", "linux", "macos", "windows"})

   def test_dreamcast(self) -> None:
      """!KallistiOS is found by its environment script, and the emulators in the editor's order."""
      package = library.Library().game("dreamcast")
      script = self.program(self.root / "environ.sh")
      here = {"PATH": str(self.root), "KOS_ENVIRON": str(script)}
      self.assertNotIn("KallistiOS", " ".join(hosts.Host("linux", here).missing_tools(package)))
      for program in reversed(game_build.DC_PROGRAMS):
         self.program(self.root / f"{program}{EXE}")
         with self.subTest(program=program), mock.patch.dict(os.environ, {"PATH": str(self.root)}), \
                 mock.patch.object(game_build, "FLATPAK_APP_FOLDERS", ()):
            os.environ.pop("CAPSULE_DC_EMULATOR", None)
            self.assertEqual(hosts.Host().emulators(package)[0].command, game_build.dreamcast_emulator())

   # ---- the format ---------------------------------------------------------------------------------------------

   def test_shipped_files(self) -> None:
      """!The built-in packages and the template fit the format."""
      known = library.Library(external=[ROOT / "peridot" / "template"])
      self.assertTrue(known.game("my-handheld").external)

   def test_every_problem_is_named(self) -> None:
      """!One message lists all that is wrong, each with its place; notes are left out."""
      bad = {**GBA, "api": 2, "colour": "red", "x-note": "fine", "docs": "../outside.md"}
      del bad["version"]
      self.write(bad)
      with self.assertRaises(manifest.PackageError) as caught:
         library.Library(self.targets)
      text = str(caught.exception)
      for part in ("api: has to be 1", "colour: unknown key", "docs: leaves the package", "version: is missing"):
         self.assertIn(part, text)
      self.assertNotIn("x-note", text)

   def test_a_target_needs_a_way_to_run(self) -> None:
      """!A target that is no PC names an emulator, or says that there is none."""
      self.refused({**GBA, "run": {"kind": "emulator"}}, "names no emulator")
      self.refused({**GBA, "run": {"kind": "device"}}, "run.note: is missing")
      self.write({**GBA, "run": {"kind": "device", "note": "copy it to a flash cart"}})
      self.assertEqual(library.Library(self.targets).game("gba").emulators, [])

   def test_bundled_emulators_keep_their_licence(self) -> None:
      """!A bundled emulator needs its licence and source, and a download its checksum."""
      data = copy.deepcopy(GBA)
      data["run"]["emulators"][1]["bundled"] = {"linux-x86_64": {"program": "nocash", "url": "https://example.org/x"}}
      for part in (".license: is missing", ".source: is missing", ".sha256: is missing"):
         self.refused(data, part)

   # ---- extends, and a game's packages --------------------------------------------------------------------------

   def test_extends(self) -> None:
      """!Objects combine, a path stays in the package that wrote it, and a base is no target."""
      base = self.write(DESKTOP)
      (base / "input.json").write_text("{}", encoding="utf-8")
      self.write(LINUX)
      known = library.Library(self.targets)
      linux = known.game("linux")
      self.assertEqual(linux.limits, {"max_party_size": 8, "max_stats": 24, "canvas_min": [320, 200]})
      self.assertEqual(linux.data["input"], base / "input.json")
      self.assertEqual(linux.name, "Linux")
      self.assertEqual([p.target_id for p in known.games()], ["linux"])
      self.assertEqual(known.games("windows"), [])

   def test_broken_extends(self) -> None:
      """!A missing package and a circle are refused."""
      self.refused(LINUX, "extends desktop-sdl2, which is no package here")
      self.write(LINUX)
      self.refused({**DESKTOP, "extends": "linux"}, "input")
      (self.targets / "desktop-sdl2" / "input.json").write_text("{}", encoding="utf-8")
      self.refused({**DESKTOP, "extends": "linux"}, "circle")

   def test_packages_of_a_game(self) -> None:
      """!A game's packages load from the folders it lists, and can't replace a built-in one."""
      game = self.root / "game"
      (game / "reference").mkdir(parents=True)
      (game / "reference" / "project.json").write_text('{"target_packages": ["mine"]}', encoding="utf-8")
      self.write(GBA, game / "mine")
      listed = library.game_packages(game)
      self.assertTrue(library.Library(self.targets, listed).game("gba").external)
      self.write(GBA)
      with self.assertRaisesRegex(manifest.PackageError, "two packages are called gba"):
         library.Library(self.targets, listed)

   # ---- limits --------------------------------------------------------------------------------------------------

   def test_defaults_are_todays_gba_limits(self) -> None:
      """!The registry has every limit of the engine, at the GBA's value."""
      known = limits.registry()
      for key, value in engine.tool("build_settings").platform_limits("gba").items():
         self.assertEqual(known[key].default, value, key)

   def test_profile(self) -> None:
      """!The strictest value counts and names its targets; a limit left out counts as the default."""
      (self.write(DESKTOP) / "input.json").write_text("{}", encoding="utf-8")
      self.write(LINUX)
      self.write(GBA)
      profile = library.Library(self.targets).profile(["linux", "gba"])
      self.assertEqual((profile.values["max_party_size"], profile.sources["max_party_size"]), (6, ["gba"]))
      self.assertEqual((profile.values["max_stats"], profile.sources["max_stats"]), (10, ["gba"]))
      self.assertEqual(profile.values["canvas_min"], [240, 160])
      self.assertEqual((profile.values["link_port"], profile.sources["link_port"]), (False, ["linux"]))
      self.assertEqual(profile.sources["max_boxes"], ["linux", "gba"])

   def test_wrong_limits(self) -> None:
      """!An unknown limit and a value of another type are refused."""
      self.refused({**GBA, "limits": {"max_partysize": 6}}, "max_partysize: unknown limit")
      self.refused({**GBA, "limits": {"max_party_size": True}}, "has to be a number")

   # ---- this computer ------------------------------------------------------------------------------------------

   def test_toolchain(self) -> None:
      """!Missing parts are named with their hint; a variable's folder is used, and folders build on each other."""
      package = self.gba()
      kit = self.root / "kit"
      host = hosts.Host("linux", {"DEVKITPRO": str(kit), "PATH": str(self.root)})
      kit.mkdir()
      self.assertEqual(host.definitions(package), {"DEVKITPRO": kit.as_posix()})
      self.assertEqual(host.missing_tools(package), TOOLS_OF_GBA)
      for part in ("devkitARM/bin/arm-none-eabi-g++", "libgba/lib/libgba.a", "tools/bin/gbafix"):
         self.program(kit / part)
      self.assertEqual(host.missing_tools(package), TOOLS_OF_GBA[:1])
      self.program(self.root / f"cmake{EXE}")
      for version, missing in (((3, 24), []), ((3, 9), TOOLS_OF_GBA[:1]), ((), TOOLS_OF_GBA[:1])):
         with self.subTest(version=version), mock.patch.object(hosts, "_version", return_value=version):
            self.assertEqual(host.missing_tools(package), missing)

   def test_program_version(self) -> None:
      """!A program's version comes from its own answer."""
      self.assertEqual(hosts._version(sys.executable), sys.version_info[:2])

   def test_windows_path(self) -> None:
      """!MSYS2's folders join PATH unless gcc is on it already."""
      package = library.Library().game("windows")
      tools = self.root / "msys" / "ucrt64" / "bin"
      tools.mkdir(parents=True)
      environment = {"MSYS2_ROOT": str(self.root / "msys"), "PATH": str(self.root)}
      self.assertEqual(hosts.Host("windows", environment).build_path(package), f"{tools}{os.pathsep}{self.root}")
      self.program(self.root / f"gcc{EXE}")
      self.assertEqual(hosts.Host("windows", environment).build_path(package), str(self.root))

   def test_emulator_search_matches_the_editor(self) -> None:
      """!The GBA package finds the same emulator as core.game_build, for each place it can be in."""
      package = library.Library().game("gba")
      workspace = self.root / "workspace"
      bin_folder = self.root / "bin"
      self.program(bin_folder / f"wine{EXE}")
      cases = [(workspace / "no$gba" / "NO$GBA.EXE", {}), (workspace / "mgba" / "build" / "qt" / "mgba-qt", {}),
               (bin_folder / f"mgba{EXE}", {}), (bin_folder / f"mgba-qt{EXE}", {}),
               (None, {"CAPSULE_GBA_EMULATOR": "my-emulator --fast"})]
      # Each case is preferred to those before it, so the earlier programs stay.
      for path, extra in cases:
         if path is not None:
            self.program(path)
         environment = {"PATH": str(bin_folder), **extra}
         with self.subTest(path=path), mock.patch.dict(os.environ, environment), \
                 mock.patch.object(game_build, "_workspace", return_value=workspace), \
                 mock.patch.object(game_build, "FLATPAK_APP_FOLDERS", ()):
            if "CAPSULE_GBA_EMULATOR" not in extra:
               os.environ.pop("CAPSULE_GBA_EMULATOR", None)
            os.environ.pop("CAPSULE_NOCASH_GBA", None)
            found = hosts.Host(workspace=workspace).emulators(package)
            self.assertEqual(found[0].command, game_build.gba_emulator())

   def test_bundled_emulator(self) -> None:
      """!The copy in the package goes before an installed one, and the person's own variable before both."""
      bundle = {"program": "emulators/mgba"}
      bin_folder = self.root / "bin"
      installed = self.program(bin_folder / f"mgba{EXE}")
      host = hosts.Host("linux", {"PATH": str(bin_folder)})
      package = self.gba({"env": "MY_MGBA", "bundled": {host.bundle_key: bundle}, "license": "MPL-2.0",
                          "source": "https://github.com/mgba-emu/mgba", "arguments": ["-f", "{file}"]})
      self.assertEqual(Path(host.emulators(package)[0].command[0]), installed)
      carried = self.program(package.folder / "emulators" / "mgba")
      self.assertEqual(host.emulators(package)[0].argv(Path("demo.gba")), [str(carried), "-f", "demo.gba"])
      own = hosts.Host("linux", {"PATH": str(bin_folder), "MY_MGBA": str(installed)})
      self.assertEqual(own.emulators(package)[0].command, [str(installed)])

   def test_firmware(self) -> None:
      """!An emulator without its required firmware goes after one that can start."""
      bin_folder = self.root / "bin"
      self.program(bin_folder / f"mgba{EXE}")
      other = self.program(self.root / "NO$GBA.EXE")
      self.program(bin_folder / f"wine{EXE}")
      package = self.gba({"firmware": [{"name": "GBA BIOS", "env": "GBA_BIOS", "required": True}]})
      environment = {"PATH": str(bin_folder), "CAPSULE_NOCASH_GBA": str(other)}
      found = hosts.Host("linux", environment).emulators(package)
      self.assertEqual([f.emulator_id for f in found], ["nocashgba", "mgba"])
      self.assertEqual(found[1].missing_firmware, ["GBA_BIOS: GBA BIOS"])
      found = hosts.Host("linux", {**environment, "GBA_BIOS": str(other)}).emulators(package)
      self.assertEqual(found[0].emulator_id, "mgba")

   def test_command_line(self) -> None:
      """!check says how many packages fit, and fails with the reason for one that does not."""
      out, err = io.StringIO(), io.StringIO()
      with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
         self.assertEqual(peridot.main(["check", str(ROOT / "peridot" / "template")]), 0)
         self.assertEqual(peridot.main(["check", str(self.write({**GBA, "kind": "toy"}))]), 1)
      self.assertIn("fit the format", out.getvalue())
      self.assertIn("kind: has to be one of", err.getvalue())


if __name__ == "__main__":
   unittest.main()
