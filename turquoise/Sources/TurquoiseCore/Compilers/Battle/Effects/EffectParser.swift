/// A line and column of a source, from 1.
public struct SourcePlace: Equatable
{
   public let line: Int
   public let column: Int
}

/// Where the parts of effect code's trees were read: their lines, and the files of the owners' members.
public struct EffectPlaces
{
   private(set) var places: [ObjectIdentifier: SourcePlace] = [:]
   private(set) var files: [ObjectIdentifier: String] = [:]

   /// Keeps the trees, so that no other object can have the identity of a part.
   private var trees: [JsonObject] = []

   public init() {}

   /// Where a part of a tree was read, or nil for one made otherwise.
   public func place(of node: JsonObject) -> SourcePlace? { places[ObjectIdentifier(node)] }

   /// The file of an owner's member, or nil.
   func file(of node: JsonObject) -> String? { files[ObjectIdentifier(node)] }

   mutating func set(_ node: JsonObject, _ place: SourcePlace) { places[ObjectIdentifier(node)] = place }

   mutating func set(_ node: JsonObject, file: String) { files[ObjectIdentifier(node)] = file }

   mutating func keep(_ tree: JsonObject) { trees.append(tree) }

   /// Takes over another source's places, with their lines moved down.
   mutating func merge(_ other: EffectPlaces, lines_before: Int)
   {
      places.merge(other.places.mapValues { SourcePlace(line: $0.line + lines_before, column: $0.column) }) { $1 }
      trees += other.trees
   }

   mutating func merge(_ other: EffectPlaces)
   {
      places.merge(other.places) { $1 }
      files.merge(other.files) { $1 }
      trees += other.trees
   }
}

/// Reads effect code into a tree of JSON objects, as the engine's tools/effect_compiler.py has it.
public struct EffectParser
{
   let file: String
   let tokens: [EffectToken]
   var position = 0
   var places = EffectPlaces()

   /// Reads a source: its tree, and where each part was.
   public static func parse(_ text: String, _ file: String = "") throws -> (tree: JsonObject, places: EffectPlaces)
   {
      var parser = EffectParser(file: file, tokens: try EffectLexer.tokens(text, file))
      let tree = try parser.read_file()
      parser.places.keep(tree)
      return (tree, parser.places)
   }

   /// Reads one expression, or one statement, that is the whole text.
   static func part(_ text: String, is_statement: Bool) throws -> Json
   {
      let what = is_statement ? "statement" : "expression"
      var parser = EffectParser(file: what, tokens: try EffectLexer.tokens(text, what))
      let node = try is_statement ? .object(parser.statement()) : parser.expression()

      guard parser.next.kind == .end else
      {
         throw parser.error("unexpected \(JsonText.repr(parser.next.text)) after the \(what)")
      }

      return EffectFormatter.normalized(node)
   }

   /// The one owner of a source known to be right.
   static func owner(of text: String, _ file: String = "") throws -> JsonObject
   {
      return try parse(text, file).tree.objects("owners")[0]
   }

   private init(file: String, tokens: [EffectToken])
   {
      self.file = file
      self.tokens = tokens
   }

   // -- words --------------------------------------------------------------------------------------------------------

   var next: EffectToken { tokens[position] }

   func token(after count: Int) -> EffectToken { tokens[min(position + count, tokens.count - 1)] }

   func is_symbol(_ text: String) -> Bool { next.is_symbol(text) }

   func is_word(_ text: String) -> Bool { next.is_word(text) }

   func error(_ message: String, _ token: EffectToken? = nil) -> ScriptError
   {
      let place = token ?? next
      return ScriptError(message, file: file, line: place.line, column: place.column)
   }

   /// The next word as a message shows it.
   var shown: String { JsonText.repr(next.text.isEmpty ? "the end" : next.text) }

   mutating func expect(_ symbol: String) throws
   {
      guard is_symbol(symbol) else
      {
         throw error("expected \(JsonText.repr(symbol)), got \(shown)")
      }

      position += 1
   }

   /// Moves past a symbol if it comes next.
   mutating func skip(_ symbol: String) -> Bool
   {
      let found = is_symbol(symbol)
      position += found ? 1 : 0
      return found
   }

   /// Moves past a word if it comes next.
   mutating func skip(word: String) -> Bool
   {
      let found = is_word(word)
      position += found ? 1 : 0
      return found
   }

   /// Reads a name. The subject of a combination's input, input.N or input.ROLE, is one name.
   mutating func name(_ what: String) throws -> String
   {
      let first = next

      guard first.kind == .name else
      {
         throw error("expected \(what), got \(shown)")
      }

      position += 1

      guard first.text == EffectLanguage.INPUT_SUBJECT, is_symbol("."),
            [.name, .number].contains(token(after: 1).kind) else
      {
         return first.text
      }

      var made = "\(first.text).\(token(after: 1).text)"
      let is_named = token(after: 1).kind == .name
      position += EffectParser.INPUT_TOKENS

      // input.METHOD.ROLE is the slot of one method; a subject has no field after it.
      if is_named, is_symbol("."), token(after: 1).kind == .name
      {
         made += ".\(token(after: 1).text)"
         position += EffectParser.INPUT_TOKENS
      }

      return made
   }

