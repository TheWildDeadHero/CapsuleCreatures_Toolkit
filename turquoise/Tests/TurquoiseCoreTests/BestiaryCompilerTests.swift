import XCTest
@testable import TurquoiseCore

/// Reads the bestiary of a small game: its compiled values, its views and its refusals.
final class BestiaryCompilerTests: XCTestCase
{
   private var game: TestBestiary!

   override func setUpWithError() throws { game = try TestBestiary() }

   private var bestiary: Bestiary { game.bestiary }

   func test_the_sample_compiles() throws
   {
      let made = try XCTUnwrap(bestiary.result.value, bestiary.error ?? "")
      XCTAssertEqual(made.warnings, [])
      XCTAssertEqual(made.entries.map(\.key), TestBestiary.KEYS)
      XCTAssertEqual(made.dexes.map(\.entries), [nil, [2, 1]])
      XCTAssertEqual(try bestiary.shown_value("wisp", "height"), "7")
      XCTAssertEqual(try bestiary.shown_value("ember", "category"), "")
   }

   func test_the_habitat_follows_the_encounter_tables() throws
   {
      let wisp = try XCTUnwrap(try bestiary.habitat("wisp"))
      XCTAssertEqual(wisp.records.map(\.area), ["fields", "depths"])
      XCTAssertEqual(wisp.records.map(\.tiers), [["common"], ["rare"]])
      let ember = try XCTUnwrap(try bestiary.habitat("ember"))
      XCTAssertEqual(ember.computed.map(\.area), ["fields", "water", "depths"])
      XCTAssertEqual(ember.computed[0].conditions, ["night"])
      XCTAssertEqual(ember.records.map(\.area), ["fields", "depths"])
      XCTAssertEqual(ember.removed, ["water"])
   }

   func test_the_habitat_by_the_levels_of_the_worlds_tree() throws
   {
      let levels = try bestiary.habitat_levels("wisp")
      XCTAssertEqual(levels.map { "\($0.kind.rawValue) \($0.name) \($0.lives)" },
                     ["world land true", "region north true", "subregion coast true", "subregion hills true"])
      XCTAssertEqual(levels[2].areas, ["fields", "water"])
   }

   func test_what_an_entry_reveals() throws
   {
      func shown(_ state: Bestiary.DexState, _ counters: [String: Int] = [:]) throws -> Set<String>
      {
         return Set(try bestiary.reveal(state, counters, entry: nil).filter(\.is_shown).map(\.name))
      }

      XCTAssertFalse(try shown(.unseen).contains("category"))
      XCTAssertTrue(try shown(.seen).isSuperset(of: ["category", "habitat"]))
      XCTAssertFalse(try shown(.caught).contains("height"))
      XCTAssertTrue(try shown(.caught, ["met": 2]).contains("height"))
   }

   func test_research_points_and_levels() throws
   {
      let view = try XCTUnwrap(try bestiary.research("wisp", ["met": 3]))
      XCTAssertEqual(view.points, 20)
      XCTAssertEqual(view.level, 1)
      XCTAssertEqual(view.tasks.map(\.reached), [2])
   }

   func test_a_change_the_compiler_refuses_is_put_back() throws
   {
      let before = JsonText.format(.object(bestiary.data))
      XCTAssertThrowsError(try bestiary.set_value("wisp", "category", "far too long for it"))
      XCTAssertThrowsError(try bestiary.remove_parameter("met"))
      XCTAssertThrowsError(try bestiary.add_entry("wisp"))
      XCTAssertEqual(JsonText.format(.object(bestiary.data)), before)
      XCTAssertNil(bestiary.file.undo_label)
   }

   func test_a_manifest_that_does_not_compile_can_be_mended() throws
   {
      try bestiary.file.edit("Damage") { bestiary.data["dexes"] = [["name": "national", "entries": ["nobody"]]] }
      XCTAssertNotNil(bestiary.error)
      XCTAssertEqual(bestiary.problems.map(\.is_error), [true])
      try bestiary.set_dex("national", nil)
      XCTAssertNil(bestiary.error)
   }

   func test_a_map_with_tables_in_no_area_is_a_warning() throws
   {
      try bestiary.set_area_map("depths", "cave", false)
      XCTAssertEqual(bestiary.unplaced_maps, ["cave"])
      let problem = try XCTUnwrap(bestiary.problems.first)
      XCTAssertFalse(problem.is_error)
      XCTAssertTrue(problem.text.contains("map 'cave' has encounter tables but is in no area"), problem.text)
   }

   func test_names_follow_inside_the_manifest() throws
   {
      try bestiary.rename_entry("ember", to: "cinder")
      _ = try bestiary.rename_area("water", to: "lake")
      _ = try bestiary.rename_parameter("met", to: "sighted")
      XCTAssertEqual(try bestiary.dex_entries("valley"), ["cinder", "wisp"])
      XCTAssertEqual(bestiary.values("cinder").child("habitat")?.texts("remove"), ["lake"])
      XCTAssertEqual(try bestiary.task("sightings").text("counter"), "sighted")
      XCTAssertNil(bestiary.error)
   }

   func test_shares_and_conditions_as_they_are_typed() throws
   {
      XCTAssertEqual(BestiaryText.format(condition: try BestiaryText.condition("caught, met>=0x3")), "caught, met>=3")
      XCTAssertEqual(BestiaryText.format(condition: try BestiaryText.condition("research_level>=2")),
                     "research_level>=2")
      XCTAssertThrowsError(try BestiaryText.condition("met>=many"))
      XCTAssertEqual(try BestiaryText.numbers("1, 0x10", "steps"), [1, 16])
   }

   func test_scripts_may_name_what_the_bestiary_declares() throws
   {
      let kinds = Array(ScriptMachineSample.KINDS) + [(key: "DexOp", value: ["param", "number"])]
      let machine = try ScriptMachine(JsonObject([
         ("ops", .array(JsonArray((ScriptMachineSample.OPERATIONS + ["Dex"]).enumerated().map {
            ["id": .int($0), "name": .string($1)]
         }))),
         ("enums", .array(JsonArray(kinds.map {
            ["name": .string($0.key), "values": .array(JsonArray($0.value.map { ["word": .string($0)] }))]
         }))),
         ("constants", [["items": .array(JsonArray(ScriptMachineSample.CONSTANTS.map {
            ["name": .string($0), "value": .string($1)]
         }))]])]))
      let path = game.path(TestBestiary.File.BESTIARY)

      func messages(_ statement: String) throws -> [String]
      {
         let source = "var n : u16 permanent;\nscript s { \(statement) -> var(n); end; }"
         var inputs = ScriptCompiler.Inputs(page: try CodePage(game.json("data/text/en.json"), "page")) { _ in source }
         inputs.bestiary = { try BestiaryNames.read(path, ManifestSources()) }
         let manifest = JsonObject([("schema", .string(ScriptSettings.SCHEMA)), ("sources", ["a.cscript"])])
         return ScriptCompiler(manifest, ScriptLanguage(machine), inputs).diagnostics.map(\.message)
      }

      XCTAssertEqual(try messages("dex param ember height"), [])
      XCTAssertEqual(try messages("dex number valley BESTIARY_ENTRY_WISP"), [])
      let refused = try messages("dex param nobody height")
      XCTAssertTrue(refused.first?.contains("unknown entry 'nobody'") == true, "\(refused)")
   }
}
