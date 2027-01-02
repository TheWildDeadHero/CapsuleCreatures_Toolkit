import XCTest
@testable import TurquoiseCore

final class MapSessionTests: XCTestCase
{
   private var files: TestWorld!
   private var session: MapSession!
   private var status: String?

   override func setUpWithError() throws
   {
      files = try TestWorld()
      session = MapSession(world: try files.open())
      session.on_status = { [unowned self] in status = $0 }
   }

   private var map: JsonObject { session.map! }

   private func shown(_ layer: Int, _ x: Int, _ y: Int) -> String?
   {
      return session.name(of: MapCells.tile(map, layer: layer, Cell(x, y)))
   }

   private func paint(_ name: String, _ cells: [Cell])
   {
      session.select_stamp(Stamp(name))
      session.apply(cells)
   }

   func test_a_world_opens_on_its_back_layer_with_a_metatile_picked()
   {
      XCTAssertEqual(session.layer, 0)
      XCTAssertEqual(session.stamp?.names, ["ground/red"])
      XCTAssertNil(session.error)
      XCTAssertEqual(session.palette.flatMap(\.names), ["ground/red", "ground/mixed"])
   }

   func test_painting_adds_chunks_and_undo_takes_them_back()
   {
      paint("ground/mixed", [Cell(-1, 0), Cell(9, 0)])
      XCTAssertEqual(shown(0, -1, 0), "ground/mixed")
      XCTAssertEqual(MapCells.chunks(map).count, 2)
      XCTAssertEqual(session.undo_target?.undo_label, "Paint")
      session.undo()
      XCTAssertTrue(MapCells.chunks(map).isEmpty)
      XCTAssertEqual(map.array("metatiles")?.count, 0)
   }

   func test_a_stamp_repeats_from_the_first_cell_and_leaves_its_empty_cells_alone()
   {
      session.select_tool(.rectangle)
      session.select_stamp(Stamp(rows: [["ground/red", nil]]))
      session.apply(CellArea(1, 1, 4, 1).cells)
      XCTAssertEqual((1...4).map { shown(0, $0, 1) }, ["ground/red", nil, "ground/red", nil])
      XCTAssertFalse(MapCells.is_painted(map, Cell(2, 1)))
   }

   func test_fill_stays_inside_the_area_and_the_chunk()
   {
      paint("ground/red", CellArea(0, 0, MapFormat.CHUNK, 1).cells)
      session.select_tool(.fill)
      paint("ground/mixed", [Cell(3, 0)])
      XCTAssertTrue((0..<MapFormat.CHUNK).allSatisfy { shown(0, $0, 0) == "ground/mixed" })
      XCTAssertNil(shown(0, 0, 1))
      XCTAssertEqual(map.texts("metatiles"), ["ground/mixed"])
   }

   func test_attributes_need_painted_cells()
   {
      session.select_layer(nil)
      session.apply([Cell(0, 0)])
      XCTAssertEqual(status?.contains("painted cells"), true)
      XCTAssertNil(session.undo_target?.undo_label)
   }

   func test_behaviors_join_and_leave_the_dictionary()
   {
      paint("ground/red", [Cell(0, 0)])
      session.select_layer(nil)
      session.select_field(.behavior)
      session.select_behavior("water")
      session.apply([Cell(0, 0)])
      XCTAssertEqual(map.texts("behaviors"), ["normal", "water"])
      XCTAssertTrue(session.describe(Cell(0, 0)).contains("water"))
      session.select_behavior("normal")
      session.apply([Cell(0, 0)])
      XCTAssertEqual(map.texts("behaviors"), ["normal"])
   }

   func test_picking_takes_a_rectangle_of_the_map()
   {
      paint("ground/red", [Cell(0, 0)])
      paint("ground/mixed", [Cell(1, 1)])
      session.pick(CellArea(0, 0, 2, 2))
      XCTAssertEqual(CellArea(0, 0, 2, 2).cells.map { session.stamp?[$0.x, $0.y] },
                     ["ground/red", nil, nil, "ground/mixed"])
      session.pick(Cell(1, 1))
      XCTAssertEqual(session.stamp?.is_single, true)
   }

