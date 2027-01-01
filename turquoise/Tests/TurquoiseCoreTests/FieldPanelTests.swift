import XCTest
@testable import TurquoiseCore

/// Uses the Field tab as a user does.
final class FieldPanelTests: XCTestCase
{
   private static let LIT_COLUMN = 1
   private static let FADE_OUT_COLUMN = 2

   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      let map = JsonObject([("schema", .string(MapFormat.MAP_SCHEMA)), ("tags", ["dark"])])
      try JsonText.save(folder + "/cave.json", .object(map))
      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("tilesets", .object(JsonObject())),
         ("maps", .object(JsonObject([("cave", "cave.json")]))), ("map_tags", ["dark"])])))
      page.host = host
      try page.open(folder + "/world.json")
      try page.view().show_tab(WorldPage.Part.FIELD)
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var data: JsonObject { page.session?.world.file.data ?? JsonObject() }
   private var cave: JsonObject { (try? page.session?.world.map("cave").data) ?? JsonObject() }

   private func press(_ key: String, answering name: String) throws
   {
      host.answer(.text(name))
      try page.view().press(key)
   }

   func test_a_renamed_tag_is_renamed_in_the_maps_as_one_step() throws
   {
      try page.view().list(FieldEdits.MAP_TAGS).select("dark")
      try press("rename map tag", answering: "gloomy")
      XCTAssertEqual(data.texts(FieldEdits.MAP_TAGS), ["gloomy"])
      XCTAssertEqual(cave.texts("tags"), ["gloomy"])

      page.undo()
      XCTAssertEqual(data.texts(FieldEdits.MAP_TAGS), ["dark"])
      XCTAssertEqual(cave.texts("tags"), ["dark"])
   }

   func test_a_tag_goes_once_no_map_carries_it() throws
   {
      try page.view().list(FieldEdits.MAP_TAGS).select("dark")
      try page.view().press("remove map tag")
      XCTAssertEqual(host.asked.last, "Remove map tag: 'dark' is used by cave")

      try page.view().list(FieldPanel.Key.TAGS).tick?("dark", false)
      try page.view().press("remove map tag")
      XCTAssertEqual(data.array(FieldEdits.MAP_TAGS)?.count, 0)
   }

   func test_the_darkest_level_stays_while_a_map_is_that_dark() throws
   {
      try page.view().table(FieldPanel.Key.LEVELS).commit(0, FieldPanelTests.LIT_COLUMN, "80")
      try page.view().press("Add level")
      let darkest = WorldRules.DEFAULT_DARKNESS_LEVELS.count + 1
      XCTAssertEqual(data.array(FieldEdits.LEVELS)?.count, darkest)

      try page.view().enter("darkness", darkest)
      try page.view().press("Remove darkest")
      XCTAssertEqual(data.array(FieldEdits.LEVELS)?.count, darkest)

      try page.view().enter("darkness", 0)
      try page.view().press("Remove darkest")
      XCTAssertEqual(data.array(FieldEdits.LEVELS)?.count, darkest - 1)
      XCTAssertFalse(cave.has("darkness"))
   }

   func test_fade_rules_are_added_changed_and_removed() throws
   {
      try press("add map kind", answering: "indoors")
      try page.view().press(FieldPanel.Key.ADD_FADE)
      try page.view().table(FieldPanel.Key.FADES).commit(0, 0, "indoors")
      try page.view().table(FieldPanel.Key.FADES).commit(0, FieldPanelTests.FADE_OUT_COLUMN, "black")
      XCTAssertEqual(FieldEdits.fades(data).first?.keys.sorted(), ["from", "in"])

      try page.view().press(FieldPanel.Key.REMOVE_FADE)
      XCTAssertFalse(data.has(FieldEdits.FADES))
   }

   func test_a_flight_point_is_added_and_moved() throws
   {
      try press(FieldPanel.Key.ADD_FLIGHT, answering: "camp")
      try page.view().enter("x", 4)
      try page.view().enter("Label", "Base camp")
      let point = try XCTUnwrap(FieldEdits.flights(data).first)
      XCTAssertEqual([point.name, point.label, point.map], ["camp", "Base camp", "cave"])
      XCTAssertEqual(point.cell, Cell(4, 0))
   }
}
