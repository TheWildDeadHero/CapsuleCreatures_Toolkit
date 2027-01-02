import XCTest
@testable import TurquoiseCore

/// Uses the Project page as a user does, on a small game.
final class ProjectPageTests: XCTestCase
{
   private var game: TestGame!
   private var page: ProjectPage!
   private let host = SilentHost()
   private var status = ""

   override func setUpWithError() throws
   {
      game = try TestGame()
      page = ProjectPage()
      page.host = host
      page.on_status = { [weak self] in self?.status = $0 }
      try page.open(game.project)
   }

   private var project: JsonObject { page.game!.document.data }

   private func field_profile() throws -> JsonObject
   {
      try page.view().press("Give the game its own profile")
      try page.save()
      return try game.json("game/reference/field.json")
   }

   func test_a_build_setting_is_set_saved_and_taken_back() throws
   {
      let key = BuildSettings.ALL[0].key
      try page.view().tick(key, true)
      XCTAssertNotNil(project.child("build")?.integer(key))
      XCTAssertTrue(page.dirty)
      XCTAssertEqual(page.undo_label, "Set \(key)")

      try page.save()
      XCTAssertEqual(status, "Saved project.json")
      XCTAssertNotNil(try game.json("game/reference/project.json").child("build")?.integer(key))

      page.undo()
      XCTAssertNil(project.child("build")?.integer(key))
      page.redo()
      XCTAssertNotNil(project.child("build")?.integer(key))
   }

   func test_a_wrong_build_setting_is_refused_with_a_message() throws
   {
      let key = BuildSettings.ALL[0].key
      try page.view().tick(key, true)
      let before = project.child("build")?.integer(key)
      try page.view().enter(key + " value", "nonsense")
      XCTAssertEqual(project.child("build")?.integer(key), before)
      XCTAssertEqual(host.asked.count, 1)
   }

   func test_the_game_name_follows_the_project() throws
   {
      XCTAssertEqual(page.game_name, "Test Game")
      try page.game!.document.edit("Name") { self.project["name"] = "" }
      XCTAssertEqual(page.game_name, "game")
   }

   func test_the_build_folder_is_remembered() throws
   {
      try page.view().show_tab(ProjectPage.Part.MEMORY)
      try page.view().enter("Build folder", game.path("out"))
      XCTAssertEqual(page.game?.build_folder, game.path("out"))
      try page.view().press("Read the folder's programs")
      try page.view().show_tab(ProjectPage.Part.USAGE)
      XCTAssertNoThrow(try page.view().table(BuildUsagePanel.Key.MODULES))
   }

   /// An engine whose effect machine has a few parts, and a build of the game that uses one.
   private func write_usage() throws
   {
      try game.write("engine/include/capsule/battle/effect.h", """
         enum class Op : uint8_t
         {
            End,           ///< End the run.
            Damage,        ///< Deal damage.
            NUM_OPS
         };
         enum class Ref : uint8_t
         {
            MapKind,       ///< The map's kind.
         };
         enum class Hook : uint8_t
         {
            Recruited,
         };
         """)
      try game.write("out/usage/Test Game.json", """
         {"schema": "capsule.usage-report/1", "used": {"effect.op": {"End": 12}}, "modules": {}}
         """)
   }

   func test_effect_items_are_narrowed_sorted_and_excluded() throws
   {
      try write_usage()
      try page.view().show_tab(ProjectPage.Part.USAGE)
      try page.view().enter("Build folder", game.path("out"))
      let items = { try self.page.view().table(BuildUsagePanel.Key.EFFECTS) }
      let names = { try items().rows.map { $0[0].text } }
      XCTAssertEqual(try names(), ["End", "Damage", "map_kind", "recruited"])
      XCTAssertEqual(try items().rows[0].map(\.text), ["End", "op", "12", "core", DataTable.CLEARED])
      XCTAssertFalse(try items().rows[0][4].is_enabled)

      // By name, and back: two clicks turn the order around, a third ends the sorting.
      try items().click_title?(0)
      XCTAssertEqual(try names(), ["Damage", "End", "map_kind", "recruited"])
      try items().click_title?(0)
      XCTAssertEqual(try names(), ["recruited", "map_kind", "End", "Damage"])

      // A box ticked in a sorted and narrowed table is the item it stands beside.
      try page.view().enter(BuildUsagePanel.Filter.NAME, "M")
      XCTAssertEqual(try names(), ["map_kind", "Damage"])
      try items().commit(1, 4, DataTable.TICKED)
      try page.view().pick(BuildUsagePanel.Filter.KIND, "read")
      XCTAssertEqual(try names(), ["map_kind"])
      try page.view().press("Save")
      let saved = try game.json("game/reference/exclude.json")
      XCTAssertEqual(saved.objects("effect_ops").compactMap { $0.text("name") }, ["Damage"])
      XCTAssertEqual(saved.array("effect_refs")?.count, 0)

      try page.view().pick(BuildUsagePanel.Filter.KIND, BuildUsagePanel.Filter.ANY_KIND)
      try page.view().enter(BuildUsagePanel.Filter.NAME, "")
      try page.view().pick(BuildUsagePanel.Filter.STATE, BuildUsage.PartState.excluded.rawValue)
      XCTAssertEqual(try names(), ["Damage"])
   }

