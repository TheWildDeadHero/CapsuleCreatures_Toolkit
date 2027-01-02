import XCTest
@testable import TurquoiseCore

/// The Messages and Other data pages: every control once, and what it changes.
final class MessageDataPagesTests: XCTestCase
{
   private typealias Messages = MessagesPanel.Control

   func test_the_messages() throws
   {
      let use = try ContentPageDriver<MessagesPanel>()
      let rows = { try use.view.table(Messages.MESSAGES).rows.map { $0.map(\.text) } }
      let place = { (key: String) in try XCTUnwrap(rows().firstIndex { $0[1] == key }) }

      use.host.answer(.text("greeting"))
      try use.expect("Add message") { try use.view.press("Add message…") }
      XCTAssertTrue(use.shows("1 of at most"))
      XCTAssertTrue(use.shows("greeting (a message of the battle's own) is named by: nothing in the data or logic"))
      try use.expect("Set message") { try use.view.table(Messages.MESSAGES).commit(place("greeting"), 4, "Hello!") }
      try use.expect_nothing { try use.view.table(Messages.MESSAGES).commit(place("greeting"), 4, "Hello!") }
      XCTAssertEqual(MessageEdits.given(use.project).text("greeting"), "Hello!")

      // What the engine can't write is refused; where the data has it, it is told beside the text.
      try use.expect_nothing { try use.view.table(Messages.MESSAGES).commit(place("greeting"), 4, "Hi \u{1F600}") }
      XCTAssertEqual(use.host.asked.last?.hasPrefix("Set message: "), true)
      try use.project.edit("Break") { MessageEdits.given(use.project).set("greeting", "Hi \u{1F600}") }
      XCTAssertFalse(try rows()[place("greeting")][5].isEmpty)

      try use.expect("Rename message") { try use.view.table(Messages.MESSAGES).commit(place("greeting"), 1, "welcome") }
      use.host.answer(.text("farewell"))
      try use.expect("Rename message") { try use.view.press("Rename…") }
      XCTAssertTrue(MessageEdits.given(use.project).has("farewell"))
      try use.expect("Remove message") { try use.view.press("Remove") }

      let optional = try XCTUnwrap(MessageEdits.rows(use.project).first { $0.kind == .optional && $0.given }?.key)
      try use.project.edit("Leave out") { MessageEdits.given(use.project).set(optional, nil) }
      XCTAssertEqual(try rows()[place(optional)][4], "-")
      try use.expect_nothing { try use.view.table(Messages.MESSAGES).commit(place(optional), 4, "No") }
      try use.view.pick(Messages.OPTIONAL, optional)
      try use.expect("Add message") { try use.view.press("Add optional") }
      XCTAssertTrue(use.shows("\(optional) (the engine says it where the data names it)"))

      try use.view.table(Messages.MESSAGES).select(0)
      XCTAssertFalse(use.is_enabled("Remove"))
      XCTAssertFalse(use.is_enabled("Rename…"))
      XCTAssertTrue(use.shows("(the engine says it)"))
   }

   func test_the_traits() throws
   {
      let use = try ContentPageDriver<DataPanel>()
      XCTAssertTrue(use.shows("In battle.json"))
      use.host.answer(.text("Bold"))
      try use.expect("New Trait") { try use.view.press("New…") }
      let json = { try use.view.code(DataPanel.Control.JSON) }

      try json().commit("{\"name\": \"Brave\",\n oops}")
      XCTAssertTrue(use.shows("Not applied yet."))
      try use.expect_nothing { try use.view.press("Apply") }
      XCTAssertTrue(use.shows("(line 2)"), "\(use.texts)")
      try json().commit("{\"label\": 1}")
      try use.expect_nothing { try use.view.press("Apply") }
      XCTAssertTrue(use.shows("An entry is an object with a \"name\"."))

      try json().commit("{\"name\": \" Brave \", \"note\": \"x\"}")
      try use.expect("Edit Trait") { try use.view.press("Apply") }
      XCTAssertEqual(try use.entry("traits", "Brave").text("note"), "x")
      XCTAssertFalse(use.shows("Not applied yet."))

      // Another entry discards what was typed.
      try json().commit("{}")
      let other = try XCTUnwrap(use.project.names_of("traits").first)
      use.host.answer(.text("Calm"))
      try use.view.press("New…")
      try use.view.list(DataPanel.Control.ENTRIES).select(other)
      XCTAssertTrue(try json().text.contains("\"name\": \"\(other)\""))
      try use.expect("Delete Trait") { try use.view.press("Delete") }
   }

   func test_the_sections_of_the_structure() throws
   {
      let use = try ContentPageDriver<DataPanel>()
      try use.view.pick(DataPanel.Control.SECTION, "rules")
      XCTAssertTrue(use.shows("In structure.json"))
      XCTAssertTrue(use.page.document === use.project.structure)
      let rules = use.project.data_of("rules").child("rules") ?? JsonObject()
      let changed = rules.copy()
      changed.set("note", "kept")
      try use.view.code(DataPanel.Control.JSON).commit(JsonText.format(.object(changed)))
      try use.expect("Edit rules") { try use.view.press("Apply") }
      XCTAssertEqual(use.project.data_of("rules").child("rules")?.text("note"), "kept")
      XCTAssertTrue(use.page.pick("monster_layout"))
      XCTAssertEqual(use.value(DataPanel.Control.SECTION), "monster_layout")
   }
}
