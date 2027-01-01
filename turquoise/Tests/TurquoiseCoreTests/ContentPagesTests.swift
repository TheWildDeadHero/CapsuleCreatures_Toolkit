import XCTest
@testable import TurquoiseCore

/// The Moves, Types, Parties and Presenters pages: every control once, and what it changes.
final class ContentPagesTests: XCTestCase
{
   // -- moves ---------------------------------------------------------------------------------------------------------

   private func moves_page() throws -> ContentPageDriver<MovesPanel>
   {
      return try ContentPageDriver { project in
         _ = try BattleEntries.add(project, "types", "Fire")
         try FlagEdits.add(project, .move_flags, "contact")
         try FlagEdits.add(project, .move_flags, "sound")
         _ = try ResourceEdits.add(project, "uses", ResourceEdits.MOVE)
         _ = try StageEdits.add(project, "crit")
         _ = try PipelineEdits.add_point(project, "power", sources: ["move"])
         _ = try PipelineEdits.add_point(project, "luck", sources: ["move"])
      }
   }

   func test_every_value_of_a_move() throws
   {
      let use = try moves_page()
      let entry = { try use.entry("moves", TestBattle.MOVE) }
      try use.expect("Set type") { try use.view.pick("Type", "Fire") }
      try use.expect("Set category") { try use.view.pick("Category", "support") }
      try use.expect("Set power") { try use.view.enter("Power", 90) }
      try use.expect("Set accuracy") { try use.view.enter("Accuracy %", 80) }
      try use.expect("Accuracy") { try use.view.tick("never misses", true) }
      XCTAssertTrue(try entry().has("accuracy") && entry()["accuracy"].is_null)
      XCTAssertFalse(use.is_enabled("Accuracy %"))
      try use.expect("Accuracy") { try use.view.tick("never misses", false) }
      try use.expect("Set priority") { try use.view.enter("Priority", -2) }
      try use.expect("Set target") { try use.view.pick("Target", "self") }
      try use.expect("Set crit_stage") { try use.view.enter("Crit stage", 1) }

      try entry().set("flags", ["old"])
      try use.expect("Set flags") { try use.view.tick(MovesPanel.Control.flag("sound"), true) }
      try use.expect("Set flags") { try use.view.tick(MovesPanel.Control.flag("contact"), true) }
      XCTAssertEqual(try entry().texts("flags"), ["contact", "sound", "old"])
      try use.expect("Set flags") { try use.view.tick(MovesPanel.Control.flag("sound"), false) }

      try use.view.press("Logic…")
      XCTAssertEqual(use.shown, ["effects move:Nudge"])
   }

   func test_what_a_move_costs() throws
   {
      let use = try moves_page()
      let costs = { try use.view.table(MovesPanel.Control.COSTS) }
      try use.expect("Set uses base") { try use.view.enter(MovesPanel.Control.base("uses"), 15) }
      XCTAssertEqual(try costs().rows.map { $0.map(\.text) },
                     [["hp (battler)", "0", "default: pays nothing"], ["uses (move)", "1", "default"]])
      XCTAssertFalse(use.is_enabled("Default cost"))

      try use.expect("Set uses cost") { try costs().commit(1, 1, " 3 ") }
      XCTAssertEqual(try costs().rows[1].map(\.text), ["uses (move)", "3", "this move"])
      try use.expect_nothing { try costs().commit(1, 1, "3") }
      try use.expect_nothing { try costs().commit(1, 1, "nothing_like_it") }
      XCTAssertEqual(use.host.asked.count, 1)
      try use.expect("Default cost") { try use.view.press("Default cost") }

      // The move a battler without uses falls back to is free.
      try use.project.edit("Fallback")
      {
         use.project.structure.data.child("rules")?["fallback_move"] = .string(TestBattle.MOVE)
      }
      XCTAssertTrue(use.shows("the fallback move (rules.fallback_move) pays nothing"))
   }