   func test_a_character_of_the_code_page_is_set_and_an_alias_added() throws
   {
      try page.view().show_tab(ProjectPage.Part.CODE_PAGE)
      let picture = try page.view().picture(CodePagePanel.Key.GRID)
      picture.on_event(.press(.left, x: 1, y: 1))
      try page.view().enter("Character", "é")
      XCTAssertEqual(page.undo_label, "Set 0x00")

      host.answer(.text("’"))
      host.answer(.text("!"))
      try page.view().press("Add...")
      try page.save()
      let saved = try game.json("game/data/text/en.json")
      XCTAssertEqual(saved.child("aliases")?.text("’"), "!")
      XCTAssertEqual(saved.child("map")?.count, 1)
      XCTAssertFalse(page.dirty)
   }

   func test_the_engines_field_profile_is_shown_until_the_game_has_its_own() throws
   {
      try page.view().show_tab(ProjectPage.Part.FIELD)
      XCTAssertEqual(try page.view().list(FieldFramePanel.Key.TREE).entries.count, 3)
      let own = try field_profile()
      XCTAssertEqual(own.text("schema"), "capsule.field/1")
      XCTAssertEqual(try game.json("game/reference/project.json").text("field"), "reference/field.json")
   }

   func test_the_frame_is_edited_as_a_tree() throws
   {
      try page.view().show_tab(ProjectPage.Part.FIELD)
      _ = try field_profile()
      let tree = { try self.page.view().list(FieldFramePanel.Key.TREE) }
      try tree().select("0")
      try page.view().enter("Hook name", "tick_clock")
      try page.view().press("Add hook")
      XCTAssertEqual(try tree().selected, "1")
      XCTAssertEqual(try tree().entries.count, 4)
      XCTAssertEqual(page.undo_label, "Add hook:tick_clock")

      try tree().select("2.1")
      try page.view().press("Up")
      XCTAssertEqual(try tree().selected, "2.1", "an else branch stays last")
      try page.view().press("Remove")
      XCTAssertEqual(try tree().selected, "2")

      try page.view().enter("New part's name", "menu")
      try page.view().press("New part")
      XCTAssertEqual(try tree().entries.count, 0)
      try page.view().press("Add end")
      try page.save()
      XCTAssertEqual(try game.json("game/reference/field.json").child("parts")?["menu"], ["end"])
   }

