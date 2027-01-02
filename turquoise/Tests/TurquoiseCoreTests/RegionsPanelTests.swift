import XCTest
@testable import TurquoiseCore

/// Builds and changes a worlds tree on the Regions tab, as a user does.
final class RegionsPanelTests: XCTestCase
{
   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      let names = ["town", "cave"]

      for name in names
      {
         try JsonText.save("\(folder)/\(name).json", .object(JsonObject([("schema", .string(MapFormat.MAP_SCHEMA))])))
      }

      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("id", "land"), ("tilesets", .object(JsonObject())),
         ("map_kinds", ["town", "indoors"]), ("start", ["map": "town", "x": 0, "y": 0]),
         ("maps", .object(JsonObject(names.map { ($0, .string("\($0).json")) }))),
         ("map_groups", [["name": "North", "maps": ["town"], "groups": [["name": "Depths", "maps": ["cave"]]]]])])))
      page.host = host
      try page.open(folder + "/world.json")
      try page.view().show_tab(WorldPage.Part.REGIONS)
      try page.view().press("From map groups")
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var world: World { page.session!.world }

   private func choose(_ id: String) throws { try page.view().list(RegionsPanel.TREE).select(id) }

   private func choose(rule: String, in key: String = RegionsPanel.RULES) throws
   {
      let table = try page.view().table(key)
      table.select(try XCTUnwrap(table.rows.firstIndex { $0[1].text == rule }))
   }

   private func row(_ rule: String, in key: String = RegionsPanel.RULES) throws -> [String]
   {
      return try XCTUnwrap(try page.view().table(key).rows.first { $0[1].text == rule }).suffix(2).map(\.text)
   }

   func test_a_rule_set_on_a_region_reaches_its_maps() throws
   {
      try choose("region North")
      try choose(rule: "kind")
      try page.view().enter("Value here", "town")
      XCTAssertEqual(try row("kind"), ["\"town\"", "here"])

      try choose("map cave")
      XCTAssertEqual(try row("kind"), ["\"town\"", "region 'North'"])
      XCTAssertEqual(try world.resolved_map("cave")["kind"], "town")

      try choose("region North")
      try page.view().enter("Value here", "")
      XCTAssertEqual(try row("kind"), ["-", ""])
   }

   func test_a_value_the_build_refuses_changes_nothing() throws
   {
      try choose("region North")
      try choose(rule: "kind")
      let before = world.file.revision
      try page.view().enter("Value here", "harbor")
      XCTAssertEqual(world.file.revision, before)
      XCTAssertTrue(host.asked.last?.contains("is not one of the world's map_kinds (town, indoors)") == true)
   }

   func test_a_map_sets_an_advanced_rule_and_undo_takes_it_back() throws
   {
      try choose("map cave")
      try page.view().tick("Advanced configuration", true)
      try choose(rule: "transition", in: RegionsPanel.MAP_RULES)
      try page.view().enter("Map's own value", "mosaic")
      XCTAssertEqual(try row("transition", in: RegionsPanel.MAP_RULES), ["\"mosaic\"", "map"])
      page.undo()
      XCTAssertFalse(try world.map("cave").data.has("transition"))
   }

   func test_levels_are_added_filled_and_removed() throws
   {
      try choose("region North")
      host.answer(.text("Shore"))
      try page.view().press("Add subregion...")
      try choose("map cave")
      try page.view().pick("Subregion", "Shore")
      try page.view().press("Move")
      XCTAssertEqual(RegionEdits.subregion(world.file.data, of: "cave"), "Shore")

      try choose("subregion Shore")
      try page.view().press("Remove")
      XCTAssertTrue(host.asked.last?.contains("still holds cave") == true)

      try choose("subregion Depths")
      try page.view().press("Remove")
      XCTAssertEqual(RegionEdits.names(world.file.data, .subregion), ["North", "Shore"])
   }

   func test_shown_names_repeat_only_when_allowed() throws
   {
      for name in ["North", "Depths"]
      {
         try choose("subregion \(name)")
         try page.view().enter("Shown name", "The north")
      }

      XCTAssertTrue(host.asked.last?.contains("shows the same name 'The north'") == true)
      try page.view().tick("Advanced configuration", true)
      try page.view().tick("Shown names may repeat", true)
      try page.view().enter("Shown name", "The north")
      XCTAssertEqual(RegionEdits.find(world.file.data, .subregion, "Depths")?["label"], "The north")
   }

   func test_a_new_map_goes_to_the_start_maps_subregion_and_renamed_kinds_follow() throws
   {
      try choose("world land")
      try choose(rule: "kind")
      try page.view().enter("Value here", "town")
      page.session?.add_map("lake", tilesets: [], group: [])
      XCTAssertEqual(RegionEdits.place(world.file.data, of: "lake"), ["land", "North", "North"])

      try FieldEdits.rename(world, FieldEdits.MAP_KINDS, "town", to: "city")
      XCTAssertEqual(try world.resolved_map("lake")["kind"], "city")
   }
}
