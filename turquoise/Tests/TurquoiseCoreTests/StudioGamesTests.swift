import XCTest
@testable import TurquoiseCore

/// Making, opening and closing games: the start page, the forms, a game's world, and maps from other worlds.
final class StudioGamesTests: XCTestCase
{
   private var game: TestGame!
   private var studio: Studio!
   private var host: SilentHost!
   private var status = ""

   override func setUpWithError() throws
   {
      game = try TestGame()
      studio = Studio(shipped_engine: game.path("engine"))
      host = SilentHost()
      studio.host = host
      studio.on_status = { [unowned self] in status = $0 }
   }

   private func new_form(_ folder: String, _ name: String? = nil) -> SilentHost.Answer
   {
      return .form { form in
         try form.view().enter("Folder", folder)
         try name.map { try form.view().enter("Name", $0) }
      }
   }

   private func make_game(_ folder: String = "new") throws
   {
      host.answer(new_form(game.path(folder), "My game"))
      try studio.front.view().press("New game...")
   }

   func test_start_page() throws
   {
      XCTAssertEqual(studio.window_title, Studio.NAME)
      XCTAssertTrue(studio.front !== studio.page)
      host.answer(.text(game.project))
      try studio.front.view().press("Open project...")
      XCTAssertEqual(studio.file, game.project)
      XCTAssertEqual(studio.settings.recent_files, [game.project])
      XCTAssertEqual(studio.window_title, "Test Game - Project - \(Studio.NAME)")
      XCTAssertEqual(studio.shown_file(of: studio.project), "reference/project.json")
      XCTAssertEqual(studio.shown_file(of: studio.world), "nothing open")

      let next = Studio(shipped_engine: game.path("engine"), settings: studio.settings)
      try next.front.view().list(StartPanel.RECENT).select(game.project)
      try next.front.view().press("Open selected")
      XCTAssertEqual(next.file, game.project)
      let last = Studio(settings: studio.settings)
      try last.front.view().press("Clear the list")
      XCTAssertThrowsError(try last.front.view().list(StartPanel.RECENT))
      try last.front.view().press(StartPanel.SKIP)
      XCTAssertTrue(last.front === last.page)
      XCTAssertNoThrow(try last.front.view().press("Open project..."))
   }

   func test_new_game() throws
   {
      try make_game()
      XCTAssertEqual(host.asked.filter { !$0.hasPrefix("New game") }, [])
      XCTAssertEqual(studio.file, game.path("new/reference/project.json"))
      XCTAssertEqual(try game.json("new/reference/project.json").text("name"), "My_game")
      XCTAssertTrue(studio.page === studio.world)
      XCTAssertEqual(studio.world.session?.map_name, "start")
      XCTAssertTrue(status.hasPrefix("New game: the world starts on the map start"))
   }

   func test_new_game_refused() throws
   {
      try game.write("full/x.txt", "x")
      host.answer(new_form(game.path("full")))
      host.answer(.form { form in
         XCTAssertTrue(form.view().all.contains { $0.label?.contains("is not an empty folder") == true })
         throw DocumentError("given up")
      })
      try studio.front.view().press("New game...")
      XCTAssertNil(studio.file)
   }

   func test_new_battle_data() throws
   {
      host.answer(.form { [game] form in
         XCTAssertThrowsError(try form.view().enter("Name", "x"))
         try form.view().tick("Logic", false)
         try form.view().enter("Folder", game!.path("battle"))
      })
      studio.new_battle_data()
      XCTAssertEqual(status, "New battle data: \(game.path("battle/battle.json"))")
      XCTAssertFalse(Files.exists(game.path("battle/ruleset.json")))
   }

   private func write_sample() throws
   {
      try game.write("engine/apps/demo/sample.json", """
         {"schema": "capsule.sample/1", "id": "demo", "name": "Demo", "description": "Shows it", "version": 1}
         """)
      try game.write("engine/apps/demo/reference/project.json",
                     "{\"schema\": \"capsule.project/1\", \"name\": \"demo\", \"exclude\": \"reference/exclude.json\"}")
      try game.write("engine/apps/demo/reference/exclude.json", """
         {"schema": "capsule.exclude/1", "game": "demo", "modules": [{"name": "seq", "reason": "no intro"}],
          "effect_ops": [{"name": "Damage", "reason": "unused"}]}
         """)
   }