   /// The dot and the word after "input".
   static let INPUT_TOKENS = 2

   mutating func name_or_text(_ what: String) throws -> String
   {
      guard [.name, .text].contains(next.kind) else
      {
         throw error("expected \(what), got \(shown)")
      }

      position += 1
      return tokens[position - 1].text
   }

   /// Remembers where a part was read.
   @discardableResult
   mutating func at(_ node: JsonObject, _ token: EffectToken) -> JsonObject
   {
      places.set(node, SourcePlace(line: token.line, column: token.column))
      return node
   }

   static func objects(_ nodes: [JsonObject]) -> Json { .array(JsonArray(nodes.map(Json.object))) }

   // -- the file and its owners --------------------------------------------------------------------------------------

   mutating func comment() -> JsonObject
   {
      let token = next
      position += 1
      let node = JsonObject([("stmt", "comment"), ("text", .string(token.text))])

      if token.is_trailing
      {
         node["trailing"] = true
      }

      return at(node, token)
   }

   private mutating func read_file() throws -> JsonObject
   {
      var items: [JsonObject] = []

      while next.kind != .end
      {
         guard next.kind == .comment else
         {
            items.append(try owner())
            continue
         }

         let line = next.line
         let node = comment()

         // A comment with an empty line below stands alone; any other belongs to the owner below it.
         if !node.has("trailing"), next.kind != .end, next.line > line + 1
         {
            node["gap"] = true
         }

         items.append(node)
      }

      return JsonObject([("schema", .string(EffectLanguage.SCHEMA)), ("owners", EffectParser.objects(items))])
   }

   private mutating func owner() throws -> JsonObject
   {
      let start = next
      let kinds = BattleChecks.listed(EffectLanguage.OWNER_KINDS.keys)
      let kind = try name("an owner kind (\(kinds))")

      guard EffectLanguage.OWNER_KINDS.contains(kind) else
      {
         throw error("unknown owner kind \(JsonText.repr(kind)) (\(kinds))", start)
      }

      guard next.kind == .text else
      {
         throw error("expected the owner's name as a string")
      }

      let node = JsonObject([("owner", .object(JsonObject([("kind", .string(kind)), ("name", .string(next.text))])))])
      var handlers: [JsonObject] = []
      position += 1
      try expect("{")

      while !is_symbol("}")
      {
         guard next.kind != .end else
         {
            throw error("missing '}' at the end of the owner")
         }

         if next.kind == .comment
         {
            handlers.append(comment())
         }
         else
         {
            try member(node, &handlers)
         }
      }

      try expect("}")
      node["handlers"] = EffectParser.objects(handlers)
      return at(node, start)
   }

   private mutating func member(_ owner: JsonObject, _ handlers: inout [JsonObject]) throws
   {
      let start = next
      let word = try name("on, point, sub, a phase, tags or announce")

      switch word
      {
         case "tags":
            try tags(owner, start)

         case "announce":
            try expect(";")
            owner["announce"] = true

         case "sub":
            let node = JsonObject([("sub", .string(try name("a sub name")))])
            node["body"] = EffectParser.objects(try block())
            handlers.append(at(node, start))

         case "on", "point":
            let node = JsonObject([(word, .string(try name(word == "on" ? "a hook name" : "a point name")))])

            if word == "on", skip(word: EffectHooks.PER_FOE_WORD)
            {
               node[EffectHooks.PER_FOE_WORD] = true
            }

            handlers.append(try handler(node, start))

         default:
            guard EffectHooks.MOVE_PHASES.contains(word) else
            {
               throw error("unknown member \(JsonText.repr(word)) (on, point, sub, " +
                           "\(BattleChecks.listed(EffectHooks.MOVE_PHASES)), tags, announce)", start)
            }

            handlers.append(try handler(JsonObject([("phase", .string(word))]), start))
      }
   }

   private mutating func tags(_ owner: JsonObject, _ start: EffectToken) throws
   {
      guard !owner.has("tags") else
      {
         throw error("tags are given twice", start)
      }

      try expect("[")
      var found = [try name_or_text("a tag")]

      while skip(",")
      {
         found.append(try name_or_text("a tag"))
      }

      try expect("]")
      try expect(";")
      owner["tags"] = .strings(found)
   }

   /// The condition and body of a handler.
   private mutating func handler(_ node: JsonObject, _ start: EffectToken) throws -> JsonObject
   {
      if skip(word: "when")
      {
         node["when"] = try expression()
      }

      node["body"] = EffectParser.objects(try block())
      return at(node, start)
   }
}
