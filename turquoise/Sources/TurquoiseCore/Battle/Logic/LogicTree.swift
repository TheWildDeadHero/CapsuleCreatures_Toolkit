/// Changes of an owner's tree for the block editor. A path leads from the owner to a part by keys and places; the tree
/// comes from `LogicOwners.tree` and goes back through `LogicOwners.set_tree`.
public enum LogicTree
{
   /// The blocks a statement holds.
   public static let STATEMENT_BLOCKS = ["if": ["then", "else"], "chance": ["body", "else"], "repeat": ["body"],
                                         "for": ["body"]]

   // -- text and parts -----------------------------------------------------------------------------------------------

   private static func parse(_ text: String, is_statement: Bool) throws -> Json
   {
      do
      {
         return try EffectParser.part(text, is_statement: is_statement)
      }
      catch
      {
         throw DocumentError(words(for: error))
      }
   }

   /// An expression from its text.
   public static func expression(_ text: String) throws -> Json { try parse(text, is_statement: false) }

   /// A statement from its text.
   public static func statement(_ text: String) throws -> JsonObject
   {
      return try parse(text, is_statement: true).object ?? JsonObject()
   }

   /// An expression as text.
   public static func text(_ expression: Json) throws -> String { try EffectFormatter.format_expression(expression) }

   /// The part a path leads to.
   public static func node(_ tree: JsonObject, _ path: [Json]) throws -> Json
   {
      return try path.reduce(.object(tree)) { node, step in
         let found = step.text.flatMap { key in node.object.flatMap { $0.has(key) ? .some($0[key]) : .none } } ??
                     step.integer.flatMap { place in node.array.flatMap { element($0, place) } }

         guard let found else
         {
            throw DocumentError("no node at \(JsonText.repr(.array(JsonArray(path)))) (stopped at " +
                                "\(JsonText.repr(step)))")
         }

         return found
      }
   }

   private static func element(_ list: JsonArray, _ place: Int) -> Json?
   {
      return list.items.indices.contains(place) ? .some(list.items[place]) : .none
   }

   private static func shown(_ path: [Json]) -> String { JsonText.repr(.array(JsonArray(path))) }

   private static func block(_ tree: JsonObject, _ path: [Json]) throws -> JsonArray
   {
      guard let block = try node(tree, path).array else
      {
         throw DocumentError("\(shown(path)) is not a block")
      }

      return block
   }

   private static func place(_ tree: JsonObject, _ path: [Json]) throws -> (block: JsonArray, index: Int)
   {
      guard let index = path.last?.integer else
      {
         throw DocumentError("\(shown(path)) is not a statement's path (it ends with its index in a block)")
      }

      guard let block = try node(tree, Array(path.dropLast())).array, block.items.indices.contains(index) else
      {
         throw DocumentError("no statement at \(shown(path))")
      }

      return (block, index)
   }

   // -- statements ---------------------------------------------------------------------------------------------------

   /// Inserts a statement into a block and says its place.
   @discardableResult
   public static func insert(_ tree: JsonObject, _ statement: JsonObject, into path: [Json],
                             at index: Int? = nil) throws -> Int
   {
      let block = try block(tree, path)

      guard statement.has("stmt") else
      {
         throw DocumentError("a statement node has \"stmt\"")
      }

      let place = BattleEditing.place(index, in: block.count)
      block.items.insert(.object(statement.copy()), at: place)
      return place
   }

   /// Deletes a statement and gives it back.
   @discardableResult
   public static func delete(_ tree: JsonObject, _ path: [Json]) throws -> Json
   {
      let (block, index) = try place(tree, path)
      return block.items.remove(at: index)
   }

   /// Moves a statement up or down its block. Says whether there was room.
   @discardableResult
   public static func move(_ tree: JsonObject, _ path: [Json], by delta: Int) throws -> Bool
   {
      let (block, index) = try place(tree, path)
      return BattleEditing.move(block, index, by: delta)
   }

   /// Moves a statement to a place in any block of the owner, and gives its new path.
   @discardableResult
   public static func move(_ tree: JsonObject, _ path: [Json], to block_path: [Json],
                           at index: Int? = nil) throws -> [Json]
   {
      guard Array(block_path.prefix(path.count)) != path else
      {
         throw DocumentError("a statement cannot go into its own blocks")
      }

      let (source, from) = try place(tree, path)
      let target = try block(tree, block_path)
      var at = BattleEditing.place(index, in: target.count)

      // The statement's own place goes first.
      at -= target === source && from < at ? 1 : 0
      let node = source.items.remove(at: from)
      target.items.insert(node, at: at)

      // The removal may have moved the block too.
      return self.path(of: node.object, in: .object(tree)) ?? block_path + [.int(at)]
   }

   private static func path(of wanted: JsonObject?, in node: Json) -> [Json]?
   {
      if let object = node.object, object === wanted
      {
         return []
      }

      let parts = node.object?.entries.map { (Json.string($0), $1) } ??
                  node.array?.items.enumerated().map { (Json.int($0), $1) } ?? []

      for (step, part) in parts
      {
         if let found = path(of: wanted, in: part)
         {
            return [step] + found
         }
      }

      return nil
   }

