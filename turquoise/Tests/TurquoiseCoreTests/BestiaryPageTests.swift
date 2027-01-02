import XCTest
@testable import TurquoiseCore

/// Uses the tabs of the Bestiary page as a user does.
final class BestiaryPageTests: XCTestCase
{
   private typealias Part = BestiaryPage.Part

   private var game: TestBestiary!

   override func setUpWithError() throws { game = try TestBestiary() }

   private var bestiary: Bestiary { game.bestiary }
   private var view: Node { game.view }

   private func show(_ part: String) throws { try view.show_tab(part) }

   private func select(_ name: String, in list: String = BestiaryNamesPanel.NAMES) throws
   {
      try view.list(list).select(name)
   }

   /// What the page told last: why it refused something.
   private var refusal: String { game.host.asked.last ?? "" }

   // -- entries ------------------------------------------------------------------------------------------------------

   private func commit(_ key: String, _ column: String, _ text: String) throws
   {
      let table = try view.table(BestiaryEntriesPanel.TABLE)
      let row = try XCTUnwrap(table.rows.firstIndex { $0[1].text == key })
      let place = try XCTUnwrap(table.columns.firstIndex { $0.title.hasPrefix(column) })
      table.commit(row, place, text)
   }

   func test_entries_in_the_table() throws
   {
      XCTAssertEqual(game.page.title, "Bestiary")
      XCTAssertTrue(game.labels.contains("The bestiary compiles."))
      XCTAssertEqual(try game.cells("entries").map { $0[1] }, TestBestiary.KEYS)
      try commit("wisp", "height", "0x10")
      try commit("wisp", "marks", "glows")
      try commit("wisp", "sizes", "1, 2")
      try commit("wisp", "color", "brown")
      try commit("wisp", "rival", BestiaryText.NONE)
      try commit("wisp", "home", "water")
      let values = bestiary.values("wisp")
      XCTAssertEqual(values["height"], 16)
      XCTAssertEqual(values["marks"], ["glows"])
      XCTAssertEqual(values["sizes"], [1, 2])
      XCTAssertEqual(values["color"], "brown")
      XCTAssertTrue(values["rival"].is_null)
      XCTAssertEqual(values["home"], "water")

      try commit("echo", "Species", "Wisp")
      XCTAssertEqual(try bestiary.entry("echo").text("species"), "Wisp")
      try commit("echo", "Species", BestiaryText.NONE)
      XCTAssertNil(try bestiary.entry("echo").text("species"))
      try commit("echo", "Key", "reverb")
      XCTAssertEqual(bestiary.entry_keys, ["wisp", "ember", "reverb"])

      try commit("wisp", "height", "99999999")
      XCTAssertEqual(bestiary.values("wisp")["height"], 16)
      XCTAssertTrue(refusal.contains("height"), refusal)
   }

   func test_entries_and_their_order() throws
   {
      XCTAssertThrowsError(try view.press("Remove"))
      try view.table(BestiaryEntriesPanel.TABLE).select(0)
      try game.press("Add entry...", "spark")
      XCTAssertEqual(bestiary.entry_keys, ["wisp", "spark", "ember", "echo"])
      try view.press("Down")
      XCTAssertEqual(bestiary.entry_keys, ["wisp", "ember", "spark", "echo"])
      try view.press("Up")
      XCTAssertEqual(bestiary.entry_keys, ["wisp", "spark", "ember", "echo"])
      try view.press("Remove")
      XCTAssertEqual(bestiary.entry_keys, TestBestiary.KEYS)
      try view.press("Fill from species")
      XCTAssertEqual(game.status, "Every species has an entry")
      try view.table(BestiaryEntriesPanel.TABLE).select(1)
      try view.press("Remove")
      try view.press("Fill from species")
      XCTAssertEqual(game.status, "1 entries added")
      XCTAssertEqual(bestiary.entry_keys, ["wisp", "echo", "ember"])
   }

