/// The rows of an owner's code as blocks: a handler, below it its statements, below a statement those of its blocks.
struct BlockRows
{
   enum Kind: String
   {
      case handler, statement, block, comment
   }

   /// What a row stands for: a part of the owner's tree.
   struct Reference: Equatable
   {
      let kind: Kind

      /// The way from the owner to the part, by keys and places.
      let path: [Json]

      /// The row's name in the list.
      var id: String { "\(kind.rawValue) " + path.map(\.words).joined(separator: "/") }

      /// The place of the handler the row is in.
      var handler: Int? { path.count > 1 ? path[1].integer : nil }
   }

   private static let EMPTY = "(empty)"
   private static let ELSE = "else"
   private static let HANDLERS = "handlers"
   private static let BODY = "body"

   /// Statements by the palette's groups, for the rows' colors; every other one is an action.
   private static let GROUPS: [(color: CodeField.SpanKind, statements: [String])] = [
      (GROUP_COLORS["Control"]!, ["if", "chance", "repeat", "for", "call"]),
      (GROUP_COLORS["Values"]!, ["let", "assign"]),
      (GROUP_COLORS["Results"]!, ["modify", "immune", "block", "stop", "fail", "return", "yield", "ask"]),
      (GROUP_COLORS["Presentation"]!, ["text", "say", "announce", "cue"]),
      (.comment, ["comment"]),
   ]

   /// The colors of the palette's groups; the others have none of their own.
   static let GROUP_COLORS: [String: CodeField.SpanKind] = ["Control": .keyword, "Values": .reference,
                                                            "Results": .number, "Presentation": .type]

   private(set) var entries: [ListEntry] = []
   private var references: [String: Reference] = [:]

   init(_ tree: JsonObject?)
   {
      entries = (tree?.array(BlockRows.HANDLERS)?.items ?? []).enumerated().map { index, node in
         handler(node.object ?? JsonObject(), [.string(BlockRows.HANDLERS), .int(index)])
      }
   }

   func reference(_ id: String) -> Reference? { references[id] }

   static func handler(_ index: Int) -> Reference
   {
      return Reference(kind: .handler, path: [.string(HANDLERS), .int(index)])
   }

   // -- the rows -----------------------------------------------------------------------------------------------------

   private mutating func id(_ kind: Kind, _ path: [Json]) -> String
   {
      let made = Reference(kind: kind, path: path)
      references[made.id] = made
      return made.id
   }

   private mutating func handler(_ node: JsonObject, _ path: [Json]) -> ListEntry
   {
      let text = LogicOwners.text(ofHandler: node)

      if LogicOwners.is_comment(node)
      {
         return BlockRows.tinted(ListEntry(id(.comment, path), text), .comment)
      }

      return ListEntry(id(.handler, path), text, style: .heading,
                       entries: block(node.array(BlockRows.BODY), path + [.string(BlockRows.BODY)]))
   }

   private mutating func block(_ body: JsonArray?, _ path: [Json]) -> [ListEntry]
   {
      guard let body, body.count > 0 else
      {
         return [BlockRows.tinted(ListEntry(id(.block, path), BlockRows.EMPTY), .comment)]
      }

      return statements(body, path)
   }

   private mutating func statements(_ body: JsonArray, _ path: [Json]) -> [ListEntry]
   {
      return body.items.enumerated().map { statement($1.object ?? JsonObject(), path + [.int($0)]) }
   }

   /// A statement with its first block below it; a second one has a row of its own.
   private mutating func statement(_ node: JsonObject, _ path: [Json]) -> ListEntry
   {
      let word = node.text("stmt") ?? ""
      var below: [ListEntry] = []

      for (number, key) in (LogicTree.STATEMENT_BLOCKS[word] ?? []).enumerated()
      {
         let inner = path + [.string(key)]

         if number == 0
         {
            below += block(node.array(key), inner)
         }
         else if let other = node.array(key)
         {
            let row = ListEntry(id(.block, inner), BlockRows.ELSE, entries: statements(other, inner))
            below.append(BlockRows.tinted(row, BlockRows.GROUP_COLORS["Control"]))
         }
      }

      let row = ListEntry(id(.statement, path), LogicOwners.text(ofStatement: node), entries: below)
      return BlockRows.tinted(row, BlockRows.GROUPS.first { $0.statements.contains(word) }?.color)
   }

   private static func tinted(_ entry: ListEntry, _ tint: CodeField.SpanKind?) -> ListEntry
   {
      var made = entry
      made.tint = tint
      return made
   }

   // -- places -------------------------------------------------------------------------------------------------------

   /// A place in a block; without an index its end.
   typealias Place = (block: [Json], index: Int?)

   /// Where a statement let go at a row goes, or nil when it can't go there.
   static func place(at row: Reference, _ node: JsonObject?, _ place: EntryList.DropPlace) -> Place?
   {
      switch row.kind
      {
         case .handler:
            return (row.path + [.string(BODY)], place == .above ? 0 : nil)

         case .block:
            return (row.path, place == .above ? 0 : nil)

         case .comment:
            return nil

         case .statement:
            if place == .on, let first = LogicTree.STATEMENT_BLOCKS[node?.text("stmt") ?? ""]?.first
            {
               return (row.path + [.string(first)], nil)
            }

            let index = row.path.last?.integer ?? 0
            return (Array(row.path.dropLast()), place == .above ? index : index + 1)
      }
   }

   /// Where a new statement goes: after the picked one, or to the end of the picked block or handler, else of the first
   /// handler. Nil when there is no handler.
   static func place(after row: Reference?, in tree: JsonObject?) -> Place?
   {
      guard let row, row.kind != .comment else
      {
         let handlers = tree?.array(HANDLERS)?.items ?? []
         let first = handlers.firstIndex { $0.object.map(LogicOwners.is_comment) == false }
         return first.map { ([.string(HANDLERS), .int($0), .string(BODY)], nil) }
      }

      return place(at: row, nil, .below)
   }
}
