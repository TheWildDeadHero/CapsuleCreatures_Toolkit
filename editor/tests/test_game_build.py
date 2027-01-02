#!/usr/bin/env python3
"""!Tests of core.game_build and `capsule-studio build` (no Qt): the targets this computer builds, the steps of a
game's build (as ./build PRESET --game FOLDER), the toolchain checks, finding the result and an emulator, and running
steps."""
from __future__ import annotations

import contextlib
import io
import json
import os
import shutil
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

from capsule_studio.cli.main import main  # noqa: E402
from capsule_studio.core import engine, game_build, targets  # noqa: E402
from capsule_studio.core.structure import stats  # noqa: E402

## A game's project manifest for the tests.
MANIFEST = '{"schema": "capsule.project/1", "name": "demo"}'
## The Dreamcast, which Windows does not build: made from its package, so the tests run there too.
DREAMCAST = game_build._from_package(targets.installed().game("dreamcast"))
## Exit status of a step made to fail.
FAIL_STATUS = 3


class GameBuildTests(unittest.TestCase):
   """!A game folder in a temporary directory; environment variables are set per test."""

   def setUp(self) -> None:
      """!Makes the game folder.
      @return None
      """
      ## Temporary root.
      self.root = Path(tempfile.mkdtemp(prefix="capsule_build_"))
      ## The game's folder.
      self.game = self.root / "demo"
      (self.game / "reference").mkdir(parents=True)
      (self.game / "reference" / "project.json").write_text(MANIFEST, encoding="utf-8")

   def tearDown(self) -> None:
      """!Removes it.
      @return None
      """
      shutil.rmtree(self.root, ignore_errors=True)

   def test_targets_follow_the_host(self) -> None:
      """!This computer first (its preset family), the GBA everywhere, the Dreamcast off Windows.
      @return None
      """
      with mock.patch.object(sys, "platform", "linux"):
         ids = [(t.target_id, t.debug_preset) for t in game_build.targets()]
         self.assertEqual(ids, [("desktop", "desktop-debug"), ("gba", "gba-debug"), ("dreamcast", "dc-debug")])
      with mock.patch.object(sys, "platform", "win32"):
         ts = game_build.targets()
         self.assertEqual([t.target_id for t in ts], ["desktop", "gba"])
         self.assertEqual((ts[0].release_preset, ts[0].suffixes), ("windows-release", (".exe",)))
         with self.assertRaises(KeyError):
            game_build.target("dreamcast")
      with mock.patch.object(sys, "platform", "darwin"):
         self.assertIn("macOS", game_build.host_target().title)

   def bring_package(self, **changes: object) -> Path:
      """!Gives the game a target package of its own: the GBA's under another id, run by this Python.
      @param changes  manifest keys that differ
      @return the package's folder
      """
      data = dict(targets.installed().game("gba").data)
      del data["docs"]
      emulator = {"id": "mine", "name": "Mine", "programs": ["my-emulator"]}
      data.update({"id": "my-handheld", "name": "My Handheld", "order": 0, "limits": {"max_stats": 7},
                   "run": {"kind": "emulator", "env": "MY_EMULATOR", "emulators": [emulator]}}, **changes)
      folder = self.game / "targets" / "mine"
      folder.mkdir(parents=True, exist_ok=True)
      (folder / "target.json").write_text(json.dumps(data), encoding="utf-8")
      (self.game / "reference" / "project.json").write_text(
         json.dumps({"name": "demo", "target_packages": ["targets/mine"], "targets": ["my-handheld"]}),
         encoding="utf-8")
      return folder

   def test_a_target_of_the_game(self) -> None:
      """!A package the game brings is one more target of this game alone, with its own emulator and limits.
      @return None
      """
      self.bring_package()
      self.assertEqual([t.target_id for t in game_build.targets(self.game)][-1], "my-handheld")
      self.assertNotIn("my-handheld", [t.target_id for t in game_build.targets()])
      self.assertEqual([t.target_id for t in game_build.own_targets(self.game, None)], ["my-handheld"])
      self.assertEqual(game_build.own_targets(self.game, ["gba"]), [])
      with mock.patch.dict(os.environ, {"MY_EMULATOR": "my-emulator --fast"}):
         build = game_build.plan(self.game, "my-handheld", run=True)
      self.assertEqual((build.preset, build.run.argv[:2]), ("gba-release", ["my-emulator", "--fast"]))
      listed = stats.project_targets(self.game / "data" / "battle.json")
      self.assertEqual(listed, ["my-handheld"])
      self.assertEqual(stats.stat_limit(listed), 7)
      self.assertEqual(targets.engine_platform(listed[0]), "gba")
      # Changed on disk: read again. An engine without the platform checks for its strictest one.
      self.bring_package(platform="my-handheld", limits={"max_stats": 12345})
      listed = stats.project_targets(self.game / "data" / "battle.json")
      self.assertEqual(stats.stat_limit(listed), 12345)
      self.assertIsNone(targets.engine_platform(listed[0]))

   def test_a_broken_package_of_the_game(self) -> None:
      """!It is named instead of building something else.
      @return None
      """
      self.bring_package(kind="toy")
      with self.assertRaisesRegex(ValueError, "kind"):
         game_build.plan(self.game, "gba")

   def test_command_line_asks_for_trust(self) -> None:
      """!Nothing of the game's own package runs without --own-packages.
      @return None
      """
      self.bring_package()
      for options, status, said in ((["--list"], 0, "needs --own-packages"),
                                    (["--target", "my-handheld", "--dry-run"], None, "--own-packages allows it"),
                                    (["--target", "my-handheld", "--dry-run", "--own-packages"], None, "gba-release")):
         with self.subTest(options=options):
            text = io.StringIO()
            with contextlib.redirect_stdout(text), contextlib.redirect_stderr(text):
               found = main(["build", str(self.game), *options])
            self.assertIn(said, text.getvalue())
            if status is not None:
               self.assertEqual(found, status)

   def test_plan_mirrors_the_build_script(self) -> None:
      """!Configure from the engine's folder into FOLDER/build/PRESET with the game in CAPSULE_GAMES, then build.
      @return None
      """
      build = game_build.plan(self.game / "reference" / "project.json", "gba", debug=True)
      self.assertEqual((build.name, build.preset), ("demo", "gba-debug"))
      self.assertEqual(build.out, self.game.resolve() / "build" / "gba-debug")
      configure, compile_ = build.steps
      self.assertEqual(configure.argv[:5], ["cmake", "--preset", "gba-debug", "-B", str(build.out)])
      self.assertIn(f"-DCAPSULE_GAMES={self.game.resolve()}", configure.argv)
      self.assertIn("-DCAPSULE_ENGINE_TESTS=OFF", configure.argv)
      self.assertEqual(compile_.argv, ["cmake", "--build", str(build.out)])
      self.assertEqual(configure.cwd, engine.root())
      self.assertIsNone(build.run)
      with self.assertRaises(ValueError):
         game_build.plan(self.root, "gba")
      self.assertEqual(len(game_build.plans(self.game, None)), len(game_build.targets()))

   def test_gba_toolchain_check(self) -> None:
      """!devkitARM, libgba and gbafix under DEVKITPRO; each missing one is named.
      @return None
      """
      kit = self.root / "devkitpro"
      with mock.patch.dict(os.environ, {"DEVKITPRO": str(kit)}):
         os.environ.pop("DEVKITARM", None)
         os.environ.pop("LIBGBA", None)
         missing = game_build.build_problems(game_build.target("gba"))
         self.assertEqual(sum(1 for m in missing if "devkitARM" in m or "libgba" in m or "gbafix" in m), 3)
         for f in ("devkitARM/bin/arm-none-eabi-g++", "libgba/lib/libgba.a", "tools/bin/gbafix"):
            (kit / f).parent.mkdir(parents=True, exist_ok=True)
            (kit / f).write_text("", encoding="utf-8")
         missing = game_build.build_problems(game_build.target("gba"))
         self.assertFalse([m for m in missing if "devkitARM" in m or "libgba" in m or "gbafix" in m], missing)
      with mock.patch.dict(os.environ, {"KOS_ENVIRON": str(self.root / "none.sh")}):
         self.assertTrue(any("KallistiOS" in m for m in game_build.build_problems(DREAMCAST)))

   def test_outputs_and_emulators(self) -> None:
      """!The result is found (a Dreamcast .elf when there is no .cdi); emulators come from the environment first.
      @return None
      """
      out = self.root / "out"
      (out / "sub").mkdir(parents=True)
      self.assertIsNone(game_build.find_output(out, "demo", game_build.target("gba")))
      (out / "sub" / "capsule_demo.gba").write_text("", encoding="utf-8")
      self.assertEqual(game_build.find_output(out, "demo", game_build.target("gba")), out / "sub" / "capsule_demo.gba")
      (out / "capsule_demo.elf").write_text("", encoding="utf-8")
      self.assertEqual(game_build.find_output(out, "demo", DREAMCAST), out / "capsule_demo.elf")
      with mock.patch.dict(os.environ, {"CAPSULE_GBA_EMULATOR": "my-mgba --fast"}):
         build = game_build.plan(self.game, "gba", debug=True, run=True)
         self.assertEqual(build.run.argv[:2], ["my-mgba", "--fast"])
         self.assertTrue(build.run.argv[-1].endswith("capsule_demo.gba"))
      with mock.patch.dict(os.environ, {"CAPSULE_DC_EMULATOR": "flycast"}):
         self.assertEqual(game_build.starter(DREAMCAST).command, ["flycast"])
      with mock.patch.object(targets.hosts.Host, "emulators", return_value=[]):
         build = game_build.plan(self.game, "gba", debug=True, run=True)
         self.assertIsNone(build.run)
         self.assertIn("mGBA", build.run_problem)
      needy = targets.hosts.Found("x", ["/opt/x"], ["{file}"], ["X_BIOS: X BIOS"])
      with mock.patch.object(targets.hosts.Host, "emulators", return_value=[needy]):
         self.assertIn("set X_BIOS", game_build.plan(self.game, "gba", run=True).run_problem)
      build.starter = targets.hosts.Found("x", ["/opt/x"], ["--rom={file}", "-f"], [])
      step = game_build.run_step(build.target, build.out, build.name, build.starter)
      self.assertEqual(step.argv[1:], [f"--rom={build.out / 'capsule_demo.gba'}", "-f"])
      native = game_build.plan(self.game, game_build.host_target().target_id, run=True, command=[])
      self.assertEqual(len(native.run.argv), 1)   # the executable starts itself

   def test_run_steps(self) -> None:
      """!Steps run in order with their output logged; the first that fails stops the rest.
      @return None
      """
      lines: list[str] = []
      ok = game_build.Step("Say", [sys.executable, "-c", "import os; print(os.environ['CAPSULE_TEST'])"], self.root,
                           {"CAPSULE_TEST": "hello"})
      bad = game_build.Step("Fail", [sys.executable, "-c", f"raise SystemExit({FAIL_STATUS})"], self.root)
      self.assertEqual(game_build.run_steps([ok, bad, ok], lines.append), FAIL_STATUS)
      self.assertEqual(lines.count("hello"), 1)
      self.assertIn("error: fail failed (exit status 3)", lines)
      lines.clear()
      self.assertEqual(game_build.run_steps([game_build.Step("Nothing", ["capsule-no-such-program"], self.root)],
                                            lines.append), 1)

   def test_command_line(self) -> None:
      """!build --list, --dry-run and the refusals.
      @return None
      """
      def run(*argv: str) -> tuple[int, str]:
         """!Runs the command line.
         @param argv  arguments
         @return exit status and output
         """
         out = io.StringIO()
         with contextlib.redirect_stdout(out), contextlib.redirect_stderr(out):
            status = main(list(argv))
         return status, out.getvalue()

      status, text = run("build", str(self.game), "--list")
      self.assertEqual(status, 0)
      self.assertIn("gba: Game Boy Advance (gba-debug / gba-release)", text)
      with mock.patch.object(game_build, "build_problems", return_value=[]):
         status, text = run("build", str(self.game), "--target", "gba", "--dry-run")
      self.assertEqual(status, 0)
      self.assertIn("cmake --preset gba-release", text)
      with mock.patch.object(game_build, "build_problems", return_value=["a thing"]):
         status, text = run("build", str(self.game), "--dry-run")
      self.assertEqual(status, 1)
      self.assertIn("missing: a thing", text)
      status, text = run("build", str(self.game), "--target", "all", "--run")
      self.assertEqual(status, 1)
      self.assertIn("pick one --target", text)
      status, text = run("build", str(self.game), "--target", "psp")
      self.assertEqual(status, 1)


if __name__ == "__main__":
   unittest.main()