   func test_the_values_of_the_chosen_entry() throws
   {
      try view.table(BestiaryEntriesPanel.TABLE).select(1)
      try view.enter("category", "Spark")
      try view.enter("height", 12)
      try view.pick("color", "green")
      try view.pick("rival", "Wisp")
      try view.pick("home", "depths")
      try view.tick("marks footprint", true)
      try view.tick("marks glows", true)
      try view.tick("marks footprint", false)
      try view.enter("sizes", "4, 5, 6")
      let values = bestiary.values("ember")
      XCTAssertEqual(values["category"], "Spark")
      XCTAssertEqual(values["height"], 12)
      XCTAssertEqual(values["rival"], "Wisp")
      XCTAssertEqual(values["marks"], ["glows"])
      XCTAssertEqual(values["sizes"], [4, 5, 6])
      try view.press("default height")
      XCTAssertTrue(bestiary.values("ember")["height"].is_null)
      XCTAssertThrowsError(try view.press("default height"))
      XCTAssertThrowsError(try view.press("default met"))
   }

   // -- dexes --------------------------------------------------------------------------------------------------------

   func test_dexes() throws
   {
      try show(Part.DEXES)
      try game.press("Add...", "hills")
      XCTAssertEqual(bestiary.dex_names, ["national", "valley", "hills"])
      try game.press("Rename...", "heights")
      try view.press("Up")
      XCTAssertEqual(bestiary.dex_names, ["national", "heights", "valley"])
      try view.press("Down")
      try view.press("Remove")
      XCTAssertEqual(bestiary.dex_names, ["national", "valley"])

      try select("valley")
      XCTAssertEqual(try game.listed(BestiaryDexesPanel.ENTRIES), ["ember", "wisp"])
      try select("ember", in: BestiaryDexesPanel.ENTRIES)
      try view.pick("Outside the dex", "echo")
      try view.press("Add to dex")
      XCTAssertEqual(try bestiary.dex_entries("valley"), ["ember", "echo", "wisp"])
      try view.press("entry down")
      XCTAssertEqual(try bestiary.dex_entries("valley"), ["ember", "wisp", "echo"])
      try view.press("entry up")
      try view.press("Take out")
      XCTAssertEqual(try bestiary.dex_entries("valley"), ["ember", "wisp"])
      try view.tick("Numbers every entry, in the bestiary's order", true)
      XCTAssertEqual(try bestiary.dex("valley")["entries"], "all")
      try view.tick("Numbers every entry, in the bestiary's order", false)
      XCTAssertEqual(try bestiary.dex("valley")["entries"], .strings(TestBestiary.KEYS))
   }

   func test_a_dex_of_what_lives_in_a_level() throws
   {
      try bestiary.change("Scope")
      {
         $0.objects("dexes")[1]["scope"] = ["subregion": "hills"]
         $0.objects("dexes")[1]["entries"] = "habitat"
      }
      try show(Part.DEXES)
      try select("valley")
      XCTAssertEqual(try game.listed(BestiaryDexesPanel.ENTRIES), ["wisp", "ember"])
      XCTAssertTrue(game.labels.contains("This dex is for the subregion hills. " +
                                         "It numbers the entries that live there."))
   }

   // -- parameters ---------------------------------------------------------------------------------------------------

   func test_parameters() throws
   {
      try show(Part.PARAMETERS)
      game.host.answer(.form { form in
         try form.view().enter("Name", "weight")
         try form.view().pick("Kind", "number")
      })
      try view.press("Add...")
      XCTAssertEqual(bestiary.parameter_names.last, "weight")
      try view.enter("Bits", "8")
      try view.enter("Lowest", "1")
      try view.enter("Highest / most characters", "100")
      try view.enter("Default", "10")
      try view.pick("Storage", "save")
      try view.press("Apply")
      let made = try bestiary.parameter("weight")
      XCTAssertEqual(made["max"], 100)
      XCTAssertEqual(made["default"], 10)
      XCTAssertEqual(made.text("storage"), "save")
      XCTAssertTrue(view.all.contains { if case .list(let list) = $0.kind
                                        { return list.entries.contains { $0.text == "weight: number (save)" } }
                                        return false })

      try view.enter("Lowest", "many")
      try view.press("Apply")
      XCTAssertTrue(refusal.contains("min: a whole number, got 'many'"), refusal)
      try game.press("Rename...", "mass")
      try view.press("Up")
      try view.press("Down")
      XCTAssertEqual(bestiary.parameter_names.last, "mass")
      try view.press("Remove")
      XCTAssertEqual(bestiary.parameter_names.last, "beaten")
   }

