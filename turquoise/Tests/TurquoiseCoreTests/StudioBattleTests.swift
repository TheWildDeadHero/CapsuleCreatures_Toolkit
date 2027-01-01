import XCTest
@testable import TurquoiseCore

/// What the Battle page and the other pages of the Studio do for each other, on a game with a world, scripts, battle
/// data and a bestiary.
final class StudioBattleTests: XCTestCase
{
   private static let PROJECT: Json = [
      "schema": "capsule.project/1", "name": "Test Game", "rom": ["title": "TEST", "code": "CTST", "maker": "00"],
      "sources": [], "text": ["language": "en", "code_pages": ["en": "data/text/en.json"]],
      "maps": "data/world.json", "scripts": "data/scripts.json", "battle": "data/battle/battle.json",
      "bestiary": "data/bestiary.json"]

   private static let SCRIPTS: Json = ["schema": "capsule.scripts/1", "sources": ["main.cscript"],
                                       "battle": "battle/battle.json"]

   private static let SOURCE = """
      flag met;
      var walked : u8 permanent;
      script greet { set flag(met); }

      """

   private static let BESTIARY: Json = [
      "schema": "capsule.bestiary/1",
      "parameters": [["name": "rival", "kind": "species", "default": "Wisp"],
                     ["name": "prey", "kind": "list", "of": "species"], ["name": "note", "kind": "text"]],
      "entries": [["key": "wisp", "species": "Wisp"], ["key": "ember", "species": "Ember"]],
      "values": ["ember": ["prey": ["Wisp", "Ember", "Wisp"], "note": "Wisp"]],
      "functions": [["name": "study", "kind": "research", "tasks": [["name": "used", "move": "Nudge"]]]]]

   private let host = SilentHost()
   private var game: TestGame!
   private var studio: Studio!
   private var status: [String] = []

   private static let WORLD = "game/data/world.json"
   private static let BATTLE = "game/data/battle/battle.json"

   override func setUpWithError() throws
   {
      game = try TestGame()
      let machine: Json = [
         "ops": .array(JsonArray(ScriptMachineSample.OPERATIONS.enumerated().map {
            ["id": .int($0), "name": .string($1)]
         })),
         "enums": .array(JsonArray(ScriptMachineSample.KINDS.map { name, words in
            ["name": .string(name), "values": .array(JsonArray(words.map { ["word": .string($0)] }))]
         })),
         "constants": [["items": .array(JsonArray(ScriptMachineSample.CONSTANTS.map {
            ["name": .string($0), "value": .string($1)]
         }))]]]
      try JsonText.save(game.path("engine/" + ScriptMachine.MANIFEST), machine)

      for (name, text) in TestWorld.FILES
      {
         try game.write("game/data/\(name)", text)
      }

      let world = try game.json(StudioBattleTests.WORLD)
      world["battle"] = "battle/battle.json"
      world["object_kinds"] = ["rock", "tree"]
      try JsonText.save(game.path(StudioBattleTests.WORLD), .object(world))
      try JsonText.save(game.path("game/data/scripts.json"), StudioBattleTests.SCRIPTS)
      try JsonText.save(game.path("game/data/bestiary.json"), StudioBattleTests.BESTIARY)
      try game.write("game/data/main.cscript", StudioBattleTests.SOURCE)
      try JsonText.save(game.project, StudioBattleTests.PROJECT)
      try FileManager.default.createDirectory(atPath: game.path("game/data/battle"), withIntermediateDirectories: true)
      try fill(BattleProject.create(game.path(StudioBattleTests.BATTLE)))

      studio = Studio(shipped_engine: game.path("engine"))
      studio.host = host
      studio.plugins.threads = .at_once
      studio.on_status = { [unowned self] in status.append($0) }
      XCTAssertEqual(try studio.open(game.project), [])
   }

   private func fill(_ project: BattleProject) throws
   {
      try project.edit("Fill")
      {
         _ = try BattleEntries.add(project, "moves", "Nudge")
         _ = try BattleEntries.add(project, "species", "Wisp")
         _ = try BattleEntries.add(project, "species", "Ember")
         _ = try FieldEffectEdits.add(project, "calm")
         _ = try StepEffectEdits.add(project, "walk")
         try StepEffectEdits.set_script(project, "walk", "greet")
      }
      try project.save_all()
   }

   private var battle: BattleProject { studio.battle.project! }
   private var source: String { studio.scripts.project?.texts["main.cscript"] ?? "" }

   private func step_script() throws -> String?
   {
      return battle.data_of("step_effects").objects("step_effects").first?.text("script")
   }

   // -- scripts and battle data --------------------------------------------------------------------------------------

