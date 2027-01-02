import XCTest
@testable import TurquoiseCore

/// The Test save page: every control once, and what it writes into the save's file.
final class SavePageTests: XCTestCase
{
   private typealias Control = TestSavePanel.Control

   /// Makes the sample a game with scripts, which the save keeps the counters of.
   private static let PROJECT = "{\"schema\": \"capsule.project/1\", \"scripts\": \"scripts.json\"}"

   private func page(_ name: String = "first") throws -> ContentPageDriver<TestSavePanel>
   {
      let use = try ContentPageDriver<TestSavePanel>(sample: "combine_nurseries")
      let folder = Files.folder(of: use.project.battle.path)
      let engine = ProcessInfo.processInfo.environment["TURQUOISE_TEST_ENGINE"] ?? ""
      try Files.write(Files.join(folder, "reference/project.json"), Array(SavePageTests.PROJECT.utf8))
      try FileManager.default.createSymbolicLink(atPath: Files.join(folder, "engine"),
                                                 withDestinationPath: engine)
      XCTAssertTrue(use.shows("No test save: New… makes one."))
      use.host.answer(.text(name))
      try use.view.press("New…")
      return use
   }

   /// The save as its file has it.
   private func saved(_ use: ContentPageDriver<TestSavePanel>) throws -> TestSave
   {
      return try TestSave.open(use.project, XCTUnwrap(use.page.save).document.path)
   }

   func test_the_files_and_the_bag() throws
   {
      let use = try page()
      XCTAssertTrue(use.shows("The save fits the battle data."))
      use.host.answer(.text("second"))
      try use.view.press("New…")
      XCTAssertEqual(use.value("Test save"), "second")
      try use.view.pick("Test save", "first")
      XCTAssertEqual(use.value("Test save"), "first")

      try use.view.pick("Item", "Ether")
      try use.view.enter(Control.COUNT, 3)
      try use.view.press("Put")
      XCTAssertTrue(use.shows("1/4 slots, up to 5 each"))
      try use.view.table(Control.BAG).select(0)
      try use.view.enter(Control.COUNT, 1)
      try use.view.press("Take")
      XCTAssertEqual(try saved(use).bag["goods"]?.map(\.count), [2])

      // More than the pocket takes is refused and leaves the file.
      try use.view.enter(Control.COUNT, 5)
      try use.view.press("Put")
      XCTAssertEqual(try saved(use).bag["goods"]?.map(\.count), [2])
      XCTAssertTrue(use.host.asked.last?.hasPrefix("Put items: ") == true)
      try use.view.pick("Pocket", "discs")
      XCTAssertEqual(use.value("Item"), "Disc Burst")

      let image = NSTemporaryDirectory() + "turquoise-\(UUID().uuidString).sav"
      defer { try? FileManager.default.removeItem(atPath: image) }
      use.host.answer(.text(image))
      try use.view.press("Export…")
      XCTAssertTrue(use.said.last?.hasPrefix("wrote \(image) (") == true, "\(use.host.asked)")
      XCTAssertTrue(Files.is_file(image))
   }

   func test_the_boxes() throws
   {
      let use = try page()
      try use.view.pick("Current box", StorageEdits.box_names(use.project)[1])
      XCTAssertEqual(try saved(use).current_box, 1)
      try use.view.pick(Control.BOXED_SPECIES, "Implet")
      try use.view.enter(Control.BOXED_LEVEL, 7)
      try use.view.press("Box")
      XCTAssertEqual(try saved(use).boxed.map { "\($0.slot) \($0.species) \($0.level)" }, ["4 Implet 7"])

      try use.view.table(Control.BOXED).select(0)
      try use.view.enter(Control.BOXED_STEPS, 9)
      XCTAssertFalse(use.is_enabled("Not egg"))
      try use.view.press("Egg")
      XCTAssertEqual(try saved(use).boxed.first?.hatch, 9)
      try use.view.press("Not egg")
      XCTAssertEqual(try saved(use).boxed.map(\.hatch), [nil])
      try use.view.press("Unbox")
      XCTAssertTrue(try saved(use).boxed.isEmpty)
   }