   func test_a_tileset_still_painted_cannot_be_left_out()
   {
      paint("ground/red", [Cell(0, 0)])
      session.set_tilesets(["extra"])
      XCTAssertEqual(status?.contains("still painted"), true)
      XCTAssertEqual(map.texts("tilesets"), ["ground"])
      session.set_tilesets(["extra", "ground"])
      XCTAssertEqual(map.texts("tilesets"), ["ground", "extra"])
   }

   func test_switching_the_dictionary_keeps_what_the_map_shows()
   {
      paint("ground/mixed", [Cell(0, 0)])
      session.set_uses_all(true)
      XCTAssertEqual(map.text("metatiles"), "all")
      XCTAssertEqual(shown(0, 0, 0), "ground/mixed")
      session.set_uses_all(false)
      XCTAssertEqual(map.texts("metatiles"), ["ground/mixed"])
      XCTAssertEqual(shown(0, 0, 0), "ground/mixed")
   }

   func test_a_removed_layer_leaves_the_back_layer_current()
   {
      session.select_layer(1)
      session.remove_layer()
      XCTAssertEqual(session.layers.count, 1)
      XCTAssertEqual(session.layer, 0)
   }

   func test_a_layer_without_a_grid_in_a_chunk_can_be_painted() throws
   {
      paint("ground/red", [Cell(0, 0)])
      try session.document?.edit("Null grid") { MapCells.chunks(map)[0].array("layers")?[1] = .null }
      session.refresh()
      session.select_layer(1)
      paint("ground/mixed", [Cell(0, 0)])
      XCTAssertEqual(shown(1, 0, 0), "ground/mixed")
   }

   func test_a_new_map_is_saved_with_the_world_that_lists_it() throws
   {
      session.edit_groups("New group") { try MapGroups.add($0, parent: [], name: "Towns") }
      session.add_map("town", tilesets: ["ground"], group: ["Towns"])
      XCTAssertEqual(session.map_name, "town")
      XCTAssertTrue(session.world.dirty)
      try session.world.save_all()
      XCTAssertFalse(session.world.dirty)
      let again = try files.open()
      XCTAssertEqual(again.map_names, ["field", "town"])
      XCTAssertEqual(MapGroups.tree(again.file.data, map_names: again.map_names)[0].children[0].name, "town")
      XCTAssertNil(again.compiled_map("town").error)
   }

   func test_the_map_tree_filters_and_finds_groups()
   {
      session.edit_groups("Groups")
      {
         try MapGroups.add($0, parent: [], name: "Towns")
         try MapGroups.add($0, parent: ["Towns"], name: "North")
         try MapGroups.add($0, parent: [], name: "Caves")
         try MapGroups.move_map($0, name: "field", to: ["Towns", "North"])
      }

      let nodes = MapGroups.tree(session.world.file.data, map_names: session.world.map_names)
      XCTAssertEqual(MapGroups.paths(nodes), [["Towns"], ["Towns", "North"], ["Caves"]])
      XCTAssertEqual(MapGroups.group(of: "field", in: nodes), ["Towns", "North"])
      XCTAssertEqual(MapGroups.paths(MapGroups.filtered(nodes, by: "FIE")), [["Towns"], ["Towns", "North"]])
      XCTAssertTrue(MapGroups.filtered(nodes, by: "nothing").isEmpty)
   }

   func test_a_broken_map_file_is_reported_and_not_shown() throws
   {
      session.add_map("other", tilesets: ["ground"], group: [])
      try session.world.save_all()
      try files.write("field.json", "{ not json")
      let fresh = MapSession(world: try files.open())
      XCTAssertEqual(fresh.map_name, "other")
      fresh.on_status = { [unowned self] in status = $0 }
      fresh.select_map("field")
      XCTAssertEqual(status?.hasPrefix("field:"), true)
      XCTAssertEqual(fresh.map_name, "other")
   }

   func test_a_broken_tileset_says_why_and_the_map_stays_open() throws
   {
      try files.write("ground.json", "[]")
      let fresh = MapSession(world: try files.open())
      XCTAssertEqual(fresh.map_name, "field")
      XCTAssertNotNil(fresh.error)
      XCTAssertTrue(fresh.palette.flatMap(\.names).isEmpty)
   }

   func test_a_map_with_a_key_only_the_worlds_tree_reads_is_refused() throws
   {
      try session.document?.edit("Key") { map["transition"] = "fade" }
      session.refresh()
      XCTAssertEqual(session.error, "map 'field': transition needs the world's worlds tree")
   }
}