   func test_a_parameter_of_another_kind_drops_its_values() throws
   {
      try show(Part.PARAMETERS)
      try select("height")
      try view.pick("Kind", "choice")
      try view.enter("Choices (a, b)", "low, high")
      try view.press("Apply")
      XCTAssertEqual(try bestiary.parameter("height").text("kind"), "number", refusal)
      try view.tick("Drop every entry's value of it", true)
      try view.press("Apply")
      XCTAssertEqual(try bestiary.parameter("height")["choices"], ["low", "high"])
      XCTAssertTrue(bestiary.values("wisp")["height"].is_null)

      try select("marks")
      try view.enter("Flags (a, b)", "footprint, glows, hums")
      try view.press("Apply")
      XCTAssertEqual(try bestiary.parameter("marks")["flags"], ["footprint", "glows", "hums"])
      try select("sizes")
      try view.pick("Item kind", "area")
      try view.enter("Most items", "2")
      try view.press("Apply")
      XCTAssertEqual(try bestiary.parameter("sizes").text("of"), "area", refusal)
      XCTAssertEqual(try bestiary.parameter("sizes")["length"], 2)
   }

   // -- areas --------------------------------------------------------------------------------------------------------

   func test_areas() throws
   {
      try show(Part.AREAS)
      try game.press("Add...", "town")
      try view.list(BestiaryAreasPanel.MAPS).tick?("house", true)
      XCTAssertEqual(try bestiary.area("town").texts("maps"), ["house"])
      try select("house", in: BestiaryAreasPanel.MAPS)
      XCTAssertEqual(try view.list(BestiaryAreasPanel.MAPS).selected, "house")
      try view.list(BestiaryAreasPanel.MAPS).tick?("meadow", true)
      let meadow = try XCTUnwrap(try view.list(BestiaryAreasPanel.MAPS).entries.first { $0.id == "meadow" })
      XCTAssertEqual(meadow.tip, "also in fields")
      try game.press("Rename...", "village")
      try view.press("Up")
      XCTAssertEqual(bestiary.area_names, ["fields", "water", "village", "depths"])
      try view.press("Down")
      try view.press("Remove")
      try select("water")
      try view.list(BestiaryAreasPanel.MAPS).tick?("pond", false)
      XCTAssertTrue(game.labels.contains("Maps with encounter tables in no area: pond"))
      XCTAssertTrue(game.labels.contains { $0.hasPrefix("warning: ") && $0.contains("map 'pond'") })
   }

   // -- habitat ------------------------------------------------------------------------------------------------------

   func test_the_areas_of_an_entrys_habitat() throws
   {
      try show(Part.HABITAT)
      try select("ember", in: BestiaryHabitatPanel.ENTRIES)
      let table = BestiaryHabitatPanel.AREAS + " table"
      XCTAssertEqual(try game.cells(table)[0],
                     ["fields", "walk; requires night", "-", DataTable.TICKED, "walk: rare 40%"])
      XCTAssertEqual(try game.cells(table)[1], ["water", "swim", "take out", "", "swim: common 100%"])
      try view.table(table).commit(1, 2, "-")
      XCTAssertEqual(try bestiary.habitat("ember")?.records.count, 3)
      try view.table(table).commit(0, 2, "take out")
      XCTAssertEqual(try bestiary.habitat("ember")?.removed, ["fields"])
      try select("echo", in: BestiaryHabitatPanel.ENTRIES)
      XCTAssertTrue(game.labels.contains("Habitat: none"))
      try view.table(table).commit(1, 2, "add")
      XCTAssertTrue(game.labels.contains("Habitat: water (added)\nMaps: pond"), "\(game.labels)")
      try view.tick("Hidden (the game shows the habitat as unknown)", true)
      XCTAssertTrue(game.labels.contains("Habitat: hidden"))
      XCTAssertEqual(try bestiary.habitat("echo")?.is_hidden, true)
   }

