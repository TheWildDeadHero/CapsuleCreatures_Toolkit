/// An effect source, read: its tree, where each part is, and where each owner's block is in the text.
public struct LogicSource
{
   /// An owner of effect code in the source's text.
   public struct Owner
   {
      public let node: JsonObject

      /// The effect language's word for its kind.
      public let kind: String
      public let name: String

      /// Where its block starts and ends among the text's characters, and its first line.
      let start: Int
      let end: Int
      public let line: Int
   }

   /// What was read of a source, kept until its text changes.
   struct Cached
   {
      let revision: Int
      let path: String
      let result: Result<LogicSource, DocumentError>
   }

   /// The path as the battle manifest lists it.
   public let path: String
   public let document: Document
   let text: String
   let tree: JsonObject
   let places: EffectPlaces
   public let owners: [Owner]

   /// Words of an owner's head: its kind, its name, its opening brace.
   private static let NAME_PLACE = 1
   private static let BRACE_PLACE = 2

   // -- reading ------------------------------------------------------------------------------------------------------

   init(_ path: String, _ document: Document) throws
   {
      let text = EffectSource.text(of: document)

      do
      {
         let (tree, places) = try EffectParser.parse(text, path)
         let nodes = tree.objects("owners").filter { $0.has("owner") }
         let blocks = LogicSource.blocks(try EffectLexer.tokens(text, path))

         self.path = path
         self.document = document
         self.text = text
         self.tree = tree
         self.places = places
         owners = zip(nodes, blocks).map
         {
            Owner(node: $0, kind: $1.kind, name: $1.name, start: $1.start, end: $1.end, line: $1.line)
         }
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   private typealias Block = (kind: String, name: String, start: Int, end: Int, line: Int)

   /// Where each owner's block is, from its kind's word to its closing brace. The words are those of a right source.
   private static func blocks(_ tokens: [EffectToken]) -> [Block]
   {
      var found: [Block] = []
      var at = 0
      var depth = 0

      while at < tokens.count
      {
         let first = tokens[at]
         depth += first.is_symbol("{") ? 1 : first.is_symbol("}") ? -1 : 0

         guard depth == 0, first.kind == .name, EffectLanguage.OWNER_KINDS.contains(first.text),
               at + BRACE_PLACE < tokens.count, tokens[at + NAME_PLACE].kind == .text,
               tokens[at + BRACE_PLACE].is_symbol("{") else
         {
            at += 1
            continue
         }

         var inner = 0
         var end = at + BRACE_PLACE

         while end < tokens.count
         {
            inner += tokens[end].is_symbol("{") ? 1 : tokens[end].is_symbol("}") ? -1 : 0

            if inner == 0
            {
               break
            }

            end += 1
         }

         found.append((first.text, tokens[at + NAME_PLACE].text, first.start, tokens[end].end, first.line))
         at = end + 1
      }

      return found
   }

   /// An owner's block as it is written.
   func text(of owner: Owner) -> String { LogicSource.text(Array(text.unicodeScalars)[owner.start..<owner.end]) }

   private static func text(_ characters: some Sequence<Unicode.Scalar>) -> String
   {
      var made = String.UnicodeScalarView()
      made.append(contentsOf: characters)
      return String(made)
   }

   /// How many lines the text has.
   var line_count: Int { text.unicodeScalars.count { $0 == "\n" } + 1 }

   // -- writing ------------------------------------------------------------------------------------------------------

   /// The canonical text of one owner, without a line end.
   static func text(_ owner: JsonObject) throws -> String
   {
      let node = owner.shallow_copy()
      node.remove("schema")
      return String(try EffectFormatter.format(node).trimming_end("\n"))
   }

   /// The text with owners' blocks replaced, or removed for nil; every other character stays.
   func text(replacing changes: [Int: String?]) -> String
   {
      var characters = Array(text.unicodeScalars)

      for (index, block) in changes.sorted(by: { $0.key > $1.key })
      {
         let owner = owners[index]

         if let block
         {
            characters.replaceSubrange(owner.start..<owner.end, with: block.unicodeScalars)
         }
         else
         {
            characters = LogicSource.without(characters, owner)
         }
      }

      return LogicSource.text(characters)
   }

   /// Takes a block out with its lines and the empty lines after it; one empty line stays between its neighbours.
   private static func without(_ characters: [Unicode.Scalar], _ owner: Owner) -> [Unicode.Scalar]
   {
      let is_blank = { (part: ArraySlice<Unicode.Scalar>) in part.allSatisfy(\.properties.isWhitespace) }
      let line_start = characters[..<owner.start].lastIndex(of: "\n").map { $0 + 1 } ?? 0
      let has_line = is_blank(characters[line_start..<owner.start])
      var head = characters[..<(has_line ? line_start : owner.start)]
      var tail = characters[owner.end...].drop { $0 == " " || $0 == "\t" }
      tail = tail.drop { $0 == "\n" }
      let has_head = !is_blank(head)

      if has_head || tail.isEmpty
      {
         while head.last == "\n", has_head
         {
            head.removeLast()
         }

         head = has_head ? head + (tail.isEmpty ? ["\n"] : ["\n", "\n"]) : []
      }

      return Array(head + tail)
   }
}

extension String
{
   /// Without some character at the end.
   fileprivate func trimming_end(_ mark: Character) -> Substring
   {
      var part = self[...]

      while part.last == mark
      {
         part.removeLast()
      }

      return part
   }
}

extension BattleProject
{
   /// One effect source, read; reading it again is free while its text stays. Never change its tree.
   func logic_source(_ path: String) throws -> LogicSource
   {
      let document = try effect_source(path)
      let key = ObjectIdentifier(document)

      if let known = parsed_sources[key], known.revision == document.revision, known.path == path
      {
         return try known.result.get()
      }

      let result: Result<LogicSource, DocumentError>

      do
      {
         result = .success(try LogicSource(path, document))
      }
      catch
      {
         result = .failure(DocumentError(words(for: error)))
      }

      parsed_sources[key] = LogicSource.Cached(revision: document.revision, path: path, result: result)
      return try result.get()
   }

   /// Every effect source, read.
   func logic_sources() throws -> [LogicSource] { try effect_paths.map(logic_source) }
}
