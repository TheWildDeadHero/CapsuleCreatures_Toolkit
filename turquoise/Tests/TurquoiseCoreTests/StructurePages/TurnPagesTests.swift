import XCTest
@testable import TurquoiseCore

final class FormatsPanelTests: StructurePageCase
{
   override var id: String { "formats" }

   private func row() throws -> FormatEdits.Row { try XCTUnwrap(FormatEdits.rows(project).first) }

   func test_fields() throws
   {
      XCTAssertEqual(try view.picture("screen").image.w, 240)
      try use { try $0.pick("Range", BattleTurn.FORMAT_RANGES.last!) }
      try use { try $0.pick("Target fainted", BattleTurn.ON_TARGET_FAINTED.last!) }
      XCTAssertEqual(try row().range, BattleTurn.FORMAT_RANGES.last)
      XCTAssertEqual(try row().on_target_fainted, BattleTurn.ON_TARGET_FAINTED.last)
      let party = "Most per \(try BattleWords.term(project, "party"))"
      try use { try $0.enter(party, 3) }
      XCTAssertEqual(try row().party_max, 3)
      try use { try $0.enter(party, 0) }
      XCTAssertNil(try row().party_max)
      XCTAssertTrue(shows("party size"))

      // Sides that differ have no neighbors: the range stays.
      try use { try $0.pick("Range", BattleTurn.FORMAT_RANGES[0]) }
      try check_one_step { try view.enter("Side 1", 2) }
      XCTAssertEqual(try row().sides, [[0], [1, 2]])
      try view.pick("Range", BattleTurn.FORMAT_RANGES.last!)
      XCTAssertEqual(try row().range, BattleTurn.FORMAT_RANGES[0])
      XCTAssertTrue(told.contains("two sides of equal size"))
   }

   func test_sides() throws
   {
      try use { try $0.enter("Sides", BattleTurn.MAX_SIDES) }
      XCTAssertEqual(try row().sides.count, BattleTurn.MAX_SIDES)
      try use { try $0.enter("Sides", BattleTurn.MIN_SIDES) }
      XCTAssertEqual(try row().sides.count, BattleTurn.MIN_SIDES)
      try view.enter("Side 0", BattleTurn.MAX_POSITIONS)
      XCTAssertTrue(told.contains("positions in all"))
      XCTAssertEqual(try row().sides[0], [0])
   }

   func test_places() throws
   {
      try view.table("places").commit(1, 2, "180")
      XCTAssertEqual(try row().layout[1], [180, 52])
      try view.table("places").commit(1, 3, "nowhere")
      XCTAssertEqual(status, "Screen coordinates are whole numbers.")

      XCTAssertFalse(try row().own_stands)
      try view.table("stands").commit(0, 2, "100")
      XCTAssertEqual(try row().stands[0], [64, 100])
      try use { try $0.press("At first positions") }
      XCTAssertFalse(try row().own_stands)
   }

   func test_list() throws
   {
      answer("Trio")
      try use { try $0.press("New…") }
      try use { try $0.press("Up") }
      try use { try $0.press("Down") }
      try use { try $0.press("Copy") }
      XCTAssertEqual(names("formats").count, 4)
      try use { try $0.press("Delete") }
      try use { try $0.list("entries").select("Trio") }
      answer("Three")
      try use { try $0.press("Rename…") }
      XCTAssertEqual(names("formats"), ["Single", "Double", "Three"])
      try use { try $0.press("Delete") }
      try use { try $0.press("Delete") }

      // A battle has one format at least.
      let before = names("formats").count
      try view.press("Delete")
      XCTAssertGreaterThanOrEqual(names("formats").count, max(1, before - 1))
      try view.press("Delete")
      XCTAssertEqual(names("formats").count, 1)
   }
}

final class TurnPanelTests: StructurePageCase
{
   override var id: String { "turn" }

   private var turn: JsonObject { structure.child("turn")! }

   func test_brackets() throws
   {
      try check_one_step { try view.enter("run", 31) }
      XCTAssertEqual(turn.child("brackets")?["run"], 31)
      XCTAssertThrowsError(try view.enter("move", 3))
      try use { try $0.tick("each move's priority", false) }
      try use { try $0.enter("move", 3) }
      XCTAssertEqual(turn.child("brackets")?["move"], 3)
      try use { try $0.tick("each move's priority", true) }
      XCTAssertEqual(turn.child("brackets")?["move"], "priority")
      try use { try $0.press("Default brackets") }
      XCTAssertNil(turn.child("brackets"))
      XCTAssertTrue(shows("engine default"))
   }

   func test_order() throws
   {
      try use { try $0.pick("Speed tie", BattleTurn.TIE_RULES.last!) }
      try use { try $0.pick("Send out", BattleTurn.SEND_ORDERS.last!) }
      try use { try $0.pick("Switch-in hooks", BattleTurn.SWITCH_IN_ORDERS.last!) }
      XCTAssertEqual(turn.text("tie"), BattleTurn.TIE_RULES.last)
      try use { try $0.list("effect order").select("volatile") }
      try use { try $0.press("Earlier") }
      XCTAssertEqual(turn.texts("effect_order").prefix(2), ["volatile", "status"])
      try use { try $0.press("Later") }
      XCTAssertEqual(turn.texts("effect_order").prefix(2), ["status", "volatile"])
      try use { try $0.press("Default order") }
      XCTAssertFalse(turn.has("effect_order"))
      try use { try $0.tick("Eggs may battle", true) }
      XCTAssertEqual(structure.child("rules")?["allow_eggs"], true)
   }

   private var phases: [String] { TurnEdits.phases(project).compactMap(\.run) }

   func test_phases() throws
   {
      try use { try $0.list("phases").select("1") }
      try use { try $0.tick("Sources: the effect order", true) }
      XCTAssertNil(TurnEdits.phases(project)[1].sources)
      XCTAssertThrowsError(try view.list("Runs"))
      try use { try $0.tick("Sources: the effect order", false) }
      try use { try $0.list("Runs").tick?("item", false) }
      XCTAssertEqual(TurnEdits.phases(project)[1].runs.contains("item"), false)
      try use { try $0.tick("Sources: the effect order", true) }
      XCTAssertNil(TurnEdits.phases(project)[1].sources)

      try use { try $0.list("phases").select("2") }
      try use { try $0.pick("Residual for", "once") }
      XCTAssertEqual(TurnEdits.phases(project)[2].each, "once")

      try view.pick("Phase to add", "delayed")
      try use { try $0.press("Add") }
      XCTAssertEqual(phases, ["weather", "battlers", "sides", "delayed", "field", "regen"])
      try use { try $0.press("Up") }
      try use { try $0.press("Up") }
      XCTAssertEqual(phases, ["weather", "delayed", "battlers", "sides", "field", "regen"])
      try use { try $0.press("Down") }
      try use { try $0.press("Remove") }
      XCTAssertEqual(phases, ["weather", "battlers", "sides", "field", "regen"])

      // The engine's phases have none for the resource that comes back: the page tells so.
      try view.press("Default phases")
      XCTAssertFalse(turn.has("end_of_turn"))
      XCTAssertTrue(shows("Not compiling: "))
   }
}
