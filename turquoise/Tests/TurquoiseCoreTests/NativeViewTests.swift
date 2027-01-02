import XCTest
@testable import TurquoiseCore

/// The Mac view of the Studio: how pages are taken apart, the sidebar, and the way from place to place.
final class NativeViewTests: XCTestCase
{
   private static let ENGINE = "TURQUOISE_TEST_ENGINE"
   private static let GAMES = ["sandbox_map", "starter_battle", "sandbox_audio", "sandbox_screen"]
   private static let PANE_WIDTH = 200.0

   private static func list(_ key: String) -> Node
   {
      return Node(.list(EntryList([], selected: nil) { _ in })).with(key: key, fills: true)
   }

   private static func actions(_ node: Node) -> [ListAction]
   {
      switch node.kind
      {
         case .list(let list): return list.actions
         case .table(let table): return table.actions
         default: return []
      }
   }

   private func opened(_ game: TestGame) throws -> Studio
   {
      let studio = Studio(shipped_engine: game.path("engine"))
      try studio.open(game.project)
      return studio
   }

   // -- the choice ---------------------------------------------------------------------------------------------------

   func test_the_choice_is_remembered() throws
   {
      let game = try TestGame()
      let settings = UserSettings(path: game.path("settings.json"))
      XCTAssertNil(StudioLayout.chosen(in: settings))
      StudioLayout.choose(.python, in: settings)
      XCTAssertEqual(StudioLayout.chosen(in: UserSettings(path: game.path("settings.json"))), .python)
      settings["turquoise/view"] = "something else"
      XCTAssertNil(StudioLayout.chosen(in: settings))
   }

   // -- taking a page apart ------------------------------------------------------------------------------------------

   func test_a_text_tells_what_a_button_does()
   {
      XCTAssertEqual(ActionRole.of("Rename..."), .rename)
      XCTAssertEqual(ActionRole.of("New…"), .add)
      XCTAssertEqual(ActionRole.of("Add warp"), .add)
      XCTAssertEqual(ActionRole.of("-"), .remove)
      XCTAssertNil(ActionRole.of("Address"))
      XCTAssertNil(ActionRole.of("..."))
   }

   func test_the_buttons_below_a_list_become_its_actions()
   {
      var added = 0
      let view = Node.column(NativeViewTests.list("names"),
                             .row(.button("Add thing...") { added += 1 }.with(tip: "More"),
                                  .button("Remove") {}.with(enabled: false), .button("Check") {}))
      let main = PageArranger.arrange(view, panel: "test", title: "Test").main
      let actions = main.all.flatMap(NativeViewTests.actions)
      XCTAssertEqual(actions.map(\.role), [.add, .remove])
      XCTAssertEqual(actions.map(\.is_enabled), [true, false])
      XCTAssertEqual(actions[0].tip, "More")
      actions[0].click()
      XCTAssertEqual(added, 1)
      XCTAssertEqual(main.all.compactMap(\.label), ["Check"])
   }

   func test_rows_of_buttons_below_each_other_belong_to_the_list()
   {
      let view = Node.column(NativeViewTests.list("tables"),
                             .column(.row(.button("Add table") {}, .button("Remove") {}, .button("Show on map") {}),
                                     .row(.button("Use shared...") {})),
                             .row(.number("Slot", 0, 0...1) { _ in }), .row(.button("Delete") {}))
      let shown = PageArranger.arrange(inner: view)
      XCTAssertEqual(shown.all.flatMap(NativeViewTests.actions).map(\.role), [.add, .remove])
      XCTAssertEqual(shown.all.compactMap(\.label), ["Show on map", "Use shared...", "Slot", "Delete"])
   }

   func test_add_stays_with_the_fields_it_reads()
   {
      let view = Node.column(NativeViewTests.list("names"),
                             .row(.text("Name", "") { _ in }, .button("Add") {}, .button("Remove") {}))
      let main = PageArranger.arrange(view, panel: "test", title: "Test").main
      XCTAssertEqual(main.all.flatMap(NativeViewTests.actions).map(\.role), [.remove])
      XCTAssertEqual(main.all.compactMap(\.label), ["Name", "Add"])
   }

   func test_buttons_beside_a_list_become_its_actions()
   {
      let view = Node.row(NativeViewTests.list("names"), .column(.button("Up") {}, .button("Down") {}))
      let main = PageArranger.arrange(view, panel: "test", title: "Test").main
      XCTAssertEqual(main.all.flatMap(NativeViewTests.actions).map(\.role), [.up, .down])
      XCTAssertEqual(main.children.count, 1)
   }

   func test_what_fills_the_room_is_the_page_and_the_rest_are_panes()
   {
      let width = NativeViewTests.PANE_WIDTH
      let help = String(repeating: "help ", count: 30)
      let view = Node.column(
         .label(help),
         .row(.check("Grid", true) { _ in }),
         .split(is_horizontal: true,
                .column(.label("Things (all of them)"), NativeViewTests.list("things")).with(width: width),
                NativeViewTests.list("work"),
                .group("Chosen", .button("Apply") {}).with(width: width)).with(fills: true),
         .label("Fine."))
      let layout = PageArranger.arrange(view, panel: "test", title: "Test")
      XCTAssertEqual(layout.help, help)
      XCTAssertEqual(layout.tools.flatMap(\.all).compactMap(\.label), ["Grid"])
      XCTAssertEqual(layout.panes.map(\.id), ["test/start/0", "test/end/0"])
      XCTAssertEqual(layout.panes.map(\.title), ["Things", "Chosen"])
      XCTAssertEqual(layout.panes.map(\.size), [width, width])
      XCTAssertEqual(layout.main.key, "work")
      XCTAssertEqual(layout.foot.compactMap(\.label), ["Fine."])
   }

