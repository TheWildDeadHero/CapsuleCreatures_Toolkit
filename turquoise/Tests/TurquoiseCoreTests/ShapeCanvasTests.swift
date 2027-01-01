import XCTest
@testable import TurquoiseCore

/// What the engine's asset compiler says about polygons.
final class ShapeCanvasTests: XCTestCase
{
   private static let SIZE = 8
   private static let COLORS = 1

   private func problem(_ points: String, color: Int = 1) throws -> String?
   {
      let shape = try JsonText.parse("{\"shape\": \"polygon\", \"points\": \(points), \"color\": \(color)}")
      var canvas = ShapeCanvas(w: ShapeCanvasTests.SIZE, h: ShapeCanvasTests.SIZE)

      do
      {
         try canvas.draw(shape, color_count: ShapeCanvasTests.COLORS, "s")
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   func test_points_are_checked_before_the_color() throws
   {
      XCTAssertNil(try problem("[[0, 0], [7, 0], [0, 7]]"))
      XCTAssertEqual(try problem("[[0, 0], [7, 0]]"), "s: polygon needs at least 3 points")
      XCTAssertEqual(try problem("[[0, 0], [7, 0], [0]]", color: 9), "s: polygon points are [x, y]")
      XCTAssertEqual(try problem("[[0, 0], [7, 0], [0, true]]"), "s: polygon points are [x, y]")
   }
}
