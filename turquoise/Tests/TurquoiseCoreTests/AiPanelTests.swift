import XCTest
@testable import TurquoiseCore

/// The AI page.
final class AiPanelTests: XCTestCase
{
   private typealias Key = AiPanel.Key

   private var battle: TestBattle!
   private var driver: BattlePanelDriver<AiPanel>!
   private var project: BattleProject { battle.project }

   override func setUpWithError() throws
   {
      battle = try TestBattle()
      driver = BattlePanelDriver(project)
   }

   override func tearDown() { (driver, battle) = (nil, nil) }

   private func add(_ name: String) throws
   {
      driver.host.answer(.text(name))
      try driver.view.press("Add…")
   }

   private func rules(_ list: AiEdits.List) throws -> [AiEdits.Row]
   {
      return try AiEdits.rules(project, XCTUnwrap(driver.view.list(Key.PROFILES).selected), list)
   }

   /// The box of a list of rules: the same buttons are in every one.
   private func box(_ list: AiEdits.List) throws -> Node
   {
      return try XCTUnwrap(driver.view.all.first { $0.label == Key.box(list) })
   }

   func test_profiles_are_added_named_ordered_and_removed() throws
   {
      try add("bold")
      driver.host.answer(.text("calm"))
      try driver.view.press("Copy…")
      XCTAssertEqual(AiEdits.names(project), ["default", "bold", "calm"])
      XCTAssertEqual(try driver.view.list(Key.PROFILES).entries.map(\.text), ["default (default)", "bold", "calm"])

      try driver.view.press("Up")
      XCTAssertEqual(AiEdits.names(project), ["default", "calm", "bold"])
      try driver.view.press("Down")
      XCTAssertEqual(AiEdits.names(project), ["default", "bold", "calm"])
      try driver.view.press("Default")
      XCTAssertEqual(AiEdits.default_name(project), "calm")

      driver.host.answer(.text("quiet"))
      try driver.view.press("Rename…")
      XCTAssertEqual(AiEdits.names(project), ["default", "bold", "quiet"])
      XCTAssertEqual(driver.page.document.undo_label, "Rename AI profile")

      try driver.select(Key.PROFILES, "bold")
      XCTAssertTrue(driver.text(Key.USERS)?.hasPrefix("bold is used by: ") == true)
      try driver.view.press("Remove")
      XCTAssertEqual(AiEdits.names(project), ["default", "quiet"])
      XCTAssertTrue(driver.page.pick("quiet"))
      XCTAssertFalse(driver.page.pick("bold"))
   }

   func test_every_list_of_rules_is_changed() throws
   {
      try project.edit("Item") { project.rows("items")[0]["use"] = "both" }

      // The rule "pipeline" runs the ruleset's own.
      try project.edit_ruleset("Pipeline")
      {
         let step = try PipelineEdits.new_step("let", "extra", "0")
         _ = try PipelineEdits.add_step(project, "ai_score", step)
      }
      try add("bold")

      for list in AiEdits.List.allCases
      {
         let before = try rules(list).count
         let names = list.rules

         for name in names
         {
            try box(list).pick("", name)
            try box(list).press("Add")
            XCTAssertEqual(driver.host.asked.filter { !$0.contains("Name") }, [])
         }

         XCTAssertEqual(try rules(list).suffix(names.count).map(\.rule), names, list.rawValue)
         XCTAssertEqual(try driver.rows(list.rawValue).count, before + names.count)

         if names.count > 1
         {
            try box(list).press("Up")
            XCTAssertEqual(try rules(list).last?.rule, names[names.count - 2])
            try box(list).press("Down")
            XCTAssertEqual(try rules(list).last?.rule, names.last)
         }

         // Every number of every rule, then back to the engine's.
         for row in try rules(list)
         {
            try driver.view.table(list.rawValue).select(row.index)

            for argument in try AiEdits.arguments(list, row.rule)
            {
               try box(list).enter(argument.name, argument.range.hi)
               XCTAssertEqual(try rules(list)[row.index].args[argument.name], .int(argument.range.hi))

               if argument.missing != nil
               {
                  try box(list).press("default \(argument.name)")
                  XCTAssertFalse(try rules(list)[row.index].stated.contains(argument.name))
               }
            }
         }

         if list == .items
         {
            try box(list).pick("item", TestBattle.ITEM)
            XCTAssertEqual(try rules(list).last?.item, TestBattle.ITEM)
         }

         try box(list).press("Remove")
         XCTAssertEqual(try rules(list).count, before + names.count - 1)
      }
   }

   func test_former_flags_become_profiles() throws
   {
      XCTAssertNil(driver.is_enabled(Key.MIGRATE))
      try project.edit("Party")
      {
         _ = try BattleEntries.add(project, "parties", "Rival")
         project.rows("parties")[0]["ai"] = .strings([try XCTUnwrap(BattleAi.FLAG_RULES.keys.first)])
      }
      try driver.view.press(Key.MIGRATE)
      XCTAssertFalse(AiEdits.names(project).isEmpty)
      XCTAssertNil(driver.is_enabled(Key.MIGRATE))
   }
}
