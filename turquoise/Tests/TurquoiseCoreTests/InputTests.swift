import XCTest
@testable import TurquoiseCore

final class InputTests: XCTestCase
{
   func test_a_fast_drag_skips_no_cell()
   {
      var stroke = MapStroke(from: Cell(0, 0), is_rectangle: false)
      stroke.extend(to: Cell(5, -2))
      stroke.extend(to: Cell(5, -2))
      XCTAssertEqual(stroke.cells.first, Cell(0, 0))
      XCTAssertEqual(stroke.cells.last, Cell(5, -2))

      for (a, b) in zip(stroke.cells, stroke.cells.dropFirst())
      {
         XCTAssertEqual(max(abs(a.x - b.x), abs(a.y - b.y)), 1)
      }
   }

   func test_a_rectangle_starts_at_its_top_left_whichever_way_it_was_dragged()
   {
      var stroke = MapStroke(from: Cell(3, 3), is_rectangle: true)
      stroke.extend(to: Cell(1, 2))
      XCTAssertEqual(stroke.area, CellArea(1, 2, 3, 2))
      XCTAssertEqual(stroke.cells.first, Cell(1, 2))
   }

   func test_the_palette_finds_pictures_and_rectangles() throws
   {
      let first = PaletteSection(tileset: "a", names: ["a/0", "a/1", "a/2", "a/3"])
      let second = PaletteSection(tileset: "b", names: ["b/0"])
      let picture = Double(PaletteLayout.PICTURE)
      let layout = PaletteLayout([first, second], width: picture * 3 + 10)
      XCTAssertEqual(layout.columns, 3)

      for (name, x, y) in layout.pictures
      {
         let found = try XCTUnwrap(layout.position(x: Double(x + 1), y: Double(y + 1)))
         XCTAssertEqual(layout.name(at: found), name)
      }

      XCTAssertNil(layout.position(x: picture * 2, y: picture * 1.5))
      let top = PalettePosition(section: 0, column: 0, row: 0)
      let block = layout.stamp(from: top, to: PalettePosition(section: 0, column: 1, row: 1))
      XCTAssertEqual(block?.names, ["a/0", "a/1", "a/3"])
      XCTAssertNil(layout.stamp(from: top, to: PalettePosition(section: 1, column: 0, row: 0)))
   }
}
