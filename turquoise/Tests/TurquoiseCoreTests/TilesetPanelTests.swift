import XCTest
@testable import TurquoiseCore

/// Uses the tileset editor as a user does, on a small world written to a temporary folder.
final class TilesetPanelTests: XCTestCase
{
   /// Colors of the test sheet's tiles, row by row; nil: transparent.
   private static let TILES: [Color8?] = [Color8(255, 0, 0), Color8(0, 255, 0), nil, nil,
                                          Color8(0, 0, 255), Color8(255, 255, 0), nil, nil]
   private static let COLUMNS = 4

   private var folder = ""
   private var page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      try JsonText.save(folder + "/world.json", ["schema": .string(MapFormat.WORLD_SCHEMA), "tilesets": [:], "maps": [:]])
      try PngFile.write(folder + "/art/grass.png", TilesetPanelTests.sheet())
      page = WorldPage()
      page.host = host
      try page.open(folder + "/world.json")
      try page.view().show_tab(WorldPage.Part.TILESET)
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private static func sheet() -> PixelImage
   {
      var image = PixelImage(w: COLUMNS * Tile.SIZE, h: TILES.count / COLUMNS * Tile.SIZE)

      for pixel in 0..<image.count
      {
         let tile = pixel / image.w / Tile.SIZE * COLUMNS + pixel % image.w / Tile.SIZE
         TILES[tile].map { image.set(pixel, $0) }
      }

      return image
   }

   private var data: JsonObject { (try? page.session?.world.tileset("land"))?.data ?? JsonObject() }

   private func sheet_picture() throws -> PixelPicture { try page.view().picture(TilesetPanel.Key.SHEET) }

   private func maker() throws -> PixelPicture { try page.view().picture(TilesetPanel.Key.MAKER) }

   private func use(_ picture: () throws -> PixelPicture, _ events: [PixelPicture.Event]) throws
   {
      try events.forEach { try picture().on_event($0) }
   }

   private func make_tileset() throws
   {
      host.answer(.text("land"))
      try page.view().press("New tileset...")
      host.answer(.text(folder + "/art/grass.png"))
      try page.view().press("Import sheet image...")
   }

   /// Picks the block of the sheet's first four colored tiles.
   private func pick_block() throws
   {
      try use(sheet_picture, [.press(.left, x: 1, y: 1), .drag(x: 9, y: 9), .release])
   }

   private var tiles: [String?] { data.objects("metatiles").first?.array("tiles")?.items.map(\.text) ?? [] }

   func test_a_sheet_becomes_metatiles() throws
   {
      try make_tileset()
      try page.view().press("Metatiles from sheet blocks")
      XCTAssertEqual(data.objects("metatiles").map { $0.text("name") }, ["grass_0_0"])
      XCTAssertEqual(tiles, ["grass:0", "grass:1", "grass:4", "grass:5"])
      XCTAssertNotNil(try page.view().gallery(TilesetPanel.Key.METATILES).items.first?.image)
   }

   func test_an_imported_sheet_is_written_with_the_world() throws
   {
      try make_tileset()
      XCTAssertFalse(Files.exists(folder + "/tilesets/sheets/grass.png"))
      try page.save()
      XCTAssertEqual(try PngFile.read(folder + "/tilesets/sheets/grass.png").rgba, TilesetPanelTests.sheet().rgba)
      XCTAssertFalse(page.dirty)
   }

   func test_a_block_is_stamped_mirrored_and_cleared() throws
   {
      try make_tileset()
      try pick_block()
      try page.view().tick("Flip H", true)
      try use(maker, [.press(.left, x: 0, y: 0), .release])
      XCTAssertEqual(tiles, ["grass:1h", "grass:0h", "grass:5h", "grass:4h"])
      try use(maker, [.hover(x: 0, y: 9), .key("v"), .leave])
      XCTAssertEqual(tiles[2], "grass:5hv")
      try use(maker, [.press(.right, x: 0, y: 0), .drag(x: 9, y: 0), .release])
      XCTAssertEqual(tiles, [nil, nil, "grass:5hv", "grass:4h"])
      page.undo()
      XCTAssertEqual(tiles[0], "grass:1h")
   }