   func test_parts_that_share_the_room_stay_beside_each_other()
   {
      let view = Node.split(is_horizontal: true, NativeViewTests.list("a"), NativeViewTests.list("b"))
      let layout = PageArranger.arrange(view, panel: "test", title: "Test")
      XCTAssertTrue(layout.panes.isEmpty)
      XCTAssertEqual(layout.main.children.count, 2)
   }

   // -- places -------------------------------------------------------------------------------------------------------

   func test_without_a_game_there_is_the_start_page() throws
   {
      let studio = Studio()
      XCTAssertTrue(studio.is_at_start)
      XCTAssertEqual(studio.place_title, "")
      XCTAssertFalse(studio.can_go_back)
      XCTAssertEqual(studio.navigation(open: ["world"]).map(\.title), studio.pages.map(\.title))
   }

   func test_the_way_leads_back_and_forward() throws
   {
      let studio = try opened(try TestGame())
      let (settings, fields) = (Place("project", "build settings"), Place("project", "field frame"))
      XCTAssertEqual(studio.place, settings)
      studio.go_to(fields)
      XCTAssertEqual(studio.place_title, "Project \u{203A} Field frame")
      studio.go_to(Place("audio"))
      XCTAssertEqual(studio.place, Place("audio"))
      studio.go_back()
      XCTAssertEqual(studio.place, fields)
      studio.go_back()
      XCTAssertEqual(studio.place, settings)
      XCTAssertFalse(studio.can_go_back)
      studio.go_forward()
      XCTAssertEqual(studio.place, fields)

      // Going on from here forgets the place after it.
      studio.go_to(settings)
      XCTAssertFalse(studio.can_go_forward)

      // A page may change its part on its own.
      studio.project.show("save shapes")
      studio.note_place()
      studio.go_back()
      XCTAssertEqual(studio.place, settings)
   }

   func test_the_sidebar_lists_pages_and_their_parts() throws
   {
      let studio = try opened(try TestGame())
      let closed = studio.navigation(open: [])
      XCTAssertEqual(closed.map(\.id), studio.pages.map(\.id))
      XCTAssertEqual(closed.first { $0.id == "project" }?.kind, .page(is_open: false))
      XCTAssertEqual(closed.first { $0.id == "world" }?.kind, .page(is_open: nil))

      let open = studio.navigation(open: ["project"])
      XCTAssertEqual(open.count, closed.count + studio.project.parts.count)
      XCTAssertEqual(open.first { $0.title == "Save shapes" }?.place, Place("project", "save shapes"))

      XCTAssertEqual(studio.navigation(open: [], search: "FRAME proj").map(\.title), ["Project", "Field frame"])
      XCTAssertEqual(studio.navigation(open: [], search: "no such thing"), [])
   }

   // -- every page ---------------------------------------------------------------------------------------------------

   /// What the user can use in some nodes, in an order that doesn't depend on the layout.
   private static func controls(_ nodes: [Node]) -> [String]
   {
      return nodes.flatMap(\.all).flatMap { node -> [String] in
         switch node.kind
         {
            case .column, .row, .split, .scroll, .group, .label, .embedded:
               return []

            case .button(let button):
               return [button.label]

            default:
               let kind = String(describing: node.kind).prefix { $0 != "(" }
               return ["\(kind) \(node.key ?? "") \(node.label ?? "")"] + actions(node).map(\.label)
         }
      }.sorted()
   }

   /// Nothing gets lost: each part of each page has the same controls in both layouts.
   func test_every_page_keeps_its_controls() throws
   {
      let engine = ProcessInfo.processInfo.environment[NativeViewTests.ENGINE] ?? ""
      try XCTSkipIf(!Files.is_folder(engine), "\(NativeViewTests.ENGINE) names no engine")
      let studio = Studio(shipped_engine: engine)
      var (parts, panes) = (0, 0)

      for game in NativeViewTests.GAMES
      {
         let path = "\(engine)/apps/\(game)/reference/project.json"

         guard Files.exists(path) else
         {
            continue
         }

         try studio.open(path)

         for page in studio.pages where page.file != nil
         {
            for part in page.parts.isEmpty ? [nil] : page.parts.map({ Optional($0.id) })
            {
               studio.go_to(Place(page.id, part))
               XCTAssertEqual(page.front_part, part)
               let shell = studio.front_shell
               var view = shell.content

               if case .embedded(let panel) = view.kind
               {
                  view = panel.view()
               }

               let layout = PageArranger.arrange(view, panel: studio.front_id, title: studio.front_title)
               let shown = layout.tools + layout.panes.map(\.content) + [layout.main] + layout.foot
               XCTAssertEqual(NativeViewTests.controls([view]), NativeViewTests.controls(shown), "\(studio.place)")
               XCTAssertFalse(layout.panes.contains { $0.title.isEmpty }, "\(studio.place)")

               for case .embedded(let inner) in view.all.map(\.kind)
               {
                  XCTAssertEqual(NativeViewTests.controls([inner.view()]),
                                 NativeViewTests.controls([PageArranger.arrange(inner: inner.view())]),
                                 "\(studio.place)")
               }

               parts += 1
               panes += layout.panes.count
            }
         }
      }

      XCTAssertGreaterThan(parts, 0)
      XCTAssertGreaterThan(panes, 0)
   }
}
