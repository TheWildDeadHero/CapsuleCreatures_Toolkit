import XCTest
@testable import TurquoiseCore

/// The Doors tab, used as a user does.
final class DoorAssetsTests: XCTestCase
{
   private typealias Key = DoorsPanel.Key

   private static let NAME = "door:HOUSE"

   /// A game whose map has a warp with a door, and one new door.
   private func game() throws -> AssetGame
   {
      let game = try AssetGame(prepare: { game in
         try TestWorld.FILES.forEach(game.write)
         let map = try JsonText.load(game.path("field.json"))
         map["events"] = ["warps": [["at": [4, 5], "door": .string(DoorAssetsTests.NAME)]]]
         try JsonText.save(game.path("field.json"), .object(map))
      })
      try game.show(AssetsPage.Part.DOORS)
      game.host.answer(.text(DoorAssetsTests.NAME))
      try game.view.press("New...")
      return game
   }

   func test_a_new_door_is_shown_where_the_world_has_it() throws
   {
      let game = try game()
      XCTAssertEqual(try game.view.list(Key.DOORS).entries.map(\.id), [DoorAssetsTests.NAME])
      XCTAssertTrue(game.has_label("field 4, 5: warp 0"))
      XCTAssertEqual(try game.view.picture(Key.PREVIEW).image.w, 3 * 16, "a cell around it")
      try game.view.enter("Cells down", 2)
      XCTAssertEqual(try game.view.picture(Key.PREVIEW).image.h, 4 * 16)
      try game.view.pick("World", "(the door alone)")
      XCTAssertEqual(try game.view.picture(Key.PREVIEW).image.h, 2 * 16)
      XCTAssertEqual(try game.view.table(Key.ENTRIES).rows.count, 2)
      game.page.undo()
      XCTAssertEqual(try game.view.table(Key.ENTRIES).rows.count, 1)
   }

   func test_entries_are_typed_in_words() throws
   {
      let game = try game()
      try game.view.table(Key.ENTRIES).commit(0, 2, "t0 p3 h")
      let entries = try XCTUnwrap(game.asset(DoorAssetsTests.NAME).array("entries"))
      XCTAssertEqual(JsonText.format_flat(.array(entries)),
                     "[[[{\"tile\": 0}, {\"tile\": 0, \"palette\": 3, \"flip\": \"h\"}, {\"tile\": 2}, {\"tile\": " +
                     "3}]]]")
      try game.view.table(Key.ENTRIES).commit(0, 1, "t0 x")
      XCTAssertEqual(game.host.asked.last?.contains("words are tK, pB and h, v or hv"), true)
      try game.view.pick("Frames show as", "override")
      try game.view.enter("Entries of frame", 1)
      try game.view.table(Key.ENTRIES).commit(0, 1, "0x1004")
      XCTAssertEqual(try game.view.table(Key.ENTRIES).rows[0][1].text, "0x1004")
      try game.view.enter("Entries of frame", 0)
      XCTAssertEqual(try game.view.table(Key.ENTRIES).rows[0][1].text, "0x0000")
   }

   func test_steps_are_changed_and_played() throws
   {
      let game = try game()
      XCTAssertEqual(try game.view.table(Key.steps("close")).rows.map { $0[0].text }, ["2", "1", "0", "closed"])
      XCTAssertThrowsError(try game.view.press(Key.add("close")), "it follows the opening")
      try game.view.table(Key.steps("open")).commit(3, 1, "9")
      try game.view.press(Key.add("open"))
      try game.view.table(Key.steps("open")).select(0)
      try game.view.press(Key.remove("open"))
      XCTAssertEqual(try game.view.table(Key.steps("open")).rows.map { $0.map(\.text) },
                     [["0", "4"], ["1", "4"], ["2", "9"], ["2", "9"]])
      try game.view.tick("Close: the open steps reversed", false)
      XCTAssertEqual(try game.asset(DoorAssetsTests.NAME).array("close")?.count, 4)
      try game.view.table(Key.steps("close")).commit(0, 0, "7")
      XCTAssertEqual(try game.asset(DoorAssetsTests.NAME).array("close")?.count, 4, "there is no frame 7")
      try game.view.press(Key.play("open"))
      XCTAssertEqual(game.page.part, AssetsPage.Part.DOORS)
      game.host.run_waiting()
   }

   func test_sounds_the_game_does_not_have_are_told() throws
   {
      let game = try game()
      try game.view.enter("Open sound", "sound:CREAK")
      XCTAssertTrue(game.has_label("the game has no such sound"))
      try game.view.enter("Open sound", " ")
      XCTAssertFalse(try game.asset(DoorAssetsTests.NAME).has("sounds"))
      try game.view.pick("Exit", "left")
      XCTAssertEqual(try game.asset(DoorAssetsTests.NAME)["exit"], "left")
      try game.view.tick("Load at the end of the map's tiles", false)
      XCTAssertEqual(try game.asset(DoorAssetsTests.NAME)["load_at"], 1020)
   }
}
