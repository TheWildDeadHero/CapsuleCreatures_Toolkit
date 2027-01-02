import XCTest
@testable import TurquoiseCore

/// Changes of a battle's content, and what follows them.
final class BattleContentTests: XCTestCase
{
   private var battle: TestBattle!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws { battle = try TestBattle() }
   override func tearDown() { battle = nil }

   func test_a_new_battle_compiles_and_its_files_open_again() throws
   {
      XCTAssertNil(project.problem())
      let again = try battle.reopened()
      XCTAssertNil(again.problem())
      XCTAssertEqual(again.names_of("species"), [TestBattle.SPECIES, TestBattle.OTHER_SPECIES])
   }

   func test_a_renamed_move_is_followed_everywhere_and_one_undo_takes_all_back() throws
   {
      try battle.add_code("move", TestBattle.MOVE, "move \"Nudge\" {\n   hit {\n      damage;\n   }\n}")
      try project.edit("Rename") { _ = try BattleEntries.rename(project, "moves", TestBattle.MOVE, to: "Shove") }

      XCTAssertNil(project.problem())
      XCTAssertEqual(try BattleEntries.entry(project, "species", TestBattle.SPECIES)["learnset"], [[1, "Shove"]])
      XCTAssertEqual(try LogicOwners.rows(project).map(\.name), ["Shove"])

      XCTAssertTrue(project.battle.undo())
      XCTAssertEqual(project.names_of("moves"), [TestBattle.MOVE])
      XCTAssertEqual(try LogicOwners.rows(project).map(\.name), [TestBattle.MOVE])
   }

   func test_a_used_entry_cannot_be_removed_and_the_data_stays() throws
   {
      let before = project.battle.data.copy()
      XCTAssertThrowsError(try project.edit("Remove")
      {
         try BattleEntries.remove(project, "moves", TestBattle.MOVE)
      })
      { error in
         XCTAssertTrue(words(for: error).contains(TestBattle.SPECIES), words(for: error))
      }
      XCTAssertEqual(Json.object(project.battle.data), .object(before))
   }

   func test_a_taken_name_gets_a_number_when_wanted() throws
   {
      XCTAssertThrowsError(try BattleEntries.add(project, "species", TestBattle.SPECIES))
      XCTAssertEqual(try BattleEntries.add(project, "species", TestBattle.SPECIES, unique: true), "Wisp 2")
   }

   func test_a_level_above_the_highest_is_refused() throws
   {
      XCTAssertThrowsError(try project.edit("Learn")
      {
         try LearnsetEdits.learn(project, TestBattle.SPECIES, project.level_max + 1, TestBattle.MOVE)
      })
   }

   func test_an_items_bag_fields_keep_only_what_differs_from_the_engine() throws
   {
      try project.edit("Price") { try InventoryEdits.set(project, TestBattle.ITEM, "price", 300) }
      XCTAssertEqual(try InventoryEdits.fields(project, of: TestBattle.ITEM).price, 300)

      try project.edit("Price") { try InventoryEdits.set(project, TestBattle.ITEM, "price", 0) }
      XCTAssertFalse(try BattleEntries.entry(project, "items", TestBattle.ITEM).has("price"))
   }

   func test_an_engine_message_cannot_be_removed_but_an_own_one_can() throws
   {
      XCTAssertThrowsError(try project.edit("Remove") { try MessageEdits.remove(project, "fainted") })
      try project.edit("Add") { _ = try MessageEdits.add(project, "greets", text: "{user} waves.") }
      XCTAssertEqual(MessageEdits.kind(of: "greets"), .game)
      try project.edit("Remove") { try MessageEdits.remove(project, "greets") }
      XCTAssertNil(project.problem())
   }

   func test_a_trait_with_a_raised_stat_gets_its_percentages()
   {
      let trait = JsonObject([("name", "Bold"), ("up", "power")])
      BattleEntries.complete_trait(trait)
      XCTAssertEqual(trait["pct"], [100, 100])
   }
}
