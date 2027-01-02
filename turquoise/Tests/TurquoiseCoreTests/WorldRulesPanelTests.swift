import XCTest
@testable import TurquoiseCore

/// Uses the tabs of the world's own rules as a user does: levels, movement modes, behaviors and interactions.
final class WorldRulesPanelTests: XCTestCase
{
   private static let NAME_COLUMN = 1
   private static let MEETS_COLUMN = 2

   private var folder = ""
   private let page = WorldPage()
   private let host = SilentHost()

   override func setUpWithError() throws
   {
      folder = NSTemporaryDirectory() + "turquoise-" + UUID().uuidString
      try JsonText.save(folder + "/world.json", .object(JsonObject([
         ("schema", .string(MapFormat.WORLD_SCHEMA)), ("tilesets", .object(JsonObject())),
         ("maps", .object(JsonObject()))])))
      page.host = host
      try page.open(folder + "/world.json")
   }

   override func tearDownWithError() throws { try FileManager.default.removeItem(atPath: folder) }

   private var data: JsonObject { page.session?.world.file.data ?? JsonObject() }

   private func add(_ name: String) throws
   {
      host.answer(.text(name))
      try page.view().press("Add...")
   }

   func test_the_first_change_writes_the_levels_out_and_the_default_takes_them_back() throws
   {
      try page.view().show_tab(WorldPage.Part.LEVELS)
      XCTAssertNil(data.array(LevelEdits.KEY))

      try page.view().table(LevelsPanel.TABLE).commit(1, WorldRulesPanelTests.MEETS_COLUMN, "1, bridge")
      XCTAssertEqual(data.array(LevelEdits.KEY)?.count, Elevation.COUNT)
      try page.view().table(LevelsPanel.TABLE).commit(Elevation.COUNT - 1, WorldRulesPanelTests.NAME_COLUMN, "deck")
      XCTAssertEqual(data.objects(LevelEdits.KEY)[1].array("meets")?.items, [1, "deck"])

      try page.view().press("Engine default")
      XCTAssertNil(data.array(LevelEdits.KEY))
   }

   func test_a_level_the_engine_refuses_is_told_and_changes_nothing() throws
   {
      try page.view().show_tab(WorldPage.Part.LEVELS)
      try page.view().table(LevelsPanel.TABLE).commit(1, WorldRulesPanelTests.MEETS_COLUMN, "nobody")
      XCTAssertEqual(host.asked.count, 1)
      XCTAssertNil(data.array(LevelEdits.KEY))
   }

   func test_a_mode_is_added_and_behaviors_follow_its_name() throws
   {
      try page.view().show_tab(WorldPage.Part.MODES)
      try add("bike")
      try page.view().pick("Walk speed (pixels per frame)", "4")

      try page.view().show_tab(WorldPage.Part.BEHAVIORS)
      try add("mud")
      try page.view().tick("Entered by every movement mode", false)
      try page.view().list(BehaviorsPanel.PASSABLE).tick?("foot", false)
      XCTAssertEqual(data.objects(BehaviorEdits.KEY).last?.texts(ModeEdits.PASSABLE), ["bike"])

      try page.view().show_tab(WorldPage.Part.MODES)
      host.answer(.text("cycle"))
      try page.view().press("Rename...")
      XCTAssertEqual(data.objects(BehaviorEdits.KEY).last?.texts(ModeEdits.PASSABLE), ["cycle"])
      XCTAssertEqual(ModeEdits.rows(data).last?.walk, 4)
   }

   func test_a_ledge_keeps_one_kind_and_a_direction() throws
   {
      try page.view().show_tab(WorldPage.Part.BEHAVIORS)
      try add("cliff")
      try page.view().pick("Does", "ledge")
      try page.view().pick("Direction", "left")
      try page.view().pick("Does", "slide")
      let cliff = data.objects(BehaviorEdits.KEY).last
      XCTAssertEqual(cliff?["slide"], true)
      XCTAssertEqual(cliff?.has("ledge"), false)
   }

   func test_a_door_is_bound_to_a_metatile_and_changed() throws
   {
      try page.view().show_tab(WorldPage.Part.DOORS)
      try page.view().enter("Metatile", "gate")
      try page.view().enter("Door", "gate")
      try page.view().press("Add")
      XCTAssertEqual(host.asked.last, "Add door binding: world door binding 0: door names a door asset (\"door:NAME\")")

      try page.view().enter("Door", "door:gate")
      try page.view().press("Add")
      try page.view().enter("Metatile", "arch")
      try page.view().press("Apply")
      XCTAssertEqual(data.objects(DoorBindingEdits.KEY).first?.text("metatile"), "arch")

      try page.view().press("Remove")
      XCTAssertFalse(data.has(DoorBindingEdits.KEY))
   }

   func test_the_draw_order_keeps_only_what_differs_from_the_default() throws
   {
      try page.view().show_tab(WorldPage.Part.DOORS)
      try page.view().enter("bias", 0)
      try page.view().enter("base 3", 2)
      XCTAssertEqual(data.child(DrawOrderEdits.KEY)?.keys, ["bias", DrawOrderEdits.BASE])

      try page.view().enter("bias", DrawOrder.DEFAULTS["bias"] ?? 0)
      try page.view().enter("base 3", 0)
      XCTAssertFalse(data.has(DrawOrderEdits.KEY))
      XCTAssertNoThrow(try page.view().picture(WorldDoorsPanel.PREVIEW))
   }

   func test_rules_are_added_moved_and_checked_with_the_scripts() throws
   {
      try Files.write(folder + "/main.script", Array("script talk { close_msg; }\n".utf8))
      try JsonText.save(folder + "/scripts.json", .object(JsonObject([
         ("schema", .string(ScriptSettings.SCHEMA)), ("sources", ["main.script"])])))
      try page.view().show_tab(WorldPage.Part.INTERACTIONS)
      try page.view().enter("Script", "talk")
      try page.view().press("Add")
      try page.view().pick("Facing", "up")
      try page.view().press("Add")
      try page.view().press("Up")
      let rules = InteractionEdits.rules(data).compactMap(\.object)
      XCTAssertEqual(rules.map { $0.text(InteractionEdits.FACING) }, ["up", nil])

      try page.view().press("Down")
      let names = WorldScripts.Names(scripts: ["talk"], file: "/scripts.json")
      XCTAssertEqual(InteractionEdits.problems(data, names),
                     ["warning: rule 1 (normal -> talk) never runs: rule 0 is tried first and holds whenever it does"])
   }
}