   func test_the_map_of_a_habitat() throws
   {
      try show(Part.HABITAT)
      try show(BestiaryHabitatPanel.MAP)
      let key = BestiaryHabitatPanel.MAP + " pictures"
      XCTAssertEqual(try view.gallery(key).items.map(\.id), TestBestiary.MAPS)
      let before = try view.gallery(key).items.map(\.image)
      TestBestiary.MAPS.forEach { _ in game.host.run_waiting() }
      let after = try view.gallery(key).items
      XCTAssertNotEqual(after.map(\.image), before)
      XCTAssertEqual(after.map(\.tip), ["meadow: tier common", "pond: not in the habitat", "cave: tier rare",
                                        "house: not in the habitat"])
      try view.gallery(key).select("cave")
      XCTAssertTrue(game.labels.contains("cave: tier rare"))
      XCTAssertTrue(game.labels.contains("in the habitat, no tier (added)"))
   }

   func test_the_tiers_of_rarity() throws
   {
      try show(Part.HABITAT)
      try show(BestiaryHabitatPanel.TIERS)
      XCTAssertEqual(try game.cells(BestiaryTiersPanel.TABLE), [["common", "50%"], ["rare", "0"]])
      try view.table(BestiaryTiersPanel.TABLE).commit(1, 1, "1/5")
      try view.table(BestiaryTiersPanel.TABLE).commit(1, 0, "uncommon")
      try game.press("Add tier...", "rarest", "0")
      XCTAssertEqual(try game.cells(BestiaryTiersPanel.TABLE),
                     [["common", "50%"], ["uncommon", "1/5"], ["rarest", "0"]])
      try view.press("Up")
      XCTAssertTrue(refusal.contains("min must be below the tier before's"), refusal)
      try view.press("Down")
      XCTAssertEqual(bestiary.tier_names, ["common", "uncommon", "rarest"])
      try view.press("Remove")
      XCTAssertEqual(bestiary.tier_names, ["common", "uncommon"])
      try view.press("Clear")
      XCTAssertEqual(bestiary.tiers.count, 0)
      XCTAssertThrowsError(try view.press("Clear"))
   }

   func test_the_habitat_by_level() throws
   {
      try show(Part.HABITAT)
      try show(BestiaryHabitatPanel.LEVELS)
      XCTAssertEqual(try game.cells(BestiaryHabitatPanel.LEVELS + " table").last,
                     ["subregion", "hills", DataTable.TICKED, "depths"])
   }

   // -- held items ---------------------------------------------------------------------------------------------------

   func test_held_items() throws
   {
      try show(Part.HELD_ITEMS)
      XCTAssertEqual(try game.cells(BestiaryHeldItemsPanel.TABLE).map { Array($0.prefix(2)) }, [["Tonic", "50%"]])
      try select("ember", in: BestiaryHeldItemsPanel.ENTRIES)
      XCTAssertEqual(try game.cells(BestiaryHeldItemsPanel.TABLE), [])
      try bestiary.remove_function("held_items")
      XCTAssertTrue(game.labels.contains { $0.contains("declares no held items function") })
      try view.press("Add held items function")
      XCTAssertNotNil(bestiary.function(.held_items))
   }

   // -- reveal rules -------------------------------------------------------------------------------------------------

