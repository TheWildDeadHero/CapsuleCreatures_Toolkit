import XCTest
@testable import TurquoiseCore

final class SplitSizesTests: XCTestCase
{
   private static let LIST = SplitSizes.Pane(wanted: 220, least: 120, stretches: false)
   private static let MIDDLE = SplitSizes.Pane(wanted: nil, least: 120, stretches: true)
   private static let SIDE = SplitSizes.Pane(wanted: 320, least: 120, stretches: false)

   func test_a_pane_that_stretches_takes_what_the_others_leave()
   {
      XCTAssertEqual(SplitSizes.sizes(of: [Self.LIST, Self.MIDDLE, Self.SIDE], in: 1000), [220, 460, 320])
   }

   func test_the_others_shrink_when_there_is_little_room()
   {
      let sizes = SplitSizes.sizes(of: [Self.LIST, Self.MIDDLE, Self.SIDE], in: 510)
      XCTAssertEqual(sizes, [170, 120, 220])
   }

   func test_with_too_little_room_all_shrink()
   {
      XCTAssertEqual(SplitSizes.sizes(of: [Self.LIST, Self.MIDDLE, Self.SIDE], in: 180), [60, 60, 60])
      XCTAssertEqual(SplitSizes.sizes(of: [Self.LIST, Self.MIDDLE], in: -5), [0, 0])
      XCTAssertEqual(SplitSizes.sizes(of: [], in: 100), [])
   }

   func test_without_one_that_stretches_all_do()
   {
      XCTAssertEqual(SplitSizes.sizes(of: [Self.LIST, Self.SIDE], in: 1080), [440, 640])
   }

   func test_panes_without_a_wish_share_equally()
   {
      XCTAssertEqual(SplitSizes.sizes(of: [Self.MIDDLE, Self.MIDDLE, Self.LIST], in: 620), [200, 200, 220])
   }

   func test_none_gets_less_than_its_least()
   {
      let small = SplitSizes.Pane(wanted: 130, least: 120, stretches: true)
      let large = SplitSizes.Pane(wanted: 1000, least: 120, stretches: true)
      XCTAssertEqual(SplitSizes.sizes(of: [small, large], in: 400), [120, 280])
   }

   func test_a_pane_that_wants_little_may_be_small()
   {
      let narrow = SplitSizes.Pane(wanted: 60, least: 120, stretches: false)
      XCTAssertEqual(SplitSizes.sizes(of: [narrow, Self.MIDDLE], in: 400), [60, 340])
   }

   func test_dragging_moves_length_between_neighbours()
   {
      let panes = [Self.LIST, Self.MIDDLE, Self.SIDE]
      let start = SplitSizes.sizes(of: panes, in: 1000)
      XCTAssertEqual(SplitSizes.dragged(start, panes, line: 0, by: 30), [250, 430, 320])
      XCTAssertEqual(SplitSizes.dragged(start, panes, line: 0, by: -500), [120, 560, 320])
      XCTAssertEqual(SplitSizes.dragged(start, panes, line: 1, by: 500), [220, 660, 120])
      XCTAssertEqual(SplitSizes.dragged(start, panes, line: 2, by: 10), start)
   }

   func test_dragged_lengths_stay_in_the_same_space()
   {
      let panes = [Self.LIST, Self.MIDDLE, Self.SIDE]
      let moved = SplitSizes.dragged(SplitSizes.sizes(of: panes, in: 1000), panes, line: 0, by: 40)
      let kept = zip(panes, moved).map { SplitSizes.Pane(wanted: $1, least: $0.least, stretches: $0.stretches) }
      XCTAssertEqual(SplitSizes.sizes(of: kept, in: 1000), moved)
   }
}
