import XCTest
@testable import TurquoiseCore

/// The tabs for what full-screen scenes load and how they lay it out, used as a user does.
final class ScreenAssetsTests: XCTestCase
{
   private typealias Part = AssetsPage.Part
   private typealias Key = ScreenGraphicsPanel.Key

   /// A game with an image of two tiles, the second one a flipped copy of the first.
   private func game() throws -> AssetGame
   {
      let game = try AssetGame()
      let pixels = (0..<16 * 8).map { at -> UInt8 in
         let x = at % 16
         return at / 16 > 0 ? 1 : UInt8(x < 8 ? x : 15 - x)
      }
      try PngFile.write_indices(game.path("title.png"), IndexedImage(w: 16, h: 8, indices: pixels),
                                (Array(repeating: 0x40, count: 3 * 16), []))
      try game.show(Part.SCREEN_GRAPHICS)
      return game
   }

   func test_a_picture_becomes_tiles_a_map_and_a_palette() throws
   {
      let game = try game()
      game.host.answer(.text(game.path("title.png")))
      game.host.answer(.form { try $0.view().enter("Name", "TITLE") })
      try game.view.press("Import PNG...")
      let list = try game.view.list(Key.ASSETS)
      XCTAssertEqual(list.entries.map(\.id), ["tiles:TITLE", "tilemap:TITLE", "palette:TITLE"])
      XCTAssertEqual(list.selected, "tiles:TITLE")
      XCTAssertEqual(try Files.read(game.path("screen/title.4bpp")).count, 32, "the flipped tile is stored once")
      XCTAssertEqual(try game.asset("tilemap:TITLE").array("cells")?.integers.prefix(3), [0, Tile.FLIP_H, 0])
      XCTAssertThrowsError(try game.view.enter("Width", 16), "a data file has no canvas")

      game.host.answer(.text(game.path("out.png")))
      try game.view.press("Export PNG...")
      XCTAssertEqual(try PngFile.read_indices(game.path("out.png")).w, 128)
   }

   func test_a_map_is_painted_with_a_picked_tile() throws
   {
      let game = try game()
      game.host.answer(.text("GROUND"))
      try game.view.press("New tiles...")
      game.host.answer(.text("GROUND"))
      try game.view.press("New tilemap...")
      try game.view.picture(Key.TILES).on_event(.press(.left, x: 17, y: 3))
      try game.view.tick("Flip V", true)
      try game.view.enter("Cells across", 3)
      try game.view.enter("Tile step", 1)
      XCTAssertTrue(game.has_label("t2 p0 v"))
      try game.view.picture(Key.PREVIEW).on_event(.press(.left, x: 30 * 8 + 1, y: 8))
      let cells = try XCTUnwrap(game.asset("tilemap:GROUND").array("cells")?.integers)
      XCTAssertEqual(Array(cells[60..<65]), [0, 0, 2, 3, 0].map { $0 > 0 ? $0 | Tile.FLIP_V : 0 },
                     "it ends at the edge")
      try game.view.enter("Rows", 4)
      XCTAssertEqual(try game.asset("tilemap:GROUND").array("cells")?.count, 4 * 32)
      game.page.undo()
      XCTAssertEqual(try game.asset("tilemap:GROUND").array("cells")?.count, 32 * 32)
   }

   func test_colors_and_shapes_are_checked_before_they_are_kept() throws
   {
      let game = try game()
      game.host.answer(.text("MAIN"))
      try game.view.press("New palette...")
      try game.view.picture(Key.COLORS).on_event(.press(.left, x: 3 * ScreenPictures.SWATCH, y: 2))
      try game.view.enter("Color", "#ff0000")
      XCTAssertEqual(try game.asset("palette:MAIN").array("colors")?.items[3], "#ff0000")
      try game.view.enter("Color", "blue")
      XCTAssertEqual(game.host.asked.last?.contains("colours are '#rrggbb'"), true)
      try game.view.enter("Banks", 2)
      XCTAssertEqual(try game.asset("palette:MAIN").array("colors")?.count, 32)

      game.host.answer(.text("DRAWN"))
      try game.view.press("New tiles...")
      try game.view.code(Key.SHAPES).commit("[{\"shape\": \"rect\"")
      try game.view.press("\(Key.SHAPES) apply")
      XCTAssertEqual(try game.asset("tiles:DRAWN").array("shapes")?.count, 0, "it can't be read yet")
      try game.view.code(Key.SHAPES).commit("[{\"shape\": \"rect\", \"x\": 0, \"y\": 0, \"w\": 4, \"h\": 4, " +
                                            "\"color\": 2}]")
      try game.view.press("\(Key.SHAPES) apply")
      XCTAssertEqual(try game.asset("tiles:DRAWN").array("shapes")?.count, 1)
      XCTAssertEqual(try game.view.code(Key.SHAPES).text.contains("rect"), true)
   }

