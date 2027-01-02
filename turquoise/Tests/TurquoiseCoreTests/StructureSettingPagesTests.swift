import XCTest
@testable import TurquoiseCore

/// The pages of the Structure group with single settings: recruit, battle context, unowned held items and storage.
final class StructureSettingPagesTests: XCTestCase
{
   func test_every_control_of_the_recruit_page() throws
   {
      let use = try StructurePageDriver<RecruitPanel> { project in
         _ = try SpeciesFieldEdits.add(project, "catch_rate", width: 8, default: 40)
         _ = try ConditionEdits.add(project, "status", "burn")
      }
      XCTAssertFalse(use.is_enabled("Enable"))
      try use.expect("Add recruit_odds") { try use.view.press("Add pipeline") }
      try use.expect("Enable recruitment") { try use.view.press("Enable") }

      try use.expect("Recruit checks") { try use.view.enter("Checks", 2) }
      try use.expect("Recruit rate") { try use.view.pick("Recruit rate", "catch_rate") }
      try use.expect("Recruit owned") { try use.view.pick("Owned battlers", "allow") }
      try use.expect("Recruit item_role") { try use.view.pick("Item role", "trait") }
      try use.expect("Recruit keep") { try use.view.tick("status", false) }
      try use.expect("Recruit refusal consumes") { try use.view.tick("blocked", true) }
      try use.expect("Recruit eggs") { try use.view.tick("Eggs may be recruited", true) }

      let bonuses = RecruitPanel.Key.BONUSES
      try use.expect("Recruit status bonus") { try use.enter("burn", "Bonus", "15", in: bonuses) }
      XCTAssertEqual(try use.cell("burn", "Bonus", in: bonuses).tip, "stated")
      try use.expect_nothing { try use.enter("burn", "Bonus", "much", in: bonuses) }

      for moment in RecruitEdits.MOMENTS
      {
         try use.expect("Recruit message") { try use.view.pick(moment, "missed") }
      }
      try use.expect("Recruit break free") { try use.view.enter("broke free", "missed, failed") }

      // A status adds its bonus to the rate of the species.
      try use.view.pick("Status", "none")
      let before = use.labels
      try use.view.pick("Status", "burn")
      XCTAssertNotEqual(use.labels, before)
      try use.view.pick("Species", TestBattle.OTHER_SPECIES)
      try use.view.enter("HP (percent)", 10)
      try use.view.enter("Rate bonus", -150)
      try use.view.enter("Levels", 20)
      XCTAssertFalse(use.shows("error"))

      try use.expect("Recruit status bonus") { try use.enter("burn", "Bonus", "", in: bonuses) }
      try use.expect("Disable recruitment") { try use.view.press("Disable") }
      XCTAssertTrue(use.shows("No recruitment: no item can recruit."))
   }

   func test_an_item_that_recruits_gives_the_preview_its_bonus() throws
   {
      let use = try StructurePageDriver<RecruitPanel>()
      try use.view.press("Add pipeline")
      try use.view.press("Enable")
      try use.battle.add_code("item", TestBattle.ITEM, "item \"\(TestBattle.ITEM)\" {\n   on use_battle {\n      " +
                                                       "recruit holder 35 rate 20;\n   }\n}")
      XCTAssertTrue(use.shows("\(TestBattle.ITEM) (bonus 35, rate 20)"), "\(use.labels)")
      try use.view.enter("Rate bonus", 5)
      XCTAssertEqual(rate_bonus(use.view), 5)
      try use.view.pick("Item", TestBattle.ITEM)
      XCTAssertEqual(rate_bonus(use.view), 20)
   }

   private func rate_bonus(_ view: Node) -> Int?
   {
      for case .number_field(let field) in view.all.map(\.kind) where field.label == "Rate bonus"
      {
         return field.value
      }

      return nil
   }

