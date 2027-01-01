import XCTest
@testable import TurquoiseCore

/// Places events on the map and fills them in on the Events tab, as a user does.
final class EventsPanelTests: XCTestCase
{
   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString

      for name in ["town", "cave"]
      {
         try JsonText.save("\(folder)/\(name).json", .object(JsonObject([("schema", .string(MapFormat.MAP_SCHEMA))])))
      }

      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("tilesets", .object(JsonObject())),
         ("maps", .object(JsonObject([("town", "town.json"), ("cave", "cave.json")])))])))
      page.host = host
      try page.open(folder + "/world.json")
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var session: MapSession { page.session! }

   private func warps(_ map: String) throws -> [JsonObject] { EventEdits.events(try session.world.map(map).data, .warps) }

   private func pick_in_tool(_ label: String, _ option: String) throws
   {
      try XCTUnwrap(session.extra).settings {}.pick(label, option)
   }

   func test_a_placed_warp_is_filled_in_moved_and_marked() throws
   {
      session.select_extra("events")
      try pick_in_tool("Event", "warp")
      session.apply([Cell(2, 3)])

      try page.view().show_tab(WorldPage.Part.EVENTS)
      try page.view().pick("To map", "cave")
      try page.view().pick("Fires on", "door")
      try page.view().pick("Direction", "up")
      XCTAssertEqual(try warps("town").first?.text("direction"), "up")

      try page.view().show_tab(WorldPage.Part.MAP)
      try pick_in_tool("Click", EventTool.Action.move.rawValue)
      session.apply([Cell(4, 4)])
      XCTAssertEqual(session.marks?.mapValues(\.text), [Cell(4, 4): "D"])
      XCTAssertTrue(session.describe(Cell(4, 4)).contains("warp 0: warp to cave #0, door up"))

      page.undo()
      XCTAssertEqual(session.marks?.mapValues(\.text), [Cell(2, 3): "D"])
   }

   func test_a_step_warp_loses_its_direction() throws
   {
      try page.view().show_tab(WorldPage.Part.EVENTS)
      try page.view().press("Add warp")
      try page.view().pick("Fires on", "press")
      XCTAssertEqual(try warps("town").first?.keys, ["at", "trigger", "direction"])
      try page.view().pick("Fires on", "step")
      XCTAssertEqual(try warps("town").first?.keys, ["at"])
   }

   func test_removing_a_warp_renumbers_unless_another_map_lands_there() throws
   {
      let (town, cave) = (try session.world.map("town"), try session.world.map("cave"))
      try town.edit("Warps")
      {
         try EventEdits.add(town.data, .warps, at: Cell(0, 0), JsonObject([("to", "town"), ("warp", 2)]))
         try EventEdits.add(town.data, .warps, at: Cell(1, 0), JsonObject([("to", "cave")]))
         try EventEdits.add(town.data, .warps, at: Cell(2, 0), JsonObject([("to", "cave")]))
      }
      try cave.edit("Warp") { try EventEdits.add(cave.data, .warps, at: Cell(0, 0), JsonObject([("to", "town"), ("warp", 2)])) }

      try page.view().show_tab(WorldPage.Part.EVENTS)
      try page.view().table(EventsPanel.Key.EVENTS).select(1)
      try page.view().press(EventsPanel.Key.REMOVE)
      XCTAssertTrue(host.asked.last?.contains("cave warp 0 land(s) on later warps of town") == true)

      try cave.edit("Warp") { try EventEdits.set(cave.data, .warps, 0, JsonObject([("to", "dynamic")])) }
      try page.view().press(EventsPanel.Key.REMOVE)
      XCTAssertEqual(try warps("town").map { $0["warp"] }, [1, .null])
   }

   func test_a_step_hook_needs_a_power_of_two() throws
   {
      try page.view().show_tab(WorldPage.Part.EVENTS)

      for period in ["12", "16"]
      {
         host.answer(.text("counter"))
         host.answer(.text(period))
         try page.view().press(EventsPanel.Key.ADD_HOOK)
      }

      XCTAssertEqual(EventEdits.hooks(session.world.file.data).map(EventEdits.describe(hook:)), ["counter: every 16 " +
                                                                                                 "steps"])
      try page.view().press(EventsPanel.Key.REMOVE_HOOK)
      XCTAssertFalse(session.world.file.data.has("step_hooks"))
   }
}
