import XCTest
@testable import TurquoiseCore

/// The Bestiary page beside the other pages of a game: new bestiaries, saving, what it reads of them and what it
/// follows.
final class BestiaryGameTests: XCTestCase
{
   private typealias File = TestBestiary.File

   // -- a new bestiary -----------------------------------------------------------------------------------------------

   func test_a_new_bestiary_is_one_undo_step() throws
   {
      let game = try TestBestiary(has_bestiary: false)
      XCTAssertNil(game.page.bestiary)
      XCTAssertTrue(game.labels.contains { $0.contains("The game names no bestiary") })
      try game.view.press("New bestiary...")
      XCTAssertEqual(game.bestiary.entry_keys, ["wisp", "ember"])
      XCTAssertEqual(game.bestiary.dex_names, [BestiaryCreation.DEX])
      XCTAssertNotNil(game.bestiary.function(.habitat))
      XCTAssertNil(game.bestiary.error)
      XCTAssertFalse(Files.exists(game.path(File.BESTIARY)))
      XCTAssertEqual(game.page.undo_label, BestiaryCreation.LABEL)

      game.page.undo()
      XCTAssertNil(game.page.bestiary)
      try game.studio.save_all()
      XCTAssertFalse(Files.exists(game.path(File.BESTIARY)))
      XCTAssertEqual(game.page.redo_label, BestiaryCreation.LABEL)
      game.page.redo()
      try game.bestiary.add_entry("spark")
      XCTAssertEqual(game.page.undo_label, "Add entry spark")
      try game.studio.save_all()
      XCTAssertEqual(try game.json(File.PROJECT).text("bestiary"), File.BESTIARY)
      XCTAssertEqual(try game.json(File.BESTIARY).objects("entries").count, 3)
      XCTAssertFalse(game.studio.dirty)
   }

   func test_a_new_bestiary_does_not_replace_a_file() throws
   {
      let game = try TestBestiary(has_bestiary: false) { try $0.write(File.BESTIARY, "{}") }
      try game.view.press("New bestiary...")
      XCTAssertNil(game.page.bestiary)
      XCTAssertEqual(game.host.asked.last, "New bestiary: data/bestiary.json exists already")
   }

   func test_a_game_without_battle_data_gets_an_empty_entry() throws
   {
      let game = try TestBestiary(has_bestiary: false) { game in
         let project = try game.json(File.PROJECT)
         project.remove("battle")
         project.remove("maps")
         try JsonText.save(game.path(File.PROJECT), .object(project))
      }
      try game.view.press("New bestiary...")
      XCTAssertEqual(game.bestiary.entry_keys, ["entry_1"])
      XCTAssertNil(game.bestiary.function(.habitat))
      XCTAssertNil(game.bestiary.error)
      XCTAssertTrue(game.labels.contains { $0.contains("(no battle data)") })
      try game.view.press("Add habitat function")
      XCTAssertNil(game.bestiary.function(.habitat))
   }

   func test_no_game() throws
   {
      let page = BestiaryPage()
      XCTAssertTrue(page.view().all.contains { $0.label == "No game is open: a bestiary belongs to a game." })
      XCTAssertThrowsError(try page.view().press("New bestiary..."))
   }

   // -- files --------------------------------------------------------------------------------------------------------

   func test_saving_and_undo() throws
   {
      let game = try TestBestiary()
      XCTAssertEqual(game.studio.shown_file(of: game.page), File.BESTIARY)
      try game.bestiary.set_value("wisp", "height", 9)
      XCTAssertTrue(game.page.dirty)
      XCTAssertEqual(game.page.unsaved.map(\.path), [Files.real_path(game.path(File.BESTIARY))])
      XCTAssertTrue(try game.page.document(at: game.path(File.BESTIARY)) === game.bestiary.file)
      XCTAssertNil(try game.page.document(at: game.path(File.WORLD)))
      game.page.undo()
      XCTAssertEqual(game.bestiary.values("wisp")["height"], 7)
      game.page.redo()
      try game.page.save()
      XCTAssertEqual(game.status, "Saved bestiary.json")
      XCTAssertFalse(game.page.dirty)
      XCTAssertEqual(try game.json(File.BESTIARY).child("values")?.child("wisp")?["height"], 9)
   }