   func test_the_point_handlers_of_a_move_are_members_of_its_code() throws
   {
      let use = try moves_page()
      let table = { try use.view.table(PointHandlerTable.Key.TABLE) }
      // The first one starts the move's code, which the battle data then lists; the others change only that code.
      try use.expect("Add point handler") { try use.view.press(PointHandlerTable.Key.ADD) }
      XCTAssertEqual(try table().rows.map { $0.map(\.text) }, [["power", "{ modify by 1; }"]])
      try use.expect("Point handler") { try table().commit(0, 1, "when user.level > 9 { modify by 2; }") }
      try use.expect("Point handler") { try use.view.press(PointHandlerTable.Key.ADD) }
      try use.expect("Point handler") { try table().commit(1, 0, "luck") }
      try use.expect("Point handler") { try use.view.press(PointHandlerTable.Key.UP) }
      XCTAssertEqual(try table().rows.map { $0[0].text }, ["luck", "power"])
      try use.expect("Point handler") { try use.view.press(PointHandlerTable.Key.DOWN) }
      try table().select(0)
      try use.expect("Point handler") { try use.view.press(PointHandlerTable.Key.REMOVE) }
      XCTAssertEqual(try table().rows.count, 1)
      try use.expect_nothing { try table().commit(0, 1, "{ modify") }
   }

   // -- types ---------------------------------------------------------------------------------------------------------

   func test_the_chart_steps_through_the_tiers() throws
   {
      let use = try ContentPageDriver<TypesPanel> { project in
         _ = try BattleEntries.add(project, "types", "Fire")
         _ = try ChartEdits.add_tier(project, "double", q8: 512)
         _ = try ChartEdits.add_tier(project, "none", q8: 0)
      }
      try use.expect("Set color") { try use.view.enter("Color index", 4) }

      let chart = TypeChartPicture(use.project)
      let place = chart.place(attacker: 1, defender: 0)
      let picture = { try use.view.picture(TypesPanel.Control.CHART) }
      try use.expect("Type chart") { try picture().on_event(.press(.left, x: place.x, y: place.y)) }
      XCTAssertEqual(ChartEdits.matchup(use.project, "Fire", "Plain"), "double")
      try use.expect("Type chart") { try picture().on_event(.press(.right, x: place.x, y: place.y)) }
      XCTAssertEqual(ChartEdits.matchup(use.project, "Fire", "Plain"), "normal")
      try use.expect("Type chart") { try picture().on_event(.press(.right, x: place.x, y: place.y)) }
      XCTAssertEqual(ChartEdits.matchup(use.project, "Fire", "Plain"), "none")

      try picture().on_event(.hover(x: place.x, y: place.y))
      XCTAssertTrue(use.shows("Fire attacking Plain: none"))
      try picture().on_event(.leave)
      XCTAssertFalse(use.shows("attacking Plain"))
      try use.expect_nothing { try picture().on_event(.press(.left, x: 0, y: 0)) }
   }

   func test_the_colors_of_tiers() throws
   {
      let use = try ContentPageDriver<TypesPanel> { project in
         _ = try ChartEdits.add_tier(project, "double", q8: 512)
         _ = try ChartEdits.add_tier(project, "most", q8: 4096)
         _ = try ChartEdits.add_tier(project, "half", q8: 128)
         _ = try ChartEdits.add_tier(project, "odd", q8: 300)
         _ = try ChartEdits.add_tier(project, "zero", decisive: "zero")
         try ChartEdits.set_tier(project, "odd", "shade", "#112233")
      }
      let shades = Dictionary(uniqueKeysWithValues: ChartEdits.tier_rows(use.project).map {
         ($0.name ?? "", TypeChartPicture.shade(of: $0) ?? "")
      })
      XCTAssertEqual(shades, ["normal": "", "double": "#bfe8bf", "most": "#60c060", "half": "#f0d0c0",
                              "odd": "#112233", "zero": "#c0c0c0"])
      XCTAssertEqual(TypeChartPicture.text(of: "double", default_tier: "normal"), "double")
      XCTAssertEqual(TypeChartPicture.text(of: "normal", default_tier: "normal"), "")
   }

   // -- parties -------------------------------------------------------------------------------------------------------

   private static let PARTY = "Rivals"

   private func parties_page() throws -> ContentPageDriver<PartiesPanel>
   {
      return try ContentPageDriver { project in
         _ = try BattleEntries.add(project, "parties", ContentPagesTests.PARTY)
         _ = try BattleEntries.add(project, "presenters", "Ann")
         _ = try BattleEntries.add(project, "presenters", "Bob")
         _ = try AiEdits.add(project, "clever")
         _ = try PassiveSlotEdits.add(project, "hidden")
         try RecordEdits.set_party_size(project, 2)
         _ = try RecordEdits.add_engine_role(project, "stat_genes")
      }
   }

