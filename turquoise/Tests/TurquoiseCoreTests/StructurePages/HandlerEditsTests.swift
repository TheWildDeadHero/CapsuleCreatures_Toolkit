import XCTest
@testable import TurquoiseCore

/// Point handlers as the structure keeps them and as effect code has them.
final class HandlerEditsTests: StructurePageCase
{
   private func code(_ list: String, _ name: String) throws -> [String]
   {
      return try HolderEdits.handlers(project, list, name).map { $0.code.words }
   }

   /// Adds, changes, moves and removes handlers of an entry.
   private func check(_ list: String, _ name: String) throws
   {
      let point = try XCTUnwrap(HolderEdits.point_choices(project, list).first)
      let before = try code(list, name)
      let (first, second) = (before.count, before.count + 1)

      try project.edit("Handlers")
      {
         for place in [first, second]
         {
            XCTAssertEqual(try HolderEdits.add_handler(project, list, name, point, choices: nil), place)
         }

         try HolderEdits.set_handler(project, list, name, second, point: nil, code: "{ modify by 2; }", choices: nil)
         XCTAssertTrue(try HolderEdits.move_handler(project, list, name, second, by: -1))
         XCTAssertFalse(try HolderEdits.move_handler(project, list, name, second, by: 1))
      }

      XCTAssertTrue(try code(list, name)[first].contains("2"))
      XCTAssertEqual(project.target_problems(), [])
      XCTAssertThrowsError(try project.edit("Code")
      {
         try HolderEdits.set_handler(project, list, name, first, point: nil, code: "nonsense", choices: nil)
      })
      try project.edit("Remove")
      {
         try HolderEdits.remove_handler(project, list, name, second)
         try HolderEdits.remove_handler(project, list, name, first)
      }
      XCTAssertEqual(try code(list, name), before)
      XCTAssertThrowsError(try project.edit("Remove") { try HolderEdits.remove_handler(project, list, name, -1) })
   }

   func test_every_kind_of_list() throws
   {
      var checked = 0

      for list in PointHandlers.OWNER_LISTS where try !HolderEdits.point_choices(project, list).isEmpty
      {
         if let name = project.names_of(list).first
         {
            try check(list, name)
            checked += 1
         }
      }

      XCTAssertGreaterThan(checked, 1)
   }
}
