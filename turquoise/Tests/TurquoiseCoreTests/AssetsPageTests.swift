import XCTest
@testable import TurquoiseCore

/// The tabs for sprites, texts, credits and the manifest itself, used as a user does.
final class AssetsPageTests: XCTestCase
{
   private typealias Part = AssetsPage.Part
   private static let HERO = "sprite:HERO"

   private func picture(_ game: AssetGame, _ name: String, _ color: Color8) throws -> String
   {
      let path = game.path(name)
      try PngFile.write(path, PixelImage(w: 16, h: 16, fill: color))
      return path
   }

   func test_a_sprite_is_made_from_images_and_its_steps_are_changed() throws
   {
      let game = try AssetGame()
      let paths = [try picture(game, "walk_10.png", Color8(0, 0, 255)),
                   try picture(game, "walk_2.png", Color8(255, 0, 0))]
      game.host.answer(.text(paths.joined(separator: "\n")))
      game.host.answer(.form { form in
         XCTAssertEqual(try AssetsPageTests.text(form.view(), "Sprite key"), "sprite:WALK")
         try form.view().enter("Sprite key", AssetsPageTests.HERO)
         try form.view().enter("Each frame shows for", 5)
      })
      try game.view.press("From images...")

      let sprite = try game.asset(AssetsPageTests.HERO)
      XCTAssertEqual(sprite.objects("frames").count, 2)
      XCTAssertTrue(sprite.objects("frames").first?.text("image")?.contains("walk") == true)
      XCTAssertEqual(game.page.undo_label, "New sprite from images")

      game.host.run_waiting()
      let steps = try game.view.table(AnimationPanel.Key.STEPS)
      XCTAssertEqual(steps.rows.map { $0[1].text }, ["5", "5"])
      XCTAssertEqual(steps.rows[0][0].image?.color(at: 0), Color5(31, 0, 0), "walk_2 comes before walk_10")
      XCTAssertTrue(game.has_label("1 assets · all compile"))

      steps.commit(1, 1, "12")
      try game.view.table(AnimationPanel.Key.STEPS).commit(1, 3, "horizontal")
      try game.view.table(AnimationPanel.Key.STEPS).pick?([1])
      try game.view.press("Duplicate")
      XCTAssertEqual(try game.view.table(AnimationPanel.Key.STEPS).rows.map { $0[3].text },
                     ["none", "horizontal", "horizontal"])

      steps.commit(0, 1, "0")
      XCTAssertEqual(try game.view.table(AnimationPanel.Key.STEPS).rows[0][1].text, "5")
      game.page.undo()
      XCTAssertEqual(try game.view.table(AnimationPanel.Key.STEPS).rows.count, 2)

      try game.view.press("Play")
      XCTAssertNotNil(try? game.view.picture(SpritePlayer.PICTURE))
      try game.view.press("Pause")
      try game.page.save()
      XCTAssertTrue(Files.exists(game.path(try XCTUnwrap(sprite.objects("frames").first?.text("image")))))
      XCTAssertFalse(game.page.dirty)
   }

   private static func text(_ node: Node, _ label: String) throws -> String
   {
      for case .text_field(let field) in node.all.map(\.kind) where field.label == label
      {
         return field.value
      }

      throw DocumentError("no field \(label)")
   }

   func test_a_direction_grid_gets_a_row_and_an_animation() throws
   {
      let game = try AssetGame()
      game.host.answer(.text("sprite:NPC"))
      try game.view.press("New direction grid...")
      XCTAssertEqual(try game.view.table(GridPanel.Key.CELLS).rows.map { $0[0].text }, GridEdits.NEW_ROWS)

      try game.view.table(GridPanel.Key.CELLS).select(0)
      game.host.answer(.text("wave"))
      try game.view.press("Add row...")
      XCTAssertEqual(try game.asset("sprite:NPC").texts("rows").last, "wave")

      let count = try game.view.list(GridPanel.Key.ANIMATIONS).entries.count
      try game.view.press("Add")
      try game.view.enter("Rows", "wave, stand")
      try game.view.tick("A duration per row", true)
      try game.view.enter("Durations", "3")
      let added = try XCTUnwrap(game.asset("sprite:NPC").objects("animations").last)
      XCTAssertEqual(try game.view.list(GridPanel.Key.ANIMATIONS).entries.count, count + 1)
      XCTAssertEqual(added.texts("rows"), ["wave", "stand"])
      XCTAssertEqual(added.array("durations")?.integers.count, 2)
      XCTAssertNoThrow(try game.view.picture("walk down"))
   }

