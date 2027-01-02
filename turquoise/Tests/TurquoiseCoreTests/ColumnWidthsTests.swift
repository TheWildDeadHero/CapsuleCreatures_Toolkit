import XCTest
@testable import TurquoiseCore

final class ColumnWidthsTests: XCTestCase
{
   private typealias Column = ColumnWidths.Column

   func test_columns_have_what_they_need_and_what_the_page_gives()
   {
      let columns = [Column(needed: 50, wanted: 90), Column(needed: 120, wanted: 80), Column(needed: 30)]
      XCTAssertEqual(ColumnWidths.widths(of: columns, in: 400), [90, 120, 30])
   }

   func test_what_the_page_gives_is_taken_back_first()
   {
      let columns = [Column(needed: 50, wanted: 150), Column(needed: 100, wanted: 200)]
      XCTAssertEqual(ColumnWidths.widths(of: columns, in: 250), [100, 150])
   }

   func test_the_widest_columns_give_way()
   {
      let columns = [Column(needed: 40), Column(needed: 300), Column(needed: 500)]
      XCTAssertEqual(ColumnWidths.widths(of: columns, in: 440), [40, 200, 200])
   }

   func test_a_table_without_room_scrolls()
   {
      let columns = [Column(needed: 20), Column(needed: 300), Column(needed: 500)]
      XCTAssertEqual(ColumnWidths.widths(of: columns, in: 50), [20, ColumnWidths.LEAST, ColumnWidths.LEAST])
      XCTAssertEqual(ColumnWidths.widths(of: [], in: 50), [])
   }
}