   func test_every_value_of_a_party_and_its_presenters() throws
   {
      let use = try parties_page()
      typealias Control = PartiesPanel.Control
      let entry = { try use.entry("parties", ContentPagesTests.PARTY) }
      try use.expect("Set reward") { try use.view.enter("Reward (base)", 20) }
      try use.expect("Set rank") { try use.view.enter("Rank", 0) }
      try use.expect("Set escape") { try use.view.tick("the player may escape", false) }
      XCTAssertEqual(try entry()["escape"], false)
      try use.expect("Set escape") { try use.view.tick("the player may escape", true) }
      XCTAssertFalse(try entry().has("escape"))
      try use.expect("Set AI profile") { try use.view.pick("AI", "clever") }
      let profile = try XCTUnwrap(AiEdits.default_name(use.project))
      try use.expect("Set AI profile") { try use.view.pick("AI", "default (\(profile))") }
      XCTAssertFalse(try entry().has("ai"))

      try use.view.pick(Control.PRESENTER, "Bob")
      try use.expect("Attach Presenter") { try use.view.press(Control.presenter("add")) }
      try use.expect("Attach Presenter") { try use.view.press(Control.presenter("add")) }
      XCTAssertEqual(try entry().texts("presenters"), ["Bob", "Ann"])
      XCTAssertFalse(use.is_enabled(Control.presenter("add")))
      try use.view.list(Control.PRESENTERS).select("1")
      try use.expect("Reorder Presenters") { try use.view.press(Control.presenter("up")) }
      try use.expect("Reorder Presenters") { try use.view.press(Control.presenter("down")) }
      try use.expect("Detach Presenter") { try use.view.press(Control.presenter("remove")) }
      XCTAssertEqual(try entry().texts("presenters"), ["Bob"])
   }

   func test_the_members_of_a_party() throws
   {
      let use = try parties_page()
      typealias Control = PartiesPanel.Control
      let members = { try use.entry("parties", ContentPagesTests.PARTY).objects("members") }

      // A new party starts with a member.
      let start = try members().count
      for _ in start..<2
      {
         try use.expect("Add member") { try use.view.press(Control.ADD_MEMBER) }
      }
      XCTAssertFalse(use.is_enabled(Control.ADD_MEMBER))

      try use.view.list(Control.MEMBERS).select("0")
      let edit = { (work: @escaping () throws -> Void) in try use.expect("Edit members", work) }
      try edit { try use.view.pick(Control.member("species"), TestBattle.OTHER_SPECIES) }
      try edit { try use.view.enter(Control.member("level"), 12) }
      try edit { try use.view.pick(Control.member("item"), TestBattle.ITEM) }
      try edit { try use.view.pick(Control.member("item"), NameChoice.NONE) }
      try edit { try use.view.enter(Control.member("genes"), 3) }
      try edit { try use.view.pick(Control.member("trait"), "Neutral") }
      try edit { try use.view.pick(Control.move(1), TestBattle.MOVE) }
      XCTAssertEqual(try members()[0].texts("moves"), [TestBattle.MOVE])
      try edit { try use.view.pick(Control.move(0), NameChoice.NONE) }
      XCTAssertFalse(try members()[0].has("moves"))
      XCTAssertEqual(try members()[0].text("species"), TestBattle.OTHER_SPECIES)
      XCTAssertEqual(try use.view.list(Control.MEMBERS).entries[0].text, "Ember  Level 12")

      // The slot a member has already is no change; another one is written by name.
      let slots = PassiveSlotEdits.names(use.project)
      try use.expect_nothing { try use.view.pick(Control.member("passive"), slots[0]) }
      try edit { try use.view.pick(Control.member("passive"), slots[1]) }
      XCTAssertEqual(try members()[0].text("passive"), slots[1])

      try use.expect("Remove member") { try use.view.press(Control.REMOVE_MEMBER) }
      XCTAssertEqual(try members().count, 1)
      XCTAssertTrue(use.shows("Rivals wants to battle!"), "\(use.texts)")
   }

   // -- presenters ----------------------------------------------------------------------------------------------------

