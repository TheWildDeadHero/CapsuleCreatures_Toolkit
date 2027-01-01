import XCTest
@testable import TurquoiseCore

/// Uses the Locations tab as a user does, on a small world written to a temporary folder.
final class LocationsPanelTests: XCTestCase
{
   private static let MAPS = ["town", "cave"]

   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   private typealias Key = LocationsPanel.Key

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      let maps = JsonObject(LocationsPanelTests.MAPS.map { ($0, .string($0 + ".json")) })
      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("tilesets", .object(JsonObject())), ("maps", .object(maps)),
         ("encounter_conditions", ["night"])])))

      for name in LocationsPanelTests.MAPS
      {
         try JsonText.save("\(folder)/\(name).json", .object(JsonObject([("schema", .string(MapFormat.MAP_SCHEMA)),
                                                                         ("id", .string(name))])))
      }

      page.host = host
      try page.open(folder + "/world.json")
      try page.view().show_tab(WorldPage.Part.LOCATIONS)
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var data: JsonObject { page.session?.world.file.data ?? JsonObject() }

   private func location(_ key: String) -> JsonObject? { data.child(LocationEdits.LOCATIONS)?.child(key) }

   private func place(of map: String) throws -> String? { try page.session?.world.map(map).data.text("location") }

   private func add_harbor() throws
   {
      host.answer(.text("harbor"))
      host.answer(.text("Old Harbor"))
      try page.view().press(Key.ADD_LOCATION)
   }

   func test_a_style_is_made_changed_and_taken_back() throws
   {
      host.answer(.text("wood"))
      try page.view().press(Key.ADD_STYLE)
      try page.view().enter("Ink", "#AABBCC")
      try page.view().enter("Shown for (frames)", 60)
      XCTAssertEqual(data.child(LocationEdits.STYLES)?.child("wood")?.text("ink"), "#aabbcc")
      XCTAssertEqual(data.child(LocationEdits.STYLES)?.child("wood")?.integer("frames"), 60)

      page.undo()
      XCTAssertNil(data.child(LocationEdits.STYLES)?.child("wood")?.integer("frames"))
   }

   func test_a_default_that_is_entered_again_makes_no_step() throws
   {
      host.answer(.text("wood"))
      try page.view().press(Key.ADD_STYLE)
      try page.view().enter("Slides in (frames)", LocationEdits.STYLE_DEFAULTS.integer("slide") ?? 0)
      XCTAssertEqual(page.undo_label, "Add banner style")
   }

   func test_a_wrong_color_is_told_and_changes_nothing() throws
   {
      host.answer(.text("wood"))
      try page.view().press(Key.ADD_STYLE)
      try page.view().enter("Fill", "red")
      XCTAssertEqual(host.asked.last, "Change banner style: fill is a #rrggbb color, got 'red'")
      XCTAssertEqual(data.child(LocationEdits.STYLES)?.child("wood")?.count, 0)
   }

   func test_maps_follow_a_renamed_location_in_one_step() throws
   {
      try add_harbor()
      try page.view().pick("Location", "harbor")
      XCTAssertEqual(try place(of: "town"), "harbor")

      try page.view().enter("Key", "port")
      XCTAssertEqual(try place(of: "town"), "port")
      XCTAssertEqual(location("port")?.text("name"), "Old Harbor")

      page.undo()
      XCTAssertEqual(try place(of: "town"), "harbor")
      XCTAssertNotNil(location("harbor"))
   }

   func test_a_preview_gets_a_sequence_with_a_condition() throws
   {
      try add_harbor()
      host.answer(.text(folder + "/art/harbor.sequence.json"))
      try page.view().press(Key.ADD_SEQUENCE)
      try page.view().list(Key.SEQUENCES).select("0")
      try page.view().enter("When", "night")
      let entry = LocationEdits.sequences(data, "harbor")?.items.first?.object
      XCTAssertEqual(entry?.text("sequence"), "art/harbor.sequence.json")
      XCTAssertEqual(entry?.texts("when"), ["night"])

      try page.view().enter("When", "fog")
      XCTAssertEqual(host.asked.last,
                     "Change preview sequence: no encounter condition 'fog' (the world's: night)")

      try page.view().press(Key.REMOVE_SEQUENCE)
      XCTAssertEqual(location("harbor")?.has("preview"), false)
   }

   func test_the_shown_map_follows_the_map_tab_until_one_is_picked() throws
   {
      try add_harbor()
      try page.view().pick("Map", "cave")
      try page.view().pick("Location", "harbor")
      XCTAssertEqual(try place(of: "cave"), "harbor")
      XCTAssertNil(try place(of: "town"))
   }
}