   private func rename(_ old: String, _ new: String) throws
   {
      host.answer(.text(old))
      host.answer(.text(new))
      try studio.scripts.view().press("Rename...")
   }

   func test_a_script_renamed_in_the_scripts_follows_into_the_open_battle_data() throws
   {
      studio.show_page("scripts")
      try rename("greet", "welcome")
      XCTAssertEqual(host.asked, ["Rename: Name to rename:", "Rename: New name for greet:"])
      XCTAssertTrue(source.contains("script welcome"))
      XCTAssertEqual(try step_script(), "welcome")
      XCTAssertEqual(battle.structure.undo_label, "Follow the scripts' rename of greet")
      XCTAssertEqual(status.last, "Renamed greet to welcome in 2 place(s), 1 of them in the battle data")
      XCTAssertTrue(studio.battle.dirty)
      battle.structure.undo()
      XCTAssertEqual(try step_script(), "greet")
   }

   func test_a_script_renamed_while_no_battle_data_is_open_follows_into_its_files() throws
   {
      studio.battle.close()
      try rename("greet", "welcome")
      XCTAssertTrue(try game.json("game/data/battle/structure.json").objects("step_effects")[0].text("script")
         == "welcome")
   }

   func test_a_refused_rename_changes_nothing() throws
   {
      try rename("greet", "met")
      XCTAssertTrue(source.contains("script greet"))
      XCTAssertEqual(try step_script(), "greet")
   }

   func test_a_rename_in_the_battle_data_follows_into_the_scripts_as_they_are_typed() throws
   {
      // The small engine knows no field effects, so this is an error; following a rename doesn't mind.
      let text = source + "script rest { field_effect start calm 20; } // typed\n"
      try studio.scripts.view().code(ScriptsPage.Key.SOURCE + "main.cscript").commit(text)
      try battle.edit("Rename effect") { _ = try FieldEffectEdits.rename(battle, "calm", to: "quiet") }
      XCTAssertTrue(source.contains("start quiet 20"))
      XCTAssertTrue(source.contains("// typed"))
      XCTAssertTrue(studio.scripts.dirty)

      // Typing since the rename outlasts taking it back.
      try studio.scripts.view().code(ScriptsPage.Key.SOURCE + "main.cscript")
         .commit(source.replacingOccurrences(of: "// typed", with: "// again"))
      battle.structure.undo()
      XCTAssertTrue(source.contains("start calm 20"))
      XCTAssertTrue(source.contains("// again"))
      battle.structure.redo()
      XCTAssertTrue(source.contains("start quiet 20"))

      // A step that is refused after the scripts followed takes that back too.
      XCTAssertThrowsError(try battle.edit("Refused")
      {
         _ = try FieldEffectEdits.rename(battle, "quiet", to: "still")
         throw DocumentError("no")
      })
      XCTAssertTrue(source.contains("start quiet 20"))

      try studio.save_all()
      XCTAssertTrue(try Files.text(game.path("game/data/main.cscript")).contains("start quiet 20"))
      XCTAssertFalse(studio.dirty)
   }

   func test_scripts_are_checked_with_the_unsaved_battle_data() throws
   {
      try battle.edit("Break") { battle.structure.data["field_effects"] = [["name": 7]] }
      studio.show_page("scripts")
      XCTAssertEqual(studio.scripts.check?.diagnostics.contains { $0.message.contains("field effects") }, true,
                     "\(studio.scripts.check?.diagnostics.map(\.message) ?? [])")
   }

   // -- the bestiary ------------------------------------------------------------------------------------------------

