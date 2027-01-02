import XCTest
@testable import TurquoiseCore

/// Places objects on the map and fills them in on the Objects tab, as a user does.
final class ObjectsPanelTests: XCTestCase
{
   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      try JsonText.save(folder + "/town.json", .object(JsonObject([("schema", .string(MapFormat.MAP_SCHEMA))])))
      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("tilesets", .object(JsonObject())),
         ("maps", .object(JsonObject([("town", "town.json")])))])))
      page.host = host
      try page.open(folder + "/world.json")
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var session: MapSession { page.session! }

   private func object(_ index: Int = 0) throws -> JsonObject
   {
      return try XCTUnwrap(ObjectEdits.rows(try session.world.map("town").data).first { $0.index == index }).object
   }

   /// Clicks on the map with the Objects tool.
   private func click(_ action: ObjectTool.Action, _ cell: Cell) throws
   {
      try page.view().show_tab(WorldPage.Part.MAP)

      if session.extra?.id != "objects"
      {
         session.select_extra("objects")
      }

      try XCTUnwrap(session.extra).settings {}.pick("Click", action.rawValue)
      session.apply([cell])
   }

   private var labels: [String]
   {
      return page.view().all.compactMap { if case .label(let text, _) = $0.kind { return text } else { return nil } }
   }

   private func open_tab() throws { try page.view().show_tab(WorldPage.Part.OBJECTS) }

   func test_a_placed_object_becomes_a_spotter_and_is_marked() throws
   {
      try click(.place, Cell(2, 3))
      try open_tab()
      try page.view().enter("Name", "guard")
      try page.view().pick("Facing", "right")
      try page.view().enter("Spotter sight (0: none)", 2)
      XCTAssertEqual(try object()["spotter"], ["sight": 2])

      try click(.move, Cell(4, 4))
      XCTAssertEqual(session.marks?.mapValues(\.text), [Cell(4, 4): "S>", Cell(5, 4): "", Cell(6, 4): ""])
      XCTAssertTrue(session.describe(Cell(4, 4)).contains("object 0 guard: sprite:NPC, static, facing right"))

      try open_tab()
      try page.view().enter("Spotter sight (0: none)", 0)
      XCTAssertFalse(try object().has("spotter"))
   }

   func test_removing_an_object_tells_whose_numbers_change() throws
   {
      try click(.place, Cell(0, 0))
      try click(.place, Cell(1, 0))
      var told = ""
      page.on_status = { told = $0 }
      try click(.remove, Cell(0, 0))
      XCTAssertTrue(told.hasPrefix("The numbers of npc_2 went down by one"))
      XCTAssertEqual(try object()["name"], "npc_2")
   }

   func test_a_route_is_checked_while_it_is_typed_and_stored_when_applied() throws
   {
      try click(.place, Cell(0, 0))
      try open_tab()
      try page.view().pick("Movement", "custom")
      XCTAssertEqual(try object()["route"], ["steps": ["turn random", "wait 60"]])

      try page.view().code(ObjectsPanel.Key.ROUTE).commit("left 2\nfly")
      XCTAssertTrue(labels.contains { $0.hasPrefix("step 2 (fly)") })
      XCTAssertEqual(try object()["route"], ["steps": ["turn random", "wait 60"]])

      try page.view().code(ObjectsPanel.Key.ROUTE).commit("left  2\n# a rest\nwait 30")
      try page.view().tick("Repeat", false)
      try page.view().press("apply \(ObjectsPanel.Key.ROUTE)")
      XCTAssertEqual(try object()["route"], ["steps": ["left 2", "wait 30"], "repeat": false])

      let words = try page.view().code(ObjectsPanel.Key.ROUTE).complete("left 2\nface ")
      XCTAssertTrue(words.contains("toward"))
   }

   func test_movement_settings_follow_the_movement() throws
   {
      try click(.place, Cell(0, 0))
      try open_tab()
      try page.view().pick("Movement", "circuit")
      try page.view().pick("Leg 1", "left")
      XCTAssertEqual(try object()["movement_args"], ["legs": ["left", "up", "left", "right"]])

      try page.view().pick("Movement", "turn")
      XCTAssertFalse(try object().has("movement_args"))
      try page.view().pick("Choose from", "2")
      try page.view().tick("Turns to a running player in its sight", true)
      XCTAssertEqual(try object()["movement_args"], ["choices": ["down", "up"], "watch_runner": true])
      try page.view().pick("Choose from", "4")
      XCTAssertEqual(try object()["movement_args"], ["watch_runner": true])
   }

   func test_pages_replace_fields_while_their_conditions_hold() throws
   {
      try click(.place, Cell(0, 0))
      try open_tab()
      try page.view().press(ObjectsPanel.Key.ADD_PAGE)
      XCTAssertEqual(try object()["pages"], [["when": ["self": "A"], "facing": "down"]])

      try page.view().tick("C", true)
      try page.view().tick("Its own move route (movement custom)", true)
      try page.view().pick(ObjectsPanel.Key.PAGE + "Facing", "(the object's)")
      XCTAssertEqual(try object()["pages"], [["when": ["self": ["A", "C"]], "movement": "custom",
                                              "route": ["steps": ["turn random", "wait 60"]]]])

      try page.view().press(ObjectsPanel.Key.ADD_PAGE)
      try page.view().tick("Absent while this page applies", true)
      try page.view().press("Up")
      XCTAssertEqual(ObjectEdits.pages(try object()).first, ["when": ["self": "A"], "hidden": true])

      try page.view().press(ObjectsPanel.Key.REMOVE_PAGE)
      try page.view().press(ObjectsPanel.Key.REMOVE_PAGE)
      XCTAssertFalse(try object().has("pages"))
   }

   func test_an_object_view_allows_more_objects() throws
   {
      try open_tab()
      try page.view().tick("Object view", true)
      (0..<ObjectCompiler.MAX_OBJECTS + 1).forEach { _ in try? page.view().press("Add object") }
      try page.view().tick("Object view", false)
      XCTAssertTrue(host.asked.last?.contains("the map lists 16 objects; without an object view at most 15") == true)
      try page.view().enter("Left", 3)
      XCTAssertEqual(try session.world.map("town").data["object_view"], [3, 10, 7, 9])
   }
}