   func test_a_typed_text_is_one_step_and_missing_characters_are_told() throws
   {
      let game = try AssetGame([["key": "text:HI", "kind": "text", "text": "Hi"],
                                ["key": "text:CREDITS HEAD 01", "kind": "text", "text": "MADE BY"]])
      try game.show(Part.TEXT)
      XCTAssertEqual(try game.view.list(TextsPanel.Key.LIST).entries.map(\.id), ["text:HI"])
      try game.view.code(TextsPanel.Key.TEXT).commit("Hi y")
      try game.view.code(TextsPanel.Key.TEXT).commit("Hi you é")
      XCTAssertEqual(try game.asset("text:HI").text("text"), "Hi")
      XCTAssertTrue(game.has_label("error: not in the code page"))
      XCTAssertEqual(try game.view.code(TextsPanel.Key.TEXT).color("é a").map(\.kind), [.problem])

      try game.page.save()
      XCTAssertEqual(try game.asset("text:HI").text("text"), "Hi you é")
      game.page.undo()
      XCTAssertEqual(try game.asset("text:HI").text("text"), "Hi")
      XCTAssertNoThrow(try game.view.picture(TextsPanel.Key.PREVIEW))
   }

   func test_credits_are_written_added_and_moved() throws
   {
      let game = try AssetGame([["key": "text:CREDITS HEAD 01", "kind": "text", "text": "MADE BY"]])
      try game.show(Part.CREDITS)
      try game.view.code(CreditsPanel.Key.NAMES).commit("Someone")
      game.page.host.later(0) {}.cancel()
      try game.view.press("Add page")
      try game.view.enter("Heading", "MUSIC")
      XCTAssertEqual(try game.asset("text:CREDITS NAMES 01").text("text"), "Someone")
      XCTAssertEqual(try game.asset("text:CREDITS HEAD 02").text("text"), "MUSIC")
      try game.view.press("Up")
      XCTAssertEqual(try game.asset("text:CREDITS HEAD 01").text("text"), "MUSIC")

      game.host.answer(.text(game.path("credits.txt")))
      try game.view.press("Export .txt...")
      XCTAssertEqual(String(decoding: try Files.read(game.path("credits.txt")), as: UTF8.self),
                     "MUSIC\nName\n\nMADE BY\nSomeone\n")
   }

   func test_tables_are_added_and_the_language_is_chosen() throws
   {
      let table = { (language: String, texts: String) in
         "{\"schema\": \"capsule.texts/1\", \"language\": \"\(language)\", \"texts\": {\(texts)}}"
      }
      let game = try AssetGame
      { game in
         try game.write("en/a.json", table("en", "\"text:A\": \"a\", \"text:B\": \"b\""))
         try game.write("fr/a.json", table("fr", "\"text:A\": \"a\""))
      }
      try game.show(Part.MANIFEST)
      game.host.answer(.text(game.path("en/a.json")))
      try game.view.press("add text_tables")
      XCTAssertEqual(game.data.texts("text_tables"), ["en/a.json"])
      XCTAssertTrue(game.has_label("1 tables listed, 1 translations beside them"))
      XCTAssertTrue(game.has_label("fr lacks 1 keys"))

      game.host.answer(.text(game.path("fr/a.json")))
      try game.view.press("add text_tables")
      XCTAssertTrue(game.has_label("error: text_tables of several languages"))
      try game.view.pick("Build language", "fr")
      try game.view.pick("Fallback language", "en")
      XCTAssertTrue(game.has_label("(1 from the fallback en)"))
      try game.view.press("Check")
      XCTAssertTrue(game.has_label("Compiles: 2 assets"))
   }

   func test_other_files_are_shown_and_save_as_brings_the_images() throws
   {
      let game = try AssetGame
      { game in try game.write("other.json", "{\"schema\": \"x/1\", \"list\": " +
                                             "[\((0..<450).map(String.init).joined(separator: ","))]}") }
      let menu = { (label: String) in
         try XCTUnwrap(game.page.menus[0].entries.first { $0.label == label }?.click)()
      }
      game.host.answer(.text(game.path("other.json")))
      try menu("Open Asset Manifest…")
      XCTAssertTrue(game.has_label("no studio editor"))
      try game.view.table(DataViewPanel.ENTRIES).activate(1)
      XCTAssertEqual(try game.view.table(DataViewPanel.ENTRIES).rows.map { $0[0].text },
                     ["[0-199]", "[200-399]", "[400-449]"])
      try game.view.table(DataViewPanel.ENTRIES).activate(2)
      XCTAssertEqual(try game.view.table(DataViewPanel.ENTRIES).rows.count, 50)
      try game.view.press("Close")

      game.host.answer(.text(try picture(game, "a.png", Color8(255, 0, 0))))
      game.host.answer(.form { _ in })
      try game.view.press("From images...")
      try game.page.save()
      game.host.answer(.text(game.path("copy/assets.json")))
      try menu("Save Asset Manifest As…")
      XCTAssertEqual(game.page.file, game.path("copy/assets.json"))
      let image = try XCTUnwrap(game.asset("sprite:A").objects("frames").first?.text("image"))
      XCTAssertTrue(Files.exists(game.path("copy/" + image)))
      XCTAssertEqual(game.page.undo_label, "New sprite from images")
   }
}
