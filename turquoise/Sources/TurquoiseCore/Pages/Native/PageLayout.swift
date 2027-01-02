/// A part at the side of a page.
public struct PagePane
{
   /// Where a pane is.
   public enum Side: String
   {
      /// Before the page: what chooses what the page shows.
      case start

      /// After it: what tells about and changes what is chosen. The Mac view calls it the inspector.
      case end

      /// Below it: what was found in it.
      case bottom
   }

   /// Its name in the program, the same whatever it shows.
   public internal(set) var id = ""
   public internal(set) var title: String
   public let side: Side

   /// The width it starts with, or the height of one at the bottom; nil: what it needs.
   public let size: Double?
   public let content: Node
}

/// A page as the Mac view shows it.
public struct PageLayout
{
   /// What explains the page; empty: nothing does.
   public let help: String

   /// The rows of controls over it.
   public let tools: [Node]
   public let panes: [PagePane]
   public let main: Node

   /// Remarks below it, such as whether it compiles.
   public let foot: [Node]

   public func panes(at side: PagePane.Side) -> [PagePane] { panes.filter { $0.side == side } }
}

/// A page without what leads to its parts: the part in front, and what the page shows around it.
public struct PageShell
{
   public let content: Node
   public let above: [Node]
   public let below: [Node]

   init(_ content: Node, above: [Node] = [], below: [Node] = [])
   {
      self.content = content
      self.above = above
      self.below = below
   }

   /// Opens a page's view down to the part in front; nil where no tabs and no list of pages lead to parts.
   static func open(_ node: Node) -> PageShell?
   {
      switch node.kind
      {
         case .tabs(let tabs):
            return PageShell(tabs.content)

         case .split(is_horizontal: true, let panes):
            return panes.count > 1 && panes[0].key == PageTour.PAGES ? PageShell(panes[1]) : nil

         case .column(let items), .split(is_horizontal: false, let items):
            for (index, item) in items.enumerated()
            {
               if let inner = open(item)
               {
                  return PageShell(inner.content, above: Array(items[..<index]) + inner.above,
                                   below: inner.below + Array(items[(index + 1)...]))
               }
            }

            return nil

         default:
            return nil
      }
   }
}