   // -- plans --------------------------------------------------------------------------------------------------------

   private typealias Plan = PlansPanel.Key

   /// A game with a plan of a red screen.
   private func game_with_plan() throws -> AssetGame
   {
      let game = try AssetGame([["key": "palette:RED", "kind": "palette", "colors": ["#ff0000", "#00ff00"]],
                                ["key": "tiles:A", "kind": "tiles", "width": 8, "height": 8, "fill": 1, "shapes": []]])
      { try $0.write_screen_headers() }
      try game.show(Part.SCREEN_PLANS)
      game.host.answer(.text("menu"))
      try game.view.press("New plan...")
      return game
   }

   private func add(_ section: String, _ game: AssetGame) throws
   {
      try game.view.list(Plan.ITEMS).select(section)
      try game.view.press("Add")
   }

   func test_a_plan_is_made_drawn_and_saved_with_the_page() throws
   {
      let game = try game_with_plan()
      let path = game.path("screens/menu.screen.json")
      XCTAssertEqual(try JsonText.load(path).text("assets"), "../assets.json")
      try add("palettes", game)
      try game.view.pick("Palette", "palette:RED")
      XCTAssertEqual(try game.view.picture(Plan.PREVIEW).image.color(at: 0), Color5(31, 0, 0))

      try add("layers", game)
      XCTAssertEqual(try game.view.list(Plan.ITEMS).selected, "layers 0")
      try game.view.pick("Tiles", "tiles:A")
      XCTAssertEqual(try game.view.picture(Plan.PREVIEW).image.color(at: 0), Color5(0, 31, 0))
      try game.view.enter("Map block", 0)
      XCTAssertTrue(try game.view.list(Plan.PROBLEMS).entries.contains { $0.text.contains("is written over") })
      XCTAssertTrue(game.page.dirty)
      try game.page.save()
      XCTAssertEqual(try JsonText.load(path).objects("layers").first?.integer("screen_block"), 0)
      game.page.undo()
      XCTAssertEqual(try game.view.list(Plan.PROBLEMS).entries.map(\.text), ["No problems"])
   }

   func test_transitions_play_and_the_exit_is_told() throws
   {
      let game = try game_with_plan()
      try add("palettes", game)
      try game.view.pick("Palette", "palette:RED")
      try game.view.pick("Transition", "Going out")
      XCTAssertTrue(game.has_label("Call 1 of"))
      let bar = try XCTUnwrap(game.view.all.first { $0.key == Plan.FRAMES })
      try bar.enter("Frame", 100)
      XCTAssertEqual(try game.view.picture(Plan.PREVIEW).image.color(at: 0), Color5(0, 0, 0), "it ends in black")

      try game.view.pick("Going out", "A fade of its own")
      try game.view.enter("out to", 8)
      try game.view.enter("out banks", "bg")
      XCTAssertEqual(try game.view.picture(Plan.PREVIEW).image.color(at: 0), Color5(15, 0, 0))
      try game.view.pick("Leaves", "Another screen at once")
      try game.view.enter("Next screen", "map")
      XCTAssertTrue(try game.view.list(Plan.PROBLEMS).entries.contains { $0.text.contains("next screen 'map' is no " +
                                                                                          "plan") })
      try game.view.enter("Each frame", "tasks jump")
      XCTAssertEqual(game.host.asked.last?.contains("unknown steps jump"), true)
   }

   func test_a_plan_becomes_a_header() throws
   {
      let game = try game_with_plan()
      try add("windows", game)
      try game.view.enter("Name", "menu")
      try add("layers", game)
      game.host.answer(.text(game.path("menu_screen.h")))
      try game.view.press("Export C++...")
      let header = String(decoding: try Files.read(game.path("menu_screen.h")), as: UTF8.self)
      XCTAssertTrue(header.contains("namespace menu_screen\n{"))
      XCTAssertTrue(header.contains("kWindowWindow = {.bg = 0, .x = 1"))
      XCTAssertTrue(header.contains("kSteps[] = {screen::Step::Tasks, screen::Step::Fade};"))
   }
}