   func test_fade_warp_and_steps_are_edited() throws
   {
      try page.view().show_tab(ProjectPage.Part.FIELD)
      _ = try field_profile()
      try page.view().show_tab(FieldFramePanel.Tab.FADE)
      try page.view().pick("Style", "stepped")
      try page.view().enter("Hold the last step (calls)", 3)
      try page.view().tick("Alternate: the background and sprite palettes take turns, two calls a step", true)

      try page.view().show_tab(FieldFramePanel.Tab.WARP)
      try page.view().enter("As it covers (hooks)", "hide_menu, stop_music")
      try page.view().enter("Covered frames (0: it loads the frame it is covered)", 2)
      try page.view().table(FieldFramePanel.Key.COVERED).commit(1, 1, "load_part")
      try page.view().enter("Slow fade-in while (condition)", "is_dark")

      try page.view().show_tab(FieldFramePanel.Tab.STEPS)
      try page.view().list(FieldFramePanel.Key.STEPS).select("2")
      try page.view().press("Up")
      try page.view().tick("ledge", true)
      try page.view().enter("Before a script starts (hook)", "lock_menu")
      try page.view().enter("As a script releases the field (hook)", "close_box")
      try page.view().enter("A script's metatile (hook)", "own_tile")
      try page.save()

      let saved = try game.json("game/reference/field.json")
      XCTAssertEqual(saved.child("fade")?.integer("hold"), 3)
      XCTAssertEqual(saved.child("fade")?["alternate"], true)
      XCTAssertEqual(saved.child("warp")?["leave"].array?.count, 2)
      XCTAssertEqual(saved.child("warp")?.child("on_load_frame")?.keys, ["2"])
      XCTAssertEqual(saved.child("step_events")?["order"], ["event", "trigger", "expiry"])
      XCTAssertEqual(saved.child("step_events")?["no_step_on"], ["ledge"])
      XCTAssertNotNil(saved.child("scripts")?.text("start"))
      XCTAssertEqual(saved.child("scripts")?["release"], "hook:close_box")
      XCTAssertEqual(saved.child("field_cells")?["metatile"], "hook_metatile:own_tile")
      XCTAssertEqual(host.asked, [])
   }

   func test_save_shapes_are_recorded() throws
   {
      try page.view().show_tab(ProjectPage.Part.SAVES)
      XCTAssertThrowsError(try page.view().press("Record these shapes"))
      let machine: Json = ["ops": .array(JsonArray(ScriptMachineSample.OPERATIONS.enumerated().map {
                              ["id": .int($0), "name": .string($1)]
                           })),
                           "enums": .array(JsonArray(ScriptMachineSample.KINDS.map { name, words in
                              ["name": .string(name), "values": .array(JsonArray(words.map { ["word": .string($0)] }))]
                           })),
                           "constants": [["items": .array(JsonArray(ScriptMachineSample.CONSTANTS.map {
                              ["name": .string($0), "value": .string($1)]
                           }))]]]
      try game.write("engine/" + ScriptMachine.MANIFEST, JsonText.format(machine))
      try game.write("game/data/scripts.json", "{\"schema\": \"capsule.scripts/1\", \"sources\": [\"a.cscript\"]}")
      try game.write("game/data/a.cscript", "flag met;\nvar count : u16;\n")
      let project = try game.json("game/reference/project.json")
      project["scripts"] = "data/scripts.json"
      try game.write("game/reference/project.json", JsonText.format(.object(project)))
      try page.open(game.project)
      try page.view().show_tab(ProjectPage.Part.SAVES)
      let rows = try page.view().table(SaveShapesPanel.NOW).rows.map { $0.map(\.text) }
      XCTAssertEqual(rows.first.map { [$0[0], $0[1], $0[4]] }, ["flags.permanent", "1", "not yet"])
      try page.view().press("Record these shapes")
      XCTAssertTrue(Files.exists(game.path("game/data/save_history.json")))
      XCTAssertTrue(try page.view().table(SaveShapesPanel.NOW).rows.allSatisfy { $0[4].text == "yes" })
      XCTAssertThrowsError(try page.view().press("Record these shapes"))
   }

   func test_a_data_file_opens_in_its_own_window() throws
   {
      let items = (0..<450).map(String.init).joined(separator: ",")
      try game.write("menus.json", "{\"schema\": \"capsule_import.menus/1\", \"items\": [\(items)]}")
      DataFilePanel.open(game.path("menus.json"), host)
      let panel = try XCTUnwrap(host.windows.first?.panel)
      let entries = try panel.view().list(DataFilePanel.TREE).entries
      XCTAssertEqual(entries.map(\.text), ["schema", "items"])
      XCTAssertEqual(entries[1].detail, "[450 items]")
      XCTAssertEqual(entries[1].entries.map(\.text), ["[0-199]", "[200-399]", "[400-449]"])
      XCTAssertEqual(entries[1].entries[2].entries.last?.detail, "449")

      try game.write("broken.json", "{")
      DataFilePanel.open(game.path("broken.json"), host)
      XCTAssertEqual(host.windows.count, 1)
      XCTAssertTrue(host.asked.last?.hasPrefix("Open data file: broken.json: ") == true)
   }
}