   func test_renames_follow_into_the_bestiary() throws
   {
      XCTAssertEqual(try BattleReferences.users(battle, "species", "Wisp"),
                     ["bestiary.json: entry wisp", "bestiary.json: parameter rival default",
                      "bestiary.json: ember prey"])
      XCTAssertThrowsError(try battle.edit("Delete") { try BattleEntries.remove(battle, "moves", "Nudge") })

      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "species", "Wisp", to: "Glow") }
      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "moves", "Nudge", to: "Push") }
      XCTAssertTrue(studio.dirty)
      try studio.save_all()
      let data = try game.json("game/data/bestiary.json")
      XCTAssertEqual(data.objects("entries").map { $0.text("species") }, ["Glow", "Ember"])
      XCTAssertEqual(data.child("values")?.child("ember")?.texts("prey"), ["Glow", "Ember", "Glow"])
      XCTAssertEqual(data.child("values")?.child("ember")?.text("note"), "Wisp")
      XCTAssertEqual(data.objects("parameters")[0].text("default"), "Glow")
      XCTAssertEqual(data.objects("functions")[0].objects("tasks")[0].text("move"), "Push")

      battle.battle.undo()
      battle.battle.undo()
      try studio.save_all()
      XCTAssertEqual(try game.json("game/data/bestiary.json"), StudioBattleTests.BESTIARY.object)
   }

   // -- the world -----------------------------------------------------------------------------------------------------

   func test_encounters_offer_the_species_of_the_open_battle_data() throws
   {
      let world = try XCTUnwrap(studio.world.session?.world)
      try battle.edit("New") { _ = try BattleEntries.add(battle, "species", "Spark") }
      XCTAssertEqual(try EncounterEdits.species(world).names, ["Wisp", "Ember", "Spark"])
      studio.battle.close()
      XCTAssertEqual(try EncounterEdits.species(world).names, ["Wisp", "Ember"])
   }

   func test_the_worlds_renames_follow_into_the_open_battle_data() throws
   {
      let world = try XCTUnwrap(studio.world.session?.world)
      let action: Json = ["name": "smash", "target": ["object": "rock"], "script": "greet"]
      try battle.edit("Action") { battle.structure.data["field_actions"] = [action] }
      XCTAssertEqual(BattleTargets.users(world.file.path, "object_kinds", "rock", in: battle), ["field action smash"])
      try world.file.edit("Rename") { world.file.data["object_kinds"] = ["boulder", "tree"] }
      try studio.save_all()
      XCTAssertEqual(battle.structure.data.objects("field_actions")[0].child("target")?.text("object"), "boulder")
      XCTAssertEqual(try game.json("game/data/battle/structure.json").objects("field_actions")[0].child("target")?
                        .text("object"), "boulder")
      XCTAssertFalse(studio.dirty)
   }

   // -- the page itself ---------------------------------------------------------------------------------------------

   private func choose(_ entry: String) throws
   {
      let entries = studio.battle.menus[0].entries
      try XCTUnwrap(entries.first { $0.label == entry }?.click)()
   }

   func test_a_page_saves_its_file_and_what_changed_with_it() throws
   {
      studio.show_page("battle")
      try battle.edit("Names") { battle.battle.data["id"] = "other" }
      try battle.edit_ruleset("Rules") { battle.ruleset.data["note"] = "x" }
      try battle.edit("Rename") { _ = try BattleEntries.rename(battle, "species", "Wisp", to: "Glow") }
      try choose("Save This Page's File")
      XCTAssertEqual(status.last, "Saved battle.json, bestiary.json")
      XCTAssertFalse(battle.battle.dirty)
      XCTAssertTrue(battle.ruleset.dirty)
   }

   func test_other_battle_data_takes_the_place_of_the_open_one() throws
   {
      studio.show_page("battle")
      let (old, other) = (battle, game.path("other/battle.json"))
      try battle.edit("New") { _ = try BattleEntries.add(battle, "species", "Spark") }

      // Cancelled; then data that does not open leaves what is there.
      try choose("Open Battle Data…")
      XCTAssertTrue(battle === old)
      try game.write("other/battle.json", "{}")
      host.answer(.save(.discard))
      host.answer(.text(other))
      try choose("Open Battle Data…")
      XCTAssertTrue(battle === old)
      XCTAssertEqual(host.asked.last?.hasPrefix("Open battle data: "), true)

      try FileManager.default.removeItem(atPath: other)
      _ = try BattleProject.create(other)
      host.answer(.save(.save))
      host.answer(.text(other))
      try choose("Open Battle Data…")
      XCTAssertEqual(battle.battle.path, Files.real_path(other))
      XCTAssertEqual(try game.json(StudioBattleTests.BATTLE).objects("species").count, 3)

      host.answer(.form { [unowned self] form in try form.view().enter("Folder", game.path("made")) })
      try choose("New Battle Data…")
      XCTAssertEqual(battle.battle.path, Files.real_path(game.path("made/battle.json")))
      XCTAssertTrue(studio.page === studio.battle)
   }

   func test_the_navigator_and_the_code_page() throws
   {
      let entries = { try self.studio.battle.view().list(BattlePage.Key.PAGES).entries }
      XCTAssertEqual(try entries()[0].entries[0].tip, "Edits battle.json")
      XCTAssertEqual(try entries()[0].entries.map(\.id), ["species", "moves", "types", "parties", "presenters",
                                                          "passives_items", "test_save", "messages", "data"])
      XCTAssertTrue(studio.battle.show_page("data"))
      XCTAssertTrue(studio.battle.show_group(.content))
      XCTAssertEqual(try studio.battle.view().list(BattlePage.Key.PAGES).selected, "species")
      studio.battle.show_code_page()
      XCTAssertTrue(studio.page === studio.project)
   }
}