   func test_a_block_past_the_edge_is_cut_off() throws
   {
      try make_tileset()
      try pick_block()
      try use(maker, [.press(.left, x: 9, y: 9), .release])
      XCTAssertEqual(tiles, [nil, nil, nil, "grass:0"])
   }

   func test_tiles_dropped_on_the_list_make_a_new_metatile() throws
   {
      try make_tileset()
      try pick_block()
      let carried = try XCTUnwrap(sheet_picture().carry?())
      XCTAssertEqual(carried.image.w, MetatileAtlas.METATILE)
      XCTAssertEqual(try page.view().gallery(TilesetPanel.Key.METATILES).drop?(carried.text), true)
      XCTAssertEqual(try page.view().gallery(TilesetPanel.Key.METATILES).drop?(carried.text), true)
      XCTAssertEqual(data.objects("metatiles").compactMap { $0.text("name") }, ["metatile", "metatile_2"])
      XCTAssertEqual(try maker().drop?("something else", 0, 0), false)
   }

   func test_a_color_is_made_transparent() throws
   {
      try make_tileset()
      try page.view().tick("Pick from sheet", true)
      try use(sheet_picture, [.press(.left, x: 1, y: 1)])
      XCTAssertEqual(data.objects("sheets")[0].text("transparent"), "#ff0000")
      try page.view().press("None")
      XCTAssertFalse(data.objects("sheets")[0].has("transparent"))
      host.answer(.text("#00ff00"))
      try page.view().press("Choose...")
      XCTAssertEqual(data.objects("sheets")[0].text("transparent"), "#00ff00")
   }

   func test_an_animation_gets_targets_and_loses_them() throws
   {
      try make_tileset()
      try page.view().show_tab(TilesetPanel.Key.ANIMATIONS)
      try page.view().press("Add")
      try page.view().enter("Period", 8)
      try page.view().enter("Phase", "20")
      XCTAssertEqual(data["animations"], [["name": "animation", "frames": "grass", "tiles": "grass:0", "period": 8,
                                           "phase": 7]])
      try page.view().press("Add target")
      try page.view().table(TileAnimationPanel.Key.TARGETS).commit(1, 1, "3")
      XCTAssertEqual(data.objects("animations")[0]["targets"], [["tiles": "grass:0", "phase": 7],
                                                                ["tiles": "grass:1", "offset": 3]])
      XCTAssertNoThrow(try page.view().picture(TileAnimationPanel.Key.PREVIEW))
      try page.view().press("Play")
      host.run_waiting()
      try page.view().press("Pause")
      try page.view().table(TileAnimationPanel.Key.TARGETS).select(1)
      try page.view().press("Remove target")
      XCTAssertEqual(data.objects("animations")[0].keys, ["name", "frames", "period", "tiles", "phase"])
      try page.view().press("Remove")
      XCTAssertFalse(data.has("animations"))
   }

   func test_a_tileset_with_plain_sheets_does_not_become_fixed() throws
   {
      try make_tileset()
      try page.view().press("Make fixed placement")
      XCTAssertTrue(host.asked.last?.hasPrefix("Make fixed: only an empty tileset") == true)
      XCTAssertFalse(data.has("place"))
   }

   func test_a_fixed_tileset_gets_banks_and_entries() throws
   {
      host.answer(.text("land"))
      try page.view().press("New tileset...")
      try page.view().press("Make fixed placement")
      try page.view().enter("First tile", 32)
      try page.view().enter("Banks owned", 2)
      host.answer(.text("#112233"))
      try page.view().picture(FixedPlacePanel.BANKS).on_event(.press(.left, x: 3, y: 1))
      XCTAssertEqual(data.array("palettes")?.count, 2)
      XCTAssertEqual(data.array("palettes")?[1].array?[3], "#112233")
      try page.view().press("New")
      try page.view().tick(FixedPlacePanel.key(1, "H"), true)
      try page.view().enter(FixedPlacePanel.key(2, "Bank"), 5)
      XCTAssertEqual(data.objects("metatiles")[0].array("entries")?.integers, [32, 32 | 0x400, 32 | 0x5000, 32])
      try page.view().press("Remove last bank")
      XCTAssertEqual(data.array("palettes")?.count, 1)
   }
}
