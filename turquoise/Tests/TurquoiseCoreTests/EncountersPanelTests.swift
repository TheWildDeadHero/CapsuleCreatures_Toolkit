import XCTest
@testable import TurquoiseCore

/// Fills in encounter tables on the Encounters tab and paints their cells on the map, as a user does.
final class EncountersPanelTests: XCTestCase
{
   private typealias Key = EncountersPanel.Key

   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      let row = Json.array(JsonArray(repeating: 0, count: MapFormat.CHUNK))
      let chunk: Json = ["at": [0, 0], "cells": .array(JsonArray(repeating: row, count: MapFormat.CHUNK)).copy()]
      try JsonText.save(folder + "/maps/town.json", .object(JsonObject([("schema", .string(MapFormat.MAP_SCHEMA)),
                                                                        ("chunks", .array(JsonArray([chunk])))])))
      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("tilesets", .object(JsonObject())),
         ("maps", .object(JsonObject([("town", "maps/town.json")]))), ("encounter_conditions", ["night"]),
         ("vehicle_classes", ["foot", "surf"])])))
      page.host = host
      try page.open(folder + "/world.json")
      page.session?.select_map("town")
      try open_tab()
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var world: World { page.session!.world }

   private func open_tab() throws { try page.view().show_tab(WorldPage.Part.ENCOUNTERS) }

   private func tables() throws -> [JsonObject]
   {
      return EncounterEdits.tables(try EncounterEdits.file(world, of: "town")?.data)
   }

   private var labels: [String]
   {
      return page.view().all.compactMap { if case .label(let text, _) = $0.kind { return text } else { return nil } }
   }

   func test_painted_cells_get_a_table_and_one_undo_takes_the_new_file_back() throws
   {
      let session = try XCTUnwrap(page.session)
      session.select_extra("encounters")
      try XCTUnwrap(session.extra).settings {}.enter("Slot", 3)
      session.apply([Cell(1, 1), Cell(2, 1), Cell(40, 40)])
      XCTAssertEqual(session.marks?.mapValues(\.text), [Cell(1, 1): "3", Cell(2, 1): "3"])
      XCTAssertEqual(session.describe(Cell(1, 1)).contains("slot 3: no encounter table"), true)

      try page.view().press("Add table")
      XCTAssertEqual(try tables().first?["slot"], 3)
      XCTAssertEqual(try world.map("town").data["encounters"], "../encounters/town.json")
      XCTAssertEqual(try page.view().table(Key.TABLES).rows.first?.last?.text, "2")

      page.undo()
      XCTAssertFalse(try world.map("town").data.has("encounters"))
      try page.view().press("Add table")
      XCTAssertEqual(try world.map("town").data["encounters"], "../encounters/town.json")
   }

   func test_an_entry_is_typed_into_the_table() throws
   {
      try page.view().press("Add table")
      try page.view().enter("Rate", "1/4")
      try world.encounter_file(folder + "/encounters/town.json").edit("Entry")
      {
         let file = try world.encounter_file(folder + "/encounters/town.json").data
         try EncounterEdits.add_entry(file, 0, species: "FISH", levels: 5, weight: 1)
         try EncounterEdits.add_entry(file, 0, species: "CRAB", levels: 5, weight: 3)
      }

      let list = { try self.page.view().table(Key.ENTRIES) }
      try list().commit(0, 1, "3 - 5")
      try list().commit(1, 4, "night")
      XCTAssertEqual(try list().rows.map { $0.last?.text }, ["25.0%", "75.0%"])
      try page.view().tick("night", true)
      XCTAssertEqual(try list().rows.map { $0.last?.text }, ["100.0%", "0.0%"])
      XCTAssertEqual(try tables()[0].objects("entries")[0]["levels"], [3, 5])

      try list().commit(0, 2, "many")
      XCTAssertTrue(host.asked.last?.contains("a weight is a whole number, got 'many'") == true)

      try list().select(1)
      try page.view().press("Up")
      XCTAssertEqual(try list().rows.map { $0[0].text }, ["CRAB", "FISH"])
      XCTAssertEqual(try list().selected, 0)
   }

   func test_a_table_uses_a_shared_one_and_follows_its_name() throws
   {
      try page.view().press("Add table")
      try page.view().list(Key.FILES).select("/shared")
      host.answer(.text("pond"))
      try page.view().press("Add shared table...")
      try page.view().list(Key.FILES).select("town")
      host.answer(.form { _ in })
      try page.view().press("Use shared...")
      XCTAssertEqual(try tables()[0]["table"], "pond")

      try page.view().list(Key.FILES).select("/shared")
      host.answer(.text("lake"))
      try page.view().press("Rename...")
      XCTAssertEqual(try tables()[0]["table"], "lake")
      try page.view().press(Key.REMOVE_TABLE)
      XCTAssertTrue(host.asked.last?.contains("is used by map town") == true)

      try page.view().list(Key.FILES).select("town")
      try page.view().press("Copy shared here")
      XCTAssertEqual(try tables()[0]["rate"], "1/10")
      XCTAssertFalse(try tables()[0].has("table"))
   }

   func test_a_method_is_added_and_limited_to_a_movement_mode() throws
   {
      host.answer(.form { form in
         try form.view().enter("Name", "swim")
      })
      try page.view().press("Add")
      host.answer(.form { try $0.view().tick("foot", false) })
      try page.view().press("Edit")
      XCTAssertEqual(EncounterEdits.methods(world.file.data).last?["vehicles"], ["surf"])
      XCTAssertTrue(labels.contains("Battle data: none yet (species can't be checked)"))
   }

   func test_the_map_shown_opens_in_the_map_tab() throws
   {
      try page.view().press("Show on map")
      XCTAssertEqual(page.part, WorldPage.Part.MAP)
   }
}
