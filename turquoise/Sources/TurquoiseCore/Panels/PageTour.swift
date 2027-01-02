/// Opens the parts of a page one after another: each tab, the tabs inside it, and each entry of a list of pages. The
/// automated builds take a picture of each.
public final class PageTour
{
   /// Key of a list whose entries are pages.
   public static let PAGES = "pages"

   /// Tabs inside tabs inside a list of pages; deeper ones stay as they are.
   private static let DEEPEST = 3

   private struct Level
   {
      let parts: [String]
      let open: (String) -> Void
   }

   private let view: () -> Node

   /// The number of the open part on each level; nil before the first.
   private var place: [Int]?

   public init(_ view: @escaping () -> Node)
   {
      self.view = view
   }

   /// Opens the next part.
   /// - Returns: its name, for a file; nil after the last one. A page without parts has one, without a name.
   public func next() -> String?
   {
      guard var open = place else
      {
         return enter([])
      }

      while let last = open.popLast()
      {
         let levels = levels()

         if levels.indices.contains(open.count), levels[open.count].parts.indices.contains(last + 1)
         {
            let level = levels[open.count]
            level.open(level.parts[last + 1])
            return enter(open + [last + 1])
         }
      }

      place = []
      return nil
   }

   /// Goes on to the first part on each level below an open one.
   private func enter(_ start: [Int]) -> String
   {
      var open = start
      var levels = levels()

      while open.count < levels.count, let first = levels[open.count].parts.first
      {
         levels[open.count].open(first)
         open.append(0)
         levels = self.levels()
      }

      place = open
      return zip(levels, open).compactMap { $0.parts.indices.contains($1) ? PageTour.file_name($0.parts[$1]) : nil }
         .joined(separator: "-")
   }

   /// The levels the page has now.
   private func levels() -> [Level]
   {
      let page = view()
      var found: [Level] = []

      if let list = PageTour.first(in: page, where: PageTour.pages)
      {
         found.append(Level(parts: PageTour.leaves(list.entries), open: list.select))
      }

      var scope = page

      while found.count < PageTour.DEEPEST, let tabs = PageTour.first(in: scope, where: PageTour.tabs)
      {
         found.append(Level(parts: tabs.tabs.map(\.id), open: tabs.select))
         scope = tabs.content
      }

      return found
   }

   private static func pages(_ node: Node) -> EntryList?
   {
      if case .list(let list) = node.kind, node.key == PAGES
      {
         return list
      }

      return nil
   }

   private static func tabs(_ node: Node) -> Tabs?
   {
      if case .tabs(let tabs) = node.kind
      {
         return tabs
      }

      return nil
   }

   private static func first<Found>(in node: Node, where find: (Node) -> Found?) -> Found?
   {
      if let found = find(node)
      {
         return found
      }

      for child in node.children
      {
         if let found = first(in: child, where: find)
         {
            return found
         }
      }

      return nil
   }

   private static func leaves(_ entries: [ListEntry]) -> [String]
   {
      return entries.flatMap { $0.has_entries ? leaves($0.entries) : [$0.id] }
   }

   private static func file_name(_ text: String) -> String
   {
      return String(text.lowercased().map { $0.isASCII && ($0.isLetter || $0.isNumber) ? $0 : "_" })
   }
}
