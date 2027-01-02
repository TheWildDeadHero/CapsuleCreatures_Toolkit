import XCTest
@testable import TurquoiseCore

/// The pages of the Logic group on a copy of the engine's Starter sample, which has logic of every kind.
final class LogicPagesSampleTests: XCTestCase
{
   private var folder = ""
   private var project: BattleProject!

   override func setUpWithError() throws
   {
      let engine = ProcessInfo.processInfo.environment["TURQUOISE_TEST_ENGINE"] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "TURQUOISE_TEST_ENGINE names no engine")
      setenv("CAPSULE_ENGINE", engine, 1)
      folder = Files.join(FileManager.default.temporaryDirectory.path, "turquoise-logic-\(UUID().uuidString)")
      try FileManager.default.copyItem(atPath: Files.join(engine, "samples/starter"), toPath: folder)
      project = try BattleProject.open(Files.join(folder, "battle.json"))
   }

   override func tearDown()
   {
      project = nil
      unsetenv("CAPSULE_ENGINE")
      try? FileManager.default.removeItem(atPath: folder)
   }

   func test_every_owner_and_statement_is_shown() throws
   {
      let driver = BattlePanelDriver<EffectsPanel>(project)
      let owners = try driver.entries(EffectsPanel.Key.OWNERS).filter { !$0.has_entries && $0.style != .heading }
      XCTAssertFalse(owners.isEmpty)

      for owner in owners
      {
         try driver.select(EffectsPanel.Key.OWNERS, owner.id)
         XCTAssertEqual(driver.page.reference, owner.id)
         let before = try LogicOwners.text(project, owner.id)

         for row in try driver.entries(BlockEditor.Key.ROWS)
         {
            try driver.select(BlockEditor.Key.ROWS, row.id)

            // Every expression as it is can be read, and leaving it changes nothing.
            for field in driver.page.blocks.expression_fields
            {
               try driver.view.code(BlockEditor.Key.field(field.name)).finish()
            }
         }

         XCTAssertEqual(try LogicOwners.text(project, owner.id), before)
      }

      XCTAssertEqual(driver.host.asked, [])
      XCTAssertFalse(project.dirty)
   }

   func test_every_pipeline_formula_and_profile_is_shown() throws
   {
      let pipelines = BattlePanelDriver<PipelinesPointsPanel>(project)

      for name in PipelineEdits.NAMES
      {
         XCTAssertTrue(pipelines.page.pick(name))
         let steps = try pipelines.view.list(PipelinesPointsPanel.Key.STEPS).entries
         XCTAssertTrue(steps.allSatisfy { $0.detail.hasPrefix("-> ") }, name)

         for step in steps
         {
            try pipelines.select(PipelinesPointsPanel.Key.STEPS, step.id)
         }
      }

      let rules = BattlePanelDriver<RulesPanel>(project)
      XCTAssertTrue(try rules.rows(RulesPanel.Key.FORMULAS).allSatisfy { $0[4].hasPrefix("[") })
      let ai = BattlePanelDriver<AiPanel>(project)

      for name in AiEdits.names(project)
      {
         try ai.select(AiPanel.Key.PROFILES, name)
      }

      XCTAssertFalse(project.dirty)
   }
}