   func test_every_value_of_a_presenter() throws
   {
      let use = try ContentPageDriver<PresentersPanel> { project in
         _ = try BattleEntries.add(project, "presenters", "Ann")
      }
      let (enter, exit) = (PresentersPanel.Motion.enter, PresentersPanel.Motion.exit)
      let entry = { try use.entry("presenters", "Ann") }

      try use.expect("Set offset") { try use.view.enter("x", -5) }
      try use.expect("Set offset") { try use.view.enter("y", 6) }
      XCTAssertEqual(try entry().array("at")?.integers, [-5, 6])
      let returns = "comes back when its party is defeated or wins"
      try use.expect("Set returns") { try use.view.tick(returns, true) }
      try use.expect("Set returns") { try use.view.tick(returns, false) }

      try use.expect("Set entrance") { try use.view.pick(enter.key("style"), "slide") }
      try use.expect("Set entrance") { try use.view.enter(enter.key("frames"), 30) }
      try use.expect("Set entrance") { try use.view.pick(enter.key("from"), "top") }
      XCTAssertEqual(try entry().child("enter"), JsonObject([("style", "slide"), ("frames", 30), ("from", "top")]))
      try use.expect("Set entrance") { try use.view.pick(enter.key("style"), "fade") }
      XCTAssertEqual(try entry().child("enter"), JsonObject([("style", "fade"), ("frames", 30)]))
      try use.expect("Set entrance") { try use.view.pick(enter.key("style"), "none") }
      XCTAssertEqual(try entry().child("enter"), JsonObject([("style", "none")]))
      XCTAssertFalse(use.is_enabled(enter.key("frames")))

      try use.expect("Set exit") { try use.view.pick(exit.key("when"), "after_intro") }
      try use.expect("Set exit") { try use.view.pick(exit.key("style"), "sequence") }
      try use.expect("Set exit") { try use.view.enter(exit.key("sequence"), "walk.json") }
      let folder = Files.folder(of: use.project.battle.path)
      use.host.answer(.text(Files.join(folder, "motions/run.json")))
      try use.expect("Set exit") { try use.view.press(exit.key("choose")) }
      XCTAssertEqual(try entry().child("exit")?.text("sequence"), "motions/run.json")
      try use.expect("Set exit") { try use.view.pick(exit.key("style"), "stay") }
      XCTAssertEqual(try entry().child("exit"), JsonObject([("style", "stay")]))

      try use.expect("Set intro text") { try use.view.enter("Intro", "{party} is here with a {@move}!") }
      XCTAssertTrue(use.shows("Reads: (party) is here with a Move!"), "\(use.texts)")
      try use.expect("Set defeat text") { try use.view.enter("Defeat", "{who}") }
      XCTAssertTrue(use.texts.contains { $0.contains("{who}") || $0.contains("who") })
      try use.expect("Set defeat text") { try use.view.enter("Defeat", "") }
      try use.expect("Set victory text") { try use.view.enter("Victory", "Ha!") }
      XCTAssertTrue(use.shows("show it yet"))
   }

   func test_the_preview_plays_the_motion() throws
   {
      let use = try ContentPageDriver<PresentersPanel> { project in
         _ = try BattleEntries.add(project, "presenters", "Ann")
         try BattleEntries.set_field(project, "presenters", "Ann", "sprite", "sprite:Ann")
         try BattleEntries.set_field(project, "presenters", "Ann", "enter", ["style": "slide", "frames": 8])
      }
      let stage = try XCTUnwrap(use.page.inner_panels.first as? PresenterStage)
      let screen = { try use.view.picture(PresenterStage.Key.SCREEN).image.rgba }
      let standing = try screen()
      XCTAssertTrue(use.shows("size guessed"))

      try stage.view().press("Play")
      XCTAssertTrue(stage.is_running)
      Thread.sleep(forTimeInterval: 0.1)
      use.host.run_waiting()
      let moving = try stage.view().picture(PresenterStage.Key.SCREEN).image.rgba
      XCTAssertNotEqual(moving, standing)
      try stage.view().press("Stop")
      XCTAssertFalse(stage.is_running)

      let count = stage.frames.count
      try stage.view().pick(PresenterStage.Key.CUE, "Enter, then exit")
      XCTAssertGreaterThan(stage.frames.count, count)
      try stage.view().enter(PresenterStage.Key.SIDE, 0)
      try stage.view().pick("preview_format", "Single")
      try stage.view().press("Play")
      use.page.leave()
      XCTAssertFalse(stage.is_running)
   }
}
