import XCTest
@testable import TurquoiseCore

/// The tabs for text tables, fonts, text boxes and menus, used as a user does.
final class TextAssetsTests: XCTestCase
{
   private typealias Part = AssetsPage.Part
   private static let BOX = "text_box:BOX"

   private static let TEXTS = """
      "text:A": {"text": "one", "wrap": "original"}, "text:B": {"text": "a line too long", "wrap": "original"}
      """

   /// A game with a font, two tables in two languages, and a style.
   private func game() throws -> AssetGame
   {
      let table = { (language: String, texts: String) in
         "{\"schema\": \"capsule.texts/1\", \"language\": \"\(language)\", \"fonts\": {\"ui\": \"../ui.font.json\"}, " +
         "\"box\": {\"font\": \"ui\", \"width\": 40, \"lines\": 2}, \"texts\": {\(texts)}}"
      }
      let style: Json = ["key": .string(TextAssetsTests.BOX), "kind": "text_box", "font": "font:UI",
                         "window": ["x": 2, "y": 14, "width": 26, "height": 4, "lines": 2]]

      return try AssetGame([["key": "font:UI", "kind": "font", "font": "ui.font.json"], style],
                           more: [("text_tables", ["en/a.json"])])
      { game in
         try game.write("ui.font.json", AssetGame.font)
         try game.write("en/a.json", table("en", TextAssetsTests.TEXTS))
         try game.write("de/a.json", table("de", "\"text:A\": \"eins\""))
      }
   }

   func test_a_table_text_is_typed_fitted_and_saved() throws
   {
      let game = try game()
      try game.show(Part.TEXT_TABLES)
      let entries = try game.view.list(TextTablesPanel.Key.TEXTS).entries
      XCTAssertEqual(entries.map(\.id), ["text:A", "text:B"])
      XCTAssertEqual(entries.map { $0.style == .error }, [false, true])
      XCTAssertTrue(game.has_label("Fits the box."))
      XCTAssertEqual(try game.view.table(TextTablesPanel.Key.LINES).rows.map { $0[1].text }, ["12/40"])

      try game.view.list(TextTablesPanel.Key.TEXTS).select("text:B")
      XCTAssertTrue(game.has_label("1 lines are wider than the box"))
      try game.view.code(TextTablesPanel.Key.TEXT).commit("short\nnow")
      XCTAssertTrue(game.has_label("Fits the box."), "the text is checked while it is typed")
      try game.view.pick("Line breaks", "auto")
      XCTAssertTrue(game.has_label("0 lines wider"))
      XCTAssertTrue(game.has_label("Broken at spaces to fit the box."))

      try game.page.save()
      XCTAssertEqual(try JsonText.load(game.path("en/a.json")).child("texts")?.child("text:B")?.text("text"),
                     "short\nnow")
      game.page.undo()
      game.page.undo()
      XCTAssertEqual(try game.view.code(TextTablesPanel.Key.TEXT).text, "a line too long")
      XCTAssertNoThrow(try game.view.picture(TextTablesPanel.Key.PREVIEW))
   }

   func test_languages_stand_beside_each_other() throws
   {
      let game = try game()
      try game.show(Part.TEXT_TABLES)
      let grid = try game.view.table(TextTablesPanel.Key.LANGUAGES)
      XCTAssertEqual(grid.columns.map(\.title), ["Key", "de", "en (build)"])
      XCTAssertEqual(grid.rows.map { $0.map(\.text) },
                     [["text:A", "eins", "one"], ["text:B", TableLanguages.MISSING, "a line too long"]])
      try game.view.tick("Only what is missing", true)
      try game.view.table(TextTablesPanel.Key.LANGUAGES).select(0)
      XCTAssertEqual(try game.view.code(TextTablesPanel.Key.TEXT).text, "a line too long")

      game.host.answer(.text("text:C"))
      try game.view.press("Add...")
      XCTAssertEqual(try game.view.list(TextTablesPanel.Key.TEXTS).selected, "text:C")
      try game.view.enter("This table's language", "e n")
      XCTAssertEqual(game.host.asked.last?.contains("language code"), true, "a language is a code")
   }