   func test_sample() throws
   {
      // Without it the samples would come from an engine beside the toolkit, where there is one.
      setenv("CAPSULE_ENGINE", game.path("engine"), 1)
      defer { unsetenv("CAPSULE_ENGINE") }

      try write_sample()
      host.answer(new_form(game.path("copy")))
      try studio.front.view().press("Open a sample...")
      XCTAssertEqual(studio.file, game.path("copy/reference/project.json"))
      XCTAssertTrue(status.hasPrefix("Open a sample: copied Demo into \(game.path("copy"))"), status)

      // The copy may use every effect part, whatever the sample leaves out.
      let excluded = try game.json("copy/reference/exclude.json")
      XCTAssertEqual(excluded.array("modules")?.count, 1)
      XCTAssertEqual(excluded.array("effect_ops")?.count, 0)
   }

   // -- worlds -------------------------------------------------------------------------------------------------------

   func test_create_world() throws
   {
      XCTAssertTrue(studio.open_game(game.project))
      studio.show_page("world")
      try studio.world.view().press("Create a new world")
      XCTAssertEqual(try game.json("game/reference/project.json").text("maps"), "data/world.json")
      XCTAssertNotNil(studio.world.session)
      XCTAssertTrue(status.hasPrefix("Create a new world: new empty world data/world.json"), status)
   }

   func test_add_world_from_elsewhere() throws
   {
      try make_game()
      XCTAssertTrue(studio.open_game(game.project))
      studio.show_page("world")
      host.answer(.text("World file..."))
      host.answer(.text(game.path("new/data/world.json")))
      host.answer(.form { form in
         XCTAssertTrue(form.view().all.contains { $0.label?.contains("map start: imported") == true })
      })
      try studio.world.view().press("Add an existing world...")
      XCTAssertEqual(studio.world.session?.world.map_names, ["start"])
      XCTAssertEqual(try game.json("game/reference/project.json").text("maps"), "data/world.json")

      host.answer(.text("World file..."))
      host.answer(.text(game.path("game/data/world.json")))
      studio.add_world()
      XCTAssertEqual(status, "The game names this world already (data/world.json)")
   }

   func test_import_maps() throws
   {
      try make_game()
      try make_game_beside()
      host.answer(.text(game.path("new/data/world.json")))
      host.answer(.form { form in try form.view().list(ImportForm.MAPS).tick?("start", true) })
      let entry = try XCTUnwrap(studio.world.menus.first?.entries.first)
      XCTAssertTrue(entry.is_enabled)
      entry.click?()
      XCTAssertEqual(studio.world.session?.world.map_names, ["start", "start_2"])
      XCTAssertTrue(studio.dirty)
      XCTAssertTrue(status.hasPrefix("imported: map start as start_2"), status)
   }

   private func make_game_beside() throws
   {
      host.answer(new_form(game.path("other")))
      studio.new_game()
      XCTAssertEqual(studio.file, game.path("other/reference/project.json"))
   }

   // -- closing ------------------------------------------------------------------------------------------------------

   func test_unsaved_changes_are_asked_about() throws
   {
      try make_game()
      try studio.world.session?.world.file.edit("Change") { studio.world.session?.world.file.data["note"] = "x" }
      studio.show_page("project")
      XCTAssertFalse(studio.can_close())
      XCTAssertTrue(studio.page === studio.world)
      host.answer(.save(.save))
      XCTAssertTrue(studio.can_close())
      XCTAssertFalse(studio.dirty)
      XCTAssertEqual(try game.json("new/data/world.json").text("note"), "x")
   }

   func test_game_that_is_no_text() throws
   {
      try Files.write(game.path("game/data/odd.json"), [0xFF, 0xFE])
      XCTAssertFalse(studio.open_game(game.project))
      XCTAssertTrue(host.asked.last?.contains("data/odd.json: cannot read") == true)
      XCTAssertNil(studio.file)
   }
}