   func test_a_bestiary_opened_by_itself() throws
   {
      let game = try TestBestiary()
      let studio = Studio(shipped_engine: game.game.path("engine"))
      try studio.open(game.path(File.BESTIARY))
      XCTAssertTrue(studio.page === studio.bestiary)
      XCTAssertEqual(studio.bestiary.bestiary?.entry_keys, TestBestiary.KEYS)
      XCTAssertNil(studio.bestiary.bestiary?.error)
   }

   func test_a_bestiary_that_is_missing() throws
   {
      let game = try TestBestiary(has_bestiary: false) { game in
         let project = try game.json(File.PROJECT)
         project["bestiary"] = "data/gone.json"
         try JsonText.save(game.path(File.PROJECT), .object(project))
      }
      XCTAssertNil(game.page.bestiary)
      XCTAssertTrue(game.labels.contains { $0.contains("gone.json does not exist") }, "\(game.labels)")
      XCTAssertThrowsError(try game.view.press("New bestiary..."))
   }

   // -- the other pages ----------------------------------------------------------------------------------------------

   func test_it_reads_the_other_pages_unsaved_changes() throws
   {
      let game = try TestBestiary()
      let world = try XCTUnwrap(game.studio.world.session?.world)
      let meadow = try XCTUnwrap(try EncounterEdits.file(world, of: "meadow"))
      try meadow.edit("Entry") { meadow.data.objects("tables")[0].array("entries")?.items.removeFirst() }
      XCTAssertEqual(try game.bestiary.habitat("wisp")?.records.map(\.area), ["depths"])
      try world.file.edit("Maps") { world.file.data.child("maps")?["tower"] = "maps/house.json" }
      XCTAssertEqual(game.bestiary.map_names, TestBestiary.MAPS + ["tower"])
      let battle = try XCTUnwrap(game.studio.battle.project)
      try battle.edit("Add") { _ = try BattleEntries.add(battle, "species", "Spark") }
      XCTAssertEqual(try game.bestiary.species_names(), ["Wisp", "Ember", "Spark"])
      XCTAssertEqual(try game.bestiary.fill_entries(), ["spark"])
   }

   func test_renames_of_battle_data_follow() throws
   {
      let game = try TestBestiary()
      try game.bestiary.add_task("nudges", {
         var task = Bestiary.TaskChange()
         (task.event, task.counter, task.steps, task.move) = ("move_used", "beaten", [1], "Nudge")
         task.points = 5
         return task
      }())
      let battle = try XCTUnwrap(game.studio.battle.project)
      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "species", "Ember", to: "Cinder") }
      XCTAssertEqual(try game.bestiary.entry("ember").text("species"), "Cinder")
      XCTAssertEqual(game.bestiary.values("wisp")["rival"], "Cinder")
      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "moves", "Nudge", to: "Shove") }
      XCTAssertEqual(try game.bestiary.task("nudges").text("move"), "Shove")
      battle.battle.undo()
      XCTAssertEqual(try game.bestiary.task("nudges").text("move"), "Nudge")
      battle.battle.undo()
      XCTAssertEqual(try game.bestiary.entry("ember").text("species"), "Ember")
   }

   func test_renames_on_the_world_page_follow() throws
   {
      let game = try TestBestiary()
      try game.bestiary.change("Scope") { $0.objects("dexes")[1]["scope"] = ["region": "north"] }
      let world = game.studio.world
      game.studio.show_page(world.id)
      try world.view().show_tab(WorldPage.Part.REGIONS)
      try world.view().list(RegionsPanel.TREE).select("region north")
      game.host.answer(.text("frost"))
      try world.view().press("Rename...")
      XCTAssertEqual(try game.bestiary.dex("valley")["scope"], ["region": "frost"])
      XCTAssertNil(game.bestiary.error)
      world.undo()
      XCTAssertEqual(try game.bestiary.dex("valley")["scope"], ["region": "north"])

      try game.page.follow(.map, "meadow", "lea")
      XCTAssertEqual(try game.bestiary.area("fields").texts("maps"), ["lea"])
   }
}
