import XCTest
@testable import TurquoiseCore

/// The Passives / Items page: every control of its three tabs once, and what it changes.
final class HolderPagesTests: XCTestCase
{
   private func page(_ tab: PassivesItemsPanel.Tab) throws -> ContentPageDriver<PassivesItemsPanel>
   {
      let use = try ContentPageDriver<PassivesItemsPanel>(sample: "field")
      try use.view.show_tab(tab.rawValue)
      return use
   }

   func test_the_passives_tab() throws
   {
      let use = try page(.passives)
      XCTAssertEqual(use.page.title, "Passives / Held items")
      let name = try XCTUnwrap(use.project.names_of("passives").first)
      XCTAssertTrue(use.page.pick("passives:\(name)"))
      try use.expect("Announce")
      {
         try use.view.tick("Announced (the battle shows it when its logic says announce;)", true)
      }
      XCTAssertEqual(try use.entry("passives", name).has("announce"), false)
      XCTAssertTrue(use.shows("Named by: "))
      try use.view.press("Logic…")
      XCTAssertEqual(use.shown, ["effects passive:\(name)"])

      use.host.answer(.text("Spare"))
      try use.expect("New Passive") { try use.view.press("New…") }
      XCTAssertTrue(use.shows("Named by: nothing"))
      try use.expect("Copy Passive") { try use.view.press("Copy") }
      use.host.answer(.text("Spare two"))
      try use.expect("Rename") { try use.view.press("Rename…") }
      try use.expect("Move") { try use.view.press("Up") }
      try use.expect("Move") { try use.view.press("Down") }
      try use.expect("Delete Passive") { try use.view.press("Delete") }
   }

   func test_the_bag_and_use_of_an_item() throws
   {
      let use = try page(.items)
      XCTAssertTrue(use.page.pick("Loose Stone"))
      let entry = { try use.entry("items", "Loose Stone") }
      try use.expect("Item pocket") { try use.view.pick("Pocket", "goods") }
      try use.expect("Item price") { try use.view.enter("Price", 25) }
      try use.expect("Item use") { try use.view.pick("Use", "field") }
      try use.expect("Item target") { try use.view.pick("Target", "member") }
      try use.expect("Item holdable") { try use.view.tick("Holdable", false) }
      try use.expect("Item consumed") { try use.view.tick("Consumed", false) }
      try use.expect("Item allow_eggs") { try use.view.tick("Usable on eggs", true) }
      XCTAssertEqual(try entry().text("pocket"), "goods")
      XCTAssertEqual(try entry().integer("price"), 25)
      try use.expect("Item pocket") { try use.view.pick("Pocket", NameChoice.NONE) }

      XCTAssertTrue(use.page.pick("items:Badge"))
      try use.expect("Item key") { try use.view.tick("Key item", false) }
      try use.view.press("Logic…")
      XCTAssertEqual(use.shown, ["effects item:Badge"])
   }

   func test_what_using_an_item_does() throws
   {
      let use = try page(.items)
      XCTAssertTrue(use.page.pick("Loose Stone"))
      let logic = { try use.view.code(ItemsTab.Control.USE_LOGIC).text }
      XCTAssertTrue(try logic().contains("no use logic"))
      try use.expect("Add use logic") { try use.view.press(ItemsTab.Control.add("use_field")) }
      XCTAssertTrue(try logic().contains("# use field: on use_field"))
      XCTAssertFalse(use.is_enabled(ItemsTab.Control.add("use_field")))
      try use.expect("Add use logic") { try use.view.press(ItemsTab.Control.add("use_battle")) }

      XCTAssertTrue(use.page.pick("Quiet Bell"))
      XCTAssertTrue(use.shows("does not recruit (no recruit rules: Structure > Recruit)"))
      try use.view.enter("Recruit bonus", 30)
      try use.expect("Recruit logic") { try use.view.press(ItemsTab.Control.RECRUIT) }
      XCTAssertTrue(use.shows("recruits with bonus 30"))

      XCTAssertTrue(use.page.pick("Charm"))
      XCTAssertEqual(use.value("Recruit bonus"), "10")
      XCTAssertTrue(use.shows("starts none"))
      try use.view.pick("Field effect", "glow")
      try use.view.enter(ItemsTab.Control.EFFECT_AMOUNT, 12)
      try use.expect("Item field effect") { try use.view.press(ItemsTab.Control.START_EFFECT) }
      XCTAssertTrue(use.shows("starts glow for 12 minutes"))
   }

   func test_the_shops() throws
   {
      let use = try page(.shops)
      let sold = { try use.view.list(ShopsTab.Key.ITEMS).entries }
      XCTAssertEqual(try sold().map { "\($0.text) \($0.detail)" }, ["Salve 10", "Ether 30", "Disc Burst 70"])

      try use.view.pick("Item", "Charm")
      try use.expect("Shop item") { try use.view.press(ShopsTab.Key.ADD) }
      XCTAssertEqual(try sold().last?.text, "Charm")
      try use.view.list(ShopsTab.Key.ITEMS).select("0")
      try use.expect("Shop item") { try use.view.press(ShopsTab.Key.REMOVE) }
      XCTAssertEqual(try sold().first?.text, "Ether")

      use.host.answer(.text("Corner"))
      try use.expect("Add shop") { try use.view.press("New…") }
      XCTAssertTrue(try sold().isEmpty)
      use.host.answer(.text("Market"))
      try use.expect("Rename shop") { try use.view.press("Rename…") }
      try use.expect("Remove shop") { try use.view.press("Delete") }
      try use.view.list(ShopsTab.Key.SHOPS).select("Stall")
      XCTAssertEqual(try sold().count, 3)
   }
}