   /// Puts an expression at a place: a condition, a value, an argument. Nil takes an optional one out.
   public static func set(_ tree: JsonObject, _ path: [Json], _ expression: Json?) throws
   {
      guard let key = path.last else
      {
         throw DocumentError("an expression's path ends with its key")
      }

      let above = Array(path.dropLast())
      let holder = try node(tree, above)

      if let object = holder.object, let name = key.text
      {
         object.set(name, expression)
         return
      }

      guard let list = holder.array else
      {
         throw DocumentError("no node at \(shown(above))")
      }

      guard let expression else
      {
         throw DocumentError("only an optional key can be removed")
      }

      guard let place = key.integer, list.items.indices.contains(place) else
      {
         throw DocumentError("no element \(JsonText.repr(key)) at \(shown(above))")
      }

      list.items[place] = expression
   }

   // -- a statement's fields -----------------------------------------------------------------------------------------

   /// What a field of a statement holds.
   public enum Kind: Equatable
   {
      case expression, optional_expression, expressions
      case number, name, subject, side, flag

      /// A battler after a word, which may be left out.
      case optional_subject

      /// One of some words.
      case choice([String])

      /// A name of one of the battle's lists.
      case entry(list: String, is_optional: Bool)

      fileprivate var is_optional: Bool
      {
         switch self
         {
            case .optional_expression, .optional_subject, .flag, .entry(_, true):
               return true

            default:
               return false
         }
      }

      fileprivate var is_expression: Bool { self == .expression || self == .optional_expression }
   }

   /// A field the block's form edits.
   public struct Field: Equatable
   {
      public let name: String
      public let kind: Kind
   }

   private static let CONTROL_FIELDS: [String: [Field]] = [
      "let": [Field(name: "name", kind: .name), Field(name: "value", kind: .expression)],
      "assign": [Field(name: "target", kind: .expression), Field(name: "op", kind: .choice(["=", "+=", "-="])),
                 Field(name: "value", kind: .expression)],
      "if": [Field(name: "cond", kind: .expression)],
      "chance": [Field(name: "n", kind: .expression), Field(name: "m", kind: .expression)],
      "repeat": [Field(name: "count", kind: .expression), Field(name: "max", kind: .number)],
      "for": [Field(name: "var", kind: .name), Field(name: "set", kind: .choice(EffectLanguage.BATTLER_SETS)),
              Field(name: "of", kind: .subject)],
      "call": [Field(name: "sub", kind: .name)],
      "ask": [Field(name: "kind", kind: .choice(EffectLanguage.ASK_KINDS)), Field(name: "who", kind: .subject),
              Field(name: "into", kind: .name)],
   ]

   private static func fields(of parameter: EffectPrimitives.Parameter) -> [Field]
   {
      switch parameter
      {
         case .subject(let name):
            return [Field(name: name, kind: .subject)]

         case .side(let name):
            return [Field(name: name, kind: .side)]

         case .expression(let name):
            return [Field(name: name, kind: .expression)]

         case .optional_expression(let name), .keyword_expression(let name, _):
            return [Field(name: name, kind: .optional_expression)]

         case .expressions(let name):
            return [Field(name: name, kind: .expressions)]

         case .name(let name, let list):
            return [Field(name: name, kind: .entry(list: list, is_optional: false))]

         case .optional_name(let name, let list), .keyword_name(let name, _, let list):
            return [Field(name: name, kind: .entry(list: list, is_optional: true))]

         case .flags(let words):
            return words.map { Field(name: $0, kind: .flag) }

         case .mode(let name, _, let words):
            return [Field(name: name, kind: .choice(words))]

         case .keyword_subject(let name, _):
            return [Field(name: name, kind: .optional_subject)]
      }
   }

   /// The fields of a statement.
   public static func fields(of statement: JsonObject) -> [Field]
   {
      let word = statement.text("stmt") ?? ""
      return CONTROL_FIELDS[word] ?? (EffectPrimitives.ALL[word] ?? []).flatMap(fields)
   }

   /// A field's value as the form shows it.
   public static func text(of field: Field, in statement: JsonObject) throws -> String
   {
      guard statement.has(field.name) else
      {
         return ""
      }

      let value = statement[field.name]

      switch field.kind
      {
         case .flag:
            return value.is_truthy ? "1" : ""

         case .expression, .optional_expression:
            return try text(value)

         case .expressions:
            return BattleChecks.listed(try (value.array?.items ?? []).map(text))

         default:
            return value.words
      }
   }

   /// Sets one field of a statement from the form's text; an optional one without text is taken out.
   public static func set(_ tree: JsonObject, _ path: [Json], _ field: Field, _ given: String) throws
   {
      guard let statement = try node(tree, path).object else
      {
         throw DocumentError("no statement at \(shown(path))")
      }

      let (name, text) = (field.name, given.trimmed)

      guard !text.isEmpty else
      {
         guard field.kind.is_optional else
         {
            throw DocumentError("\(name) needs a value")
         }

         return statement.remove(name)
      }

      switch field.kind
      {
         case .flag:
            statement[name] = true

         case .expression, .optional_expression:
            statement[name] = try expression(text)

         case .expressions:
            let parts = text.split(separator: ",", omittingEmptySubsequences: false)
            statement[name] = .array(JsonArray(try parts.map { try expression(String($0)) }))

         case .number:
            guard let number = PythonNumber.parse(text) else
            {
               throw DocumentError("\(name): a whole number (got \(JsonText.repr(text)))")
            }

            statement[name] = .int(number)

         case .choice(let words) where !words.contains(text):
            throw DocumentError("\(name): one of \(BattleChecks.listed(words)) (got \(JsonText.repr(text)))")

         default:
            statement[name] = .string(text)
      }
   }
}