   func test_a_glyph_is_painted_in_one_step() throws
   {
      let game = try game()
      try game.show(Part.FONTS)
      try game.view.gallery(FontsPanel.Key.GLYPHS).select("A")
      try game.view.pick("Paint", "Shadow")
      let picture = try game.view.picture(FontsPanel.Key.PIXELS)
      XCTAssertEqual(picture.frames, [CellArea(0, 0, 4, 8)])
      picture.on_event(.press(.left, x: 0, y: 0))
      try game.view.picture(FontsPanel.Key.PIXELS).on_event(.drag(x: 1, y: 0))
      try game.view.picture(FontsPanel.Key.PIXELS).on_event(.release)

      let font = try game.page.workspace!.font(game.path("ui.font.json"))
      XCTAssertEqual(font.data.child("glyphs")?.child("A")?.texts("rows").first, "22000000")
      XCTAssertEqual(game.page.undo_label, "Paint glyph")
      game.page.undo()
      XCTAssertEqual(font.data.child("glyphs")?.child("A")?.texts("rows").first, "00000000")

      try game.view.enter("Width", 7)
      try game.view.enter("Glyph height", 5)
      XCTAssertEqual(try game.view.picture(FontsPanel.Key.PIXELS).frames, [CellArea(0, 0, 7, 5)])

      // Texts are measured with the font as it is edited.
      try game.show(Part.TEXT_TABLES)
      try game.show(Part.FONTS)
      try game.view.gallery(FontsPanel.Key.GLYPHS).select("o")
      try game.view.enter("Width", 40)
      try game.show(Part.TEXT_TABLES)
      XCTAssertTrue(game.has_label("1 lines are wider than the box"))
   }

   func test_a_text_box_is_set_up_and_types() throws
   {
      let game = try game()
      try game.show(Part.TEXT_BOXES)
      XCTAssertTrue(game.has_label("The engine draws this box as shown."))
      XCTAssertTrue(game.has_label("Done at frame"))
      let slow = try XCTUnwrap(game.labels.first { $0.contains("Done at frame") })
      try game.view.enter("window frames_per_char", 0)
      XCTAssertNotEqual(game.labels.first { $0.contains("Done at frame") }, slow)

      try game.view.tick("Waiting glyph", true)
      XCTAssertEqual(try game.asset(TextAssetsTests.BOX).child("window")?.integer("arrow"), 0)
      try game.view.tick("The game loads these colors", true)
      game.host.answer(.text("#010203"))
      try game.view.picture(TextBoxesPanel.Key.COLORS).on_event(.press(.left, x: 17, y: 1))
      XCTAssertEqual(try game.asset(TextAssetsTests.BOX).texts("palette").first, "#010203")

      try game.view.enter("window width", 32)
      XCTAssertTrue(game.has_label("error: the window leaves the layer's 32x32 map"))
      game.page.undo()

      game.host.answer(.text("small"))
      try game.view.press("Copy...")
      XCTAssertEqual(try game.view.list(TextBoxesPanel.Key.STYLES).selected, "text_box:small")
      try game.view.pick("Text table", "en/a.json")
      try game.view.press("Give it this box")
      XCTAssertEqual(try game.page.workspace!.table(game.path("en/a.json")).data.child("box")?.integer("width"), 208)
   }

   func test_a_menu_runs_over_its_keys() throws
   {
      let game = try game()
      try game.show(Part.MENUS)
      try game.view.press("Give menu")
      try game.view.enter("Row height", 10)
      try game.view.enter("Keys", "down a")
      XCTAssertTrue(game.has_label("chose option 1"))
      try game.view.code(MenusPanel.Key.OPTIONS).commit("Yes\nNo\n")
      XCTAssertEqual(try game.view.code(MenusPanel.Key.OPTIONS).text, "Yes\nNo\n")
      try game.view.press("Up")
      XCTAssertEqual(try MenuPreview(game.asset(TextAssetsTests.BOX)).items, ["Yes", "No"])
      try game.view.enter("Keys", "b")
      XCTAssertTrue(game.has_label("1: cancel"))
      try game.view.tick("B", false)
      XCTAssertTrue(game.has_label("nothing happened"))
      try game.view.enter("Keys", "jump")
      XCTAssertEqual(game.host.asked.last?.contains("the keys are"), true)
      XCTAssertNoThrow(try game.view.picture(MenusPanel.Key.PREVIEW))
   }
}
