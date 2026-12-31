import XCTest
@testable import TurquoiseCore

final class DocumentTests: XCTestCase
{
   private func make() throws -> Document
   {
      return try Document(data: JsonObject([("schema", "test/1"), ("n", 0)]), path: "test.json", schema: "test/1")
   }

   private func set(_ document: Document, _ value: Int) throws
   {
      try document.edit("Set \(value)") { document.data["n"] = .int(value) }
   }

   private func value(_ document: Document) -> Int? { document.data.integer("n") }

   func test_undo_and_redo_go_through_the_steps() throws
   {
      let document = try make()
      try set(document, 1)
      try set(document, 2)
      XCTAssertTrue(document.undo())
      XCTAssertEqual(value(document), 1)
      XCTAssertEqual(document.redo_label, "Set 2")
      XCTAssertTrue(document.redo())
      XCTAssertEqual(value(document), 2)
      XCTAssertFalse(document.redo())
   }

   func test_a_change_that_changes_nothing_makes_no_step() throws
   {
      let document = try make()
      try set(document, 0)
      XCTAssertNil(document.undo_label)
      XCTAssertFalse(document.dirty)
   }

   func test_an_edit_that_fails_leaves_the_document_as_it_was() throws
   {
      let document = try make()

      XCTAssertThrowsError(try document.edit("Broken")
      {
         document.data["n"] = 5
         throw DocumentError("no")
      })

      XCTAssertEqual(value(document), 0)
      XCTAssertNil(document.undo_label)
   }

   func test_a_new_step_forgets_what_was_undone() throws
   {
      let document = try make()
      try set(document, 1)
      _ = document.undo()
      try set(document, 2)
      XCTAssertNil(document.redo_label)
   }

   func test_history_keeps_its_newest_steps() throws
   {
      let forgotten = 5
      let document = try make()

      for i in 1...Document.HISTORY_LIMIT + forgotten
      {
         try set(document, i)
      }

      var undone = 0

      while document.undo()
      {
         undone += 1
      }

      XCTAssertEqual(undone, Document.HISTORY_LIMIT)
      XCTAssertEqual(value(document), forgotten)
   }

   func test_a_group_is_undone_and_redone_in_every_document() throws
   {
      let (a, b) = (try make(), try make())

      try EditGroup.run("Both")
      {
         try set(a, 1)
         try set(b, 1)
      }

      try set(b, 2)

      // b's newer step comes off with the group: the files never disagree.
      XCTAssertTrue(a.undo())
      XCTAssertEqual([value(a), value(b)], [0, 0])
      XCTAssertTrue(b.redo())
      XCTAssertEqual([value(a), value(b)], [1, 1])
      XCTAssertEqual(b.redo_label, "Set 2")
   }

   func test_a_group_that_fails_is_reverted_in_every_document() throws
   {
      let (a, b) = (try make(), try make())
      try set(a, 7)
      _ = a.undo()

      XCTAssertThrowsError(try EditGroup.run("Both")
      {
         try set(a, 1)
         try set(b, 1)
         throw DocumentError("no")
      })

      XCTAssertEqual([value(a), value(b)], [0, 0])
      XCTAssertFalse(b.dirty)
      XCTAssertEqual(a.redo_label, "Set 7")
   }

   func test_a_step_dropped_from_one_document_takes_its_group_along() throws
   {
      let (a, b) = (try make(), try make())

      try EditGroup.run("Both")
      {
         try set(a, 1)
         try set(b, 1)
      }

      _ = a.undo()
      try set(a, 3)
      XCTAssertNil(b.redo_label)
   }
}