   func test_reveal_rules() throws
   {
      try show(Part.REVEAL)
      XCTAssertEqual(try game.cells(BestiaryRevealPanel.RULES),
                     [["1", "category, habitat", "seen"], ["2", "height", "caught, met>=2"]])
      try view.press("Add rule")
      XCTAssertEqual(bestiary.reveal_rules.count, 3)
      try view.list(BestiaryRevealPanel.SUBJECTS).tick?("category", false)
      try view.list(BestiaryRevealPanel.SUBJECTS).tick?("habitat", false)
      try view.list(BestiaryRevealPanel.SUBJECTS).tick?("color", true)
      try view.enter("When", "research_level>=1")
      try view.press("Apply")
      XCTAssertEqual(try game.cells(BestiaryRevealPanel.RULES)[2], ["3", "color", "research_level>=1"])
      try view.press("Up")
      XCTAssertEqual(try game.cells(BestiaryRevealPanel.RULES)[1][1], "color")
      try view.press("Down")
      try view.enter("When", "sometimes")
      try view.press("Apply")
      XCTAssertEqual(try game.cells(BestiaryRevealPanel.RULES)[2][2], "research_level>=1")
      try view.table(BestiaryRevealPanel.RULES).select(0)
      try view.press("Remove")
      XCTAssertEqual(bestiary.reveal_rules.count, 2)

      func preview() throws -> String
      {
         guard case .label(let text, _) = try XCTUnwrap(view.all.first { $0.key == "preview" }).kind else { return "" }
         return text
      }

      try view.pick("An entry", "caught")
      try view.enter("Counters", "met=2")
      try view.pick("Research of", "wisp")
      XCTAssertTrue(try preview().contains("height"))
      XCTAssertTrue(try preview().hasPrefix("Shows: "))
      try view.enter("Counters", "met")
      XCTAssertEqual(try preview(), "'met': COUNTER=N with a whole number")
   }

   func test_functions_a_bestiary_has_not_yet() throws
   {
      try bestiary.remove_function("reveal")
      try bestiary.remove_function("research")
      try bestiary.remove_function("habitat")
      try show(Part.HABITAT)
      XCTAssertTrue(game.labels.contains { $0.contains("declares no habitat function") })
      try view.press("Add habitat function")
      XCTAssertNotNil(bestiary.function(.habitat), refusal)
      try show(Part.REVEAL)
      try view.press("Add reveal function")
      XCTAssertNotNil(bestiary.function(.reveal), refusal)
      try show(Part.RESEARCH)
      try view.press("Add research function")
      XCTAssertNotNil(bestiary.function(.research), refusal)
   }

   // -- research -----------------------------------------------------------------------------------------------------

   func test_research_tasks() throws
   {
      try show(Part.RESEARCH)
      try view.press("Add task")
      XCTAssertEqual(bestiary.task_names, ["sightings", "task"])
      try view.enter("Name", "nudges")
      try view.pick("Event", "move_used")
      try view.pick("Counter", "beaten")
      try view.enter("Steps", "2, 4")
      try view.enter("Points", "5, 15")
      try view.enter("Move", "Nudge")
      try view.enter("Entries", "wisp, echo")
      try view.press("Apply")
      let task = try bestiary.task("nudges")
      XCTAssertEqual(task["steps"], [2, 4])
      XCTAssertEqual(task["points"], [5, 15])
      XCTAssertEqual(task.text("move"), "Nudge")
      XCTAssertEqual(task["entries"], ["wisp", "echo"])
      try view.press("Add task")
      XCTAssertTrue(refusal.contains("every counter has a task"), refusal)
      try view.press("Up")
      XCTAssertEqual(bestiary.task_names, ["nudges", "sightings"])
      try view.press("Down")

      try view.enter("Levels", "10, 20, 30")
      try view.press("Apply levels")
      XCTAssertEqual(bestiary.research_levels, [10, 20, 30])
      try view.pick("Entry", "echo")
      try view.enter("Counters", "beaten=4, met=1")
      XCTAssertTrue(game.labels.contains { $0.hasSuffix("30 points: level 3 of 3") }, "\(game.labels)")
      try view.table(BestiaryResearchPanel.TASKS).select(0)
      try view.press("Remove")
      XCTAssertEqual(bestiary.task_names, ["nudges"])
   }
}
