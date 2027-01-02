import Foundation

/// Takes what a panel shows apart for the Mac view: its tools, the panes at its sides and what is between them. A
/// panel describes itself once, in the Python editor's layout, and doesn't know which layout shows it.
public enum PageArranger
{
   /// From this number of letters on, a text at the top of a page is help that is shown on demand.
   private static let HELP_LETTERS = 100

   /// Most letters of a text that is a pane's title.
   private static let TITLE_LETTERS = 44

   /// How many splits inside each other are taken apart.
   private static let MOST_LEVELS = 2

   private static let PROBLEMS = "problems"
   private static let PROBLEMS_TITLE = "Problems"

   /// Between two texts of help.
   private static let GAP = "\n\n"

   /// What is collected around the page.
   private struct Parts
   {
      var help: [String] = []
      var tools: [Node] = []
      var panes: [PagePane] = []
      var foot: [Node] = []
   }

   /// A panel's view as the Mac view shows it.
   /// - Parameter panel: the panel's name in the program.
   /// - Parameter title: its name for the user. The pane that chooses what the page shows has it where it has none of
   ///   its own.
   public static func arrange(_ view: Node, panel: String, title: String) -> PageLayout
   {
      var parts = Parts()
      var main = ListActions.attach(view)

      for level in 0...MOST_LEVELS
      {
         main = open(main, &parts)

         guard level < MOST_LEVELS, let middle = take_panes(main, &parts) else
         {
            break
         }

         main = middle
      }

      main = take_problems(main, &parts)
      return PageLayout(help: parts.help.joined(separator: GAP), tools: parts.tools,
                        panes: named(parts.panes, panel, title), main: main.filling(), foot: parts.foot)
   }

   /// A panel inside a page: it stays as it is, but its lists have their buttons as their actions.
   public static func arrange(inner view: Node) -> Node { ListActions.attach(view) }

   // -- tools, help and remarks --------------------------------------------------------------------------------------

   /// Takes the help, the tools and the remarks around what a page is about.
   private static func open(_ node: Node, _ parts: inout Parts) -> Node
   {
      if case .scroll(let form) = node.kind, case .column(let lines) = form.kind
      {
         let (help, left) = without_help(lines)
         parts.help += help
         return help.isEmpty ? node : node.holding(.scroll(form.holding(.column(left))))
      }

      guard case .column(let given) = node.kind else
      {
         return node
      }

      var (help, items) = without_help(given)
      parts.help += help

      guard items.contains(where: is_work) else
      {
         return help.isEmpty ? node : node.holding(.column(items))
      }

      while let first = items.first, is_tools(first)
      {
         parts.tools.append(items.removeFirst())
      }

      var remarks: [Node] = []

      while let last = items.last, is_remark(last)
      {
         remarks.insert(items.removeLast(), at: 0)
      }

      parts.foot = remarks + parts.foot

      // A page that is one thing only is that thing.
      return items.count == 1 ? items[0] : node.holding(.column(items))
   }

   /// Takes a long text at the top.
   private static func without_help(_ items: [Node]) -> (help: [String], left: [Node])
   {
      guard items.count > 1, items[0].key == nil, case .label(let text, let style) = items[0].kind,
            style == .normal || style == .muted, text.count >= HELP_LETTERS else
      {
         return ([], items)
      }

      return ([text], Array(items.dropFirst()))
   }

   /// Whether a node is what a page is about: it takes the room that is left.
   private static func is_work(_ node: Node) -> Bool
   {
      switch node.kind
      {
         case .split, .map_editor:
            return true

         case .table, .list, .code, .scroll, .tabs, .picture, .gallery, .row, .column:
            return node.fills

         default:
            return false
      }
   }

   /// Whether a node is a row of controls that can be over the page.
   private static func is_tools(_ node: Node) -> Bool
   {
      guard case .row(let items) = node.kind, !node.fills, !items.isEmpty else
      {
         return false
      }

      return items.allSatisfy { item in
         switch item.kind
         {
            case .label(let text, _):
               return text.count < HELP_LETTERS

            case .button, .menu_button, .text_field, .number_field, .slider, .choice, .check:
               return true

            default:
               return false
         }
      }
   }

   /// Whether a node only tells something.
   private static func is_remark(_ node: Node) -> Bool
   {
      switch node.kind
      {
         case .label:
            return true

         case .column(let items), .row(let items):
            return !items.isEmpty && items.allSatisfy(is_remark)

         default:
            return false
      }
   }

   // -- panes --------------------------------------------------------------------------------------------------------

   /// Takes the panes at the sides of what takes the free space.
   /// - Returns: what is left in the middle; nil where nothing was taken. Panes without widths share the page.
   private static func take_panes(_ node: Node, _ parts: inout Parts) -> Node?
   {
      guard case .split(is_horizontal: true, let panes) = node.kind, let first = panes.firstIndex(where: \.fills),
            let last = panes.lastIndex(where: \.fills), last - first + 1 < panes.count,
            (panes[..<first] + panes[(last + 1)...]).allSatisfy({ $0.width != nil }) else
      {
         return nil
      }

      // A split inside another one is nearer to the middle.
      let inner = parts.panes.firstIndex { $0.side == .end } ?? parts.panes.count
      parts.panes.insert(contentsOf: panes[..<first].map { pane($0, .start) } +
                                     panes[(last + 1)...].map { pane($0, .end) }, at: inner)
      return first == last ? panes[first] : node.holding(.split(is_horizontal: true, Array(panes[first...last])))
   }

   /// A pane, with the title it gives itself.
   private static func pane(_ node: Node, _ side: PagePane.Side) -> PagePane
   {
      var (title, content) = ("", node)

      if case .group(let own, let inner) = node.kind
      {
         (title, content) = (own, inner)
      }
      else if case .column(let items) = node.kind, let first = items.first, let own = own_title(first)
      {
         (title, content) = (own, node.holding(.column(Array(items.dropFirst()))))
      }

      return PagePane(title: title, side: side, size: node.width, content: content.filling())
   }

   /// The text of a label that is a title, or nil.
   private static func own_title(_ node: Node) -> String?
   {
      guard node.key == nil, case .label(let text, let style) = node.kind, style == .normal || style == .heading,
            !text.isEmpty, text.count <= TITLE_LETTERS, !text.hasSuffix(".") else
      {
         return nil
      }

      return text.hasSuffix(":") ? String(text.dropLast()) : text
   }

   /// Takes the list of what was found in a text out of the page.
   private static func take_problems(_ main: Node, _ parts: inout Parts) -> Node
   {
      guard case .split(is_horizontal: false, let panes) = main.kind, panes.count == 2, panes[1].key == PROBLEMS else
      {
         return main
      }

      parts.panes.append(PagePane(title: PROBLEMS_TITLE, side: .bottom, size: panes[1].height,
                                  content: panes[1].filling()))
      return panes[0]
   }

   /// Gives the panes their names and the titles they lack.
   private static func named(_ panes: [PagePane], _ panel: String, _ title: String) -> [PagePane]
   {
      var places: [PagePane.Side: Int] = [:]

      return panes.map { given in
         let place = places[given.side, default: 0]
         places[given.side] = place + 1
         var made = given
         made.id = "\(panel)/\(given.side.rawValue)/\(place)"
         let own = without_remark(given.title)
         made.title = PaneTitles.ALL[made.id] ?? (own.isEmpty ? title : own)
         return made
      }
   }

   /// A title without what only explains it, in brackets.
   private static func without_remark(_ title: String) -> String
   {
      return title.range(of: " (").map { String(title[..<$0.lowerBound]) } ?? title
   }
}
