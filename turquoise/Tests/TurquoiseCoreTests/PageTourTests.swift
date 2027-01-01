import XCTest
@testable import TurquoiseCore

final class PageTourTests: XCTestCase
{
   /// A page with tabs, of which the second has tabs itself.
   private final class TabbedPage
   {
      var outer = "one"
      var inner = "a b"

      func view() -> Node
      {
         let inner_tabs = Tabs([Tabs.Tab("a b", "A"), Tabs.Tab("c", "C")], selected: inner, content: .label(inner))
         { [weak self] in self?.inner = $0 }
         let content: Node = outer == "two" ? Node(.tabs(inner_tabs)) : .label(outer)
         let tabs = ["one", "two", "three"].map { Tabs.Tab($0, $0) }
         return .column(.label("Title"), Node(.tabs(Tabs(tabs, selected: outer, content: content)
                                                    { [weak self] in self?.outer = $0 })))
      }
   }

   private static func names(of tour: PageTour) -> [String]
   {
      var names: [String] = []

      while let name = tour.next()
      {
         names.append(name)
      }

      return names
   }

   func test_each_tab_and_each_tab_inside_is_opened()
   {
      let page = TabbedPage()
      XCTAssertEqual(PageTourTests.names(of: PageTour { page.view() }), ["one", "two-a_b", "two-c", "three"])
      XCTAssertEqual(page.outer, "three")
      XCTAssertEqual(page.inner, "c")
   }

   func test_a_list_of_pages_is_opened_entry_by_entry()
   {
      var chosen = ""
      let entries = [ListEntry("group", "Group", entries: [ListEntry("x", "X"), ListEntry("y", "Y")]),
                     ListEntry("z", "Z")]
      let tour = PageTour
      {
         Node(.list(EntryList(entries, selected: nil) { chosen += $0 })).with(key: PageTour.PAGES)
      }
      XCTAssertEqual(PageTourTests.names(of: tour), ["x", "y", "z"])
      XCTAssertEqual(chosen, "xyz")
   }

   func test_a_page_without_parts_has_one()
   {
      XCTAssertEqual(PageTourTests.names(of: PageTour { .label("Only this") }), [""])
   }
}