   func test_the_nursery() throws
   {
      let use = try page()
      try use.view.pick(Control.NURSERY, "farm")
      XCTAssertEqual(try use.view.table(Control.HELD).rows.map { $0[1].text }, ["(empty)", "(empty)"])
      try use.view.table(Control.HELD).select(1)
      try use.view.pick(Control.HELD_SPECIES, "Cube")
      try use.view.enter(Control.HELD_LEVEL, 12)
      try use.view.enter(Control.HELD_GAINED, 340)
      try use.view.press("Leave")
      XCTAssertEqual(try use.view.table(Control.HELD).rows[1].map(\.text), ["1", "Cube", "12", "340"])
      XCTAssertEqual(try saved(use).held(in: "farm").map(\.gained), [340])
      XCTAssertTrue(try saved(use).held(in: "meadow").isEmpty)
      try use.view.press("Take back")
      XCTAssertTrue(try saved(use).held(in: "farm").isEmpty)

      try use.view.pick(Control.RESULT, "Owlseer")
      XCTAssertEqual(try saved(use).result(in: "farm")?.species, "Owlseer")
      try use.view.tick(Control.RESULT_IS_EGG, true)
      try use.view.enter(Control.RESULT_STEPS, 6)
      XCTAssertEqual(try saved(use).result(in: "farm")?.hatch, 6)
      try use.view.tick(Control.RESULT_IS_EGG, false)
      XCTAssertNil(try saved(use).result(in: "farm")?.hatch)
      try use.view.pick(Control.RESULT, NameChoice.NONE)
      XCTAssertNil(try saved(use).result(in: "farm"))
   }

   func test_the_counters_and_the_games_block() throws
   {
      let use = try page()
      try use.view.table(Control.COUNTERS).select(1)
      try use.view.enter(Control.COUNTED, 5)
      try use.view.press("Set")
      XCTAssertEqual(try use.view.table(Control.COUNTERS).rows[1].map(\.text), ["egg_cycle", "5", "8", "3"])
      XCTAssertEqual(try saved(use).counters().map(\.counted), [0, 5, 0])

      XCTAssertTrue(use.shows("(no game block"))
      try use.view.enter("Version", 2)
      try use.view.enter("Size", 6)
      try use.view.code(Control.GAME_BYTES).commit("01 02\n0A")
      XCTAssertNil(try saved(use).game_block())
      try use.view.press(Control.GAME_APPLY)
      XCTAssertEqual(try saved(use).game_block()?.size, 6)
      XCTAssertEqual(try saved(use).game_block()?.version, 2)
      XCTAssertEqual(use.value("Version"), "2")

      try use.view.code(Control.GAME_BYTES).commit("not hex")
      try use.view.press(Control.GAME_APPLY)
      XCTAssertEqual(try saved(use).game_block()?.size, 6)

      // The block comes back from a save file that has one.
      let image = NSTemporaryDirectory() + "turquoise-\(UUID().uuidString).sav"
      defer { try? FileManager.default.removeItem(atPath: image) }
      try XCTUnwrap(use.page.save).export(to: image)
      try use.view.press(Control.GAME_REMOVE)
      XCTAssertNil(try saved(use).game_block())
      use.host.answer(.text(image))
      try use.view.press("From a save file…")
      XCTAssertEqual(try saved(use).game_block()?.version, 2, "\(use.host.asked)")
   }

   func test_the_shapes_are_recorded() throws
   {
      let use = try page()
      try use.view.press("Record shapes")
      XCTAssertEqual(use.said.last?.hasPrefix("save history: "), true, "\(use.host.asked) \(use.texts)")
      XCTAssertFalse(use.shows("(not recorded)"))
   }

   func test_a_save_whose_file_is_gone_is_closed() throws
   {
      let use = try page()
      try FileManager.default.removeItem(atPath: try XCTUnwrap(use.page.save).document.path)
      XCTAssertTrue(use.shows("No test save"))
   }
}
