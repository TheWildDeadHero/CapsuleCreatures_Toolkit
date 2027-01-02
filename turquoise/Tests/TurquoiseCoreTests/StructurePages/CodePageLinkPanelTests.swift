import XCTest
@testable import TurquoiseCore

/// The page that leads from the battle data to the project's code page.
final class CodePageLinkPanelTests: StructurePageCase
{
   override var id: String { "text" }

   func test_outside_a_game()
   {
      XCTAssertTrue(shows("is not inside a game"))
      XCTAssertThrowsError(try view.press("Open the code page"))
      XCTAssertNoThrow(try view.press("Check again"))
      XCTAssertNil(page.undo_label)
   }

   func test_in_a_game() throws
   {
      let game = try TestGame()
      let battle = game.path("game/data/battle")
      try FileManager.default.createDirectory(atPath: Files.folder(of: battle), withIntermediateDirectories: true)
      try FileManager.default.copyItem(atPath: folder, toPath: battle)
      let project = try game.json("game/reference/project.json")
      project["battle"] = "data/battle/battle.json"
      try game.write("game/reference/project.json", JsonText.format(.object(project)))

      let studio = Studio(shipped_engine: game.path("engine"))
      studio.host = host
      _ = try studio.open(game.project)
      try studio.battle.open(Files.join(battle, "battle.json"))
      studio.show_page(studio.battle.id)
      XCTAssertTrue(studio.battle.show_page(id))
      let shown = studio.battle.view().all.compactMap(\.label)
      XCTAssertTrue(shown.contains { $0.contains("Test Game") && $0.contains("en.json") }, "\(shown)")

      try studio.battle.view().press("Check again")
      try studio.battle.view().press("Open the code page")
      XCTAssertTrue(studio.page === studio.project)
      XCTAssertEqual(studio.project.part, ProjectPage.Part.CODE_PAGE)
   }
}
