import XCTest
@testable import TurquoiseCore

/// The tabs for animation scripts and for the operations a game adds to the engine's machines.
final class MachineAssetsTests: XCTestCase
{
   private typealias Part = AssetsPage.Part

   private static let SCRIPT = """
      .opcode 0x40 mark "s"
      .script main
         create_sprite T:ball 1 [1, 2, 6]
         delay 2
         mark -3
         wait_visual
         end
      .script broken
         return
      """

   private static let EXTENSION = """
      {"schema": "capsule.vm-ext/1", "vm": "battle", "name": "game", "owner": "rules", "ops": [
         {"id": 1, "name": "skip", "kind": "alias", "operands": [{"name": "to", "type": "code"}],
          "expands": [{"op": "jump", "args": {"target": "to"}}]},
         {"id": 2, "name": "roll", "kind": "native", "symbol": "native_roll", "reason": "game-specific dice",
          "candidate": {"expands": [{"op": "yield"}], "parity": "proven"}}]}
      """

   func test_a_script_runs_frame_by_frame() throws
   {
      typealias Key = AnimationScriptsPanel.Key
      let game = try AssetGame()
      try game.write("own.canim", MachineAssetsTests.SCRIPT)
      try game.show(Part.ANIMATION_SCRIPTS)
      game.host.answer(.text(game.path("own.canim")))
      try game.view.press("Open bank...")
      XCTAssertEqual(try game.view.list(Key.SCRIPTS).entries.map(\.text), ["main", "broken"])

      func next() throws -> String?
      {
         let rows = try game.view.table(Key.COMMANDS).rows
         return rows.first { $0[0].text.hasPrefix("▶") }?[2].text
      }

      XCTAssertEqual(try next(), "create_sprite")
      try game.view.enter("Frame", 1)
      XCTAssertEqual(try next(), "mark")
      XCTAssertTrue(game.has_label("There now: ball"))
      try game.view.enter("Frame", 5)
      XCTAssertEqual(try next(), "wait_visual")

      // The third argument now tells how long the ball stays.
      try game.view.table(Key.LIFETIMES).commit(0, 3, "2")
      try game.view.enter("Frame", 600)
      XCTAssertTrue(game.has_label("Player: stopped"))
      XCTAssertEqual(try game.view.picture(Key.TIMELINE).image.w, 72 + 10 * 6)
      try game.view.table(Key.LIFETIMES).commit(0, 3, "8")
      XCTAssertEqual(game.host.asked.last?.contains("argument 8 is outside 0 to 7"), true)
      try game.view.picture(Key.TIMELINE).on_event(.press(.left, x: 72 + 6 * 3 + 1, y: 30))
      XCTAssertTrue(game.has_label("Frames to wait: 0"))

      try game.view.list(Key.SCRIPTS).select("1")
      try game.view.enter("Frame", 1)
      XCTAssertTrue(game.has_label("Error: call depth"))
   }

   func test_extensions_are_listed_with_their_use() throws
   {
      typealias Key = ExtensionsPanel.Key
      let game = try AssetGame()
      try game.write("ext.json", MachineAssetsTests.EXTENSION)
      try game.write("usage.json",
                     "{\"schema\": \"capsule.vm-usage/1\", \"vm\": \"battle\", \"ops\": {\"roll\": 4, \"odd\": 1}}")
      try game.write("sizes.txt", "08001000 00000020 t game::native_roll(Machine&)\n")
      try game.show(Part.EXTENSIONS)
      game.host.answer(.text(game.path("ext.json")))
      try game.view.press("Open manifests...")
      XCTAssertEqual(try game.view.table(Key.OPERATIONS).rows.map { $0[2].text }, ["skip", "roll"])
      XCTAssertTrue(game.has_label("make it an alias"))
      game.host.answer(.text(game.path("usage.json")))
      try game.view.press("Add usage...")
      game.host.answer(.text(game.path("sizes.txt")))
      try game.view.press("Add GBA sizes...")
      XCTAssertEqual(try game.view.table(Key.PROGRESS).rows[0].map(\.text),
                     ["battle", "2", "0", "1 (50%)", "1", "1", "1"])
      XCTAssertTrue(game.has_label("'odd' is emitted by a bank but not declared"))
      try game.view.pick("Show", "Natives")
      XCTAssertEqual(try game.view.table(Key.OPERATIONS).rows[0][7].text, "32")
      XCTAssertTrue(game.has_label("Alias candidate (proven):"))
      try game.view.press("Copy report")
      XCTAssertTrue(game.host.copied.hasSuffix("battle\t0x02\troll\trules\t32 B\tgame-specific dice\n"))
      try game.view.enter("Find", "nothing like it")
      XCTAssertEqual(try game.view.table(Key.OPERATIONS).rows.count, 0)
   }
}