   func test_every_control_of_the_battle_context_page() throws
   {
      let use = try StructurePageDriver<BattleContextPanel>()
      try use.expect("Battle context map_kinds") { try use.view.enter("map_kinds", "field, deep") }
      XCTAssertEqual(BattleContextEdits.names(use.project, "map_kinds"), ["field", "deep"])
      try use.expect_nothing { try use.view.enter("map_kinds", "field,deep") }

      try use.expect("Battle context map_kinds") { try use.view.enter("map_kinds", "field, cave") }
      XCTAssertTrue(use.shows("Renamed deep to cave: 0 place(s) naming it followed. The world names its own list"))
      try use.expect("Battle context battle_kinds") { try use.view.enter("battle_kinds", "duel") }
      try use.expect("Battle context times_of_day") { try use.view.enter("times_of_day", "day, night") }
      try use.expect("Battle context encounter_methods") { try use.view.enter("encounter_methods", "walk") }
      try use.expect("Clear battle context map_kinds") { try use.view.press("clear map_kinds") }
      XCTAssertFalse(BattleContextEdits.is_given(use.project, "map_kinds"))
   }

   func test_the_battle_context_is_taken_from_a_world() throws
   {
      let use = try StructurePageDriver<BattleContextPanel>()
      let world = Files.join(use.battle.folder, "world.json")
      let data = #"{"encounter_methods": [{"name": "walk"}, {"name": "swim"}], "map_kinds": ["field"]}"#
      try data.write(toFile: world, atomically: true, encoding: .utf8)
      use.host.answer(.text(world))
      try use.expect("Battle context from the world") { try use.view.press("Copy from a world…") }
      XCTAssertEqual(BattleContextEdits.names(use.project, "encounter_methods"), ["walk", "swim"])
      XCTAssertTrue(use.shows("The battle context agrees with the world."))

      use.host.answer(.text(Files.join(use.battle.folder, "none.json")))
      try use.expect_nothing { try use.view.press("Copy from a world…") }
      XCTAssertFalse(use.shows("agrees"))
   }

   func test_every_control_of_the_unowned_items_page() throws
   {
      let use = try StructurePageDriver<UnownedRollPanel>()
      let box = "Default (the chances' least common multiple)"
      try use.expect("Unowned item draw size") { try use.view.tick(box, false) }
      XCTAssertEqual(UnownedItemEdits.roll(use.project).out_of, 100)
      try use.expect("Unowned item draw size") { try use.view.enter("Draw size (out_of)", 256) }
      try use.expect("Unowned item draw empty share") { try use.view.pick("No item's share", "first") }
      XCTAssertEqual(UnownedItemEdits.roll(use.project).out_of, 256)
      try use.expect("Unowned item draw size") { try use.view.tick(box, true) }
      XCTAssertFalse(use.is_enabled("Draw size (out_of)"))
   }

   func test_every_control_of_the_storage_page() throws
   {
      let use = try StructurePageDriver<StoragePanel>()
      let boxes = StoragePanel.Key.BOXES
      try use.expect("Enable storage") { try use.view.press("Enable") }
      try use.expect("Storage box_count") { try use.view.enter("Boxes", 3) }
      try use.expect("Storage box_size") { try use.view.enter("Slots per box", 20) }
      XCTAssertEqual(try use.column("First slot", in: boxes), ["0", "20", "40"])

      try use.expect("Storage names") { try use.view.enter("Names", "Case {n}") }
      XCTAssertEqual(try use.column("Name", in: boxes), ["Case 1", "Case 2", "Case 3"])
      try use.expect_nothing { try use.view.enter("Names", "") }
      try use.expect("Rename box") { try use.enter("Case 2", "Name", "Spares", in: boxes) }
      XCTAssertEqual(StorageEdits.box_names(use.project), ["Case 1", "Spares", "Case 3"])
      XCTAssertTrue(use.shows("save image"))
      try use.expect("Disable storage") { try use.view.press("Disable") }
   }
}
