/// Collects the names an owner's code uses, each with the list it is of, as the effect compiler resolves them: a
/// statement's or a reference's argument names its list; a name alone in an expression is of the kind expected there.
struct LogicWalker
{
   /// A name in the code.
   struct Use
   {
      /// The list it is of, or nil when that is not evident.
      let list: String?
      let name: String

      /// Where it is, in words.
      let place: String

      /// Gives it another name.
      let rename: (String) -> Void
   }

   /// Arguments of statements that are expressions of a known kind.
   private static let EXPECTED = ["set_item item": "item", "set_passive passive": "passive", "use_move move": "move",
                                  "set_types types": "type"]

   /// Functions whose value is one of their arguments.
   private static let PASSING_FUNCTIONS: Set = ["min", "max", "clamp", "pick"]

   /// Arguments that name a volatile condition's own counter or word.
   private static let SLOT_ARGUMENTS: Set = ["counters", "words"]
   private static let PLACE_ARGUMENT = "index"
   private static let ANY = "?"

   /// The statements that make a local value, and where each has its name.
   private static let LOCAL_FIELDS = ["let": "name", "for": "var", "ask": "into"]
   private static let COMPARED = 2

   private let lists: OrderedMap<String, [String]>

   /// Where a part is, or empty when it has no place.
   private let label: (JsonObject) -> String
   private(set) var uses: [Use] = []
   private var locals: Set<String> = []

   init(_ lists: OrderedMap<String, [String]>, label: @escaping (JsonObject) -> String)
   {
      self.lists = lists
      self.label = label
   }

   // -- names --------------------------------------------------------------------------------------------------------

   private mutating func add(_ list: String?, _ holder: JsonObject, _ key: String, at node: JsonObject)
   {
      if let name = holder.text(key)
      {
         uses.append(Use(list: list, name: name, place: label(node)) { holder[key] = .string($0) })
      }
   }

   private func has(_ list: String, _ name: String) -> Bool { lists[list]?.contains(name) == true }

   // -- owners -------------------------------------------------------------------------------------------------------

   /// Walks an owner: its name, its tags and its members.
   mutating func owner(_ node: JsonObject)
   {
      if let head = node.child("owner")
      {
         add(LogicOwners.KIND_LISTS[head.text("kind") ?? ""], head, "name", at: node)
      }

      if let tags = node.array("tags")
      {
         for (index, tag) in tags.items.enumerated()
         {
            tag.text.map { name in
               uses.append(Use(list: "tags", name: name, place: label(node)) { tags.items[index] = .string($0) })
            }
         }
      }

      node.objects("handlers").filter { !LogicOwners.is_comment($0) }.forEach { member($0) }
   }

   /// Walks a member of an owner.
   mutating func member(_ handler: JsonObject)
   {
      locals = []
      declare(handler["body"])

      if handler.has("point")
      {
         add("points", handler, "point", at: handler)
      }

      expression(handler["when"], at: handler)
      block(handler["body"], at: handler)
   }

   /// Finds the local values a block makes, also in the blocks inside it.
   private mutating func declare(_ body: Json)
   {
      for statement in body.array?.items.compactMap(\.object) ?? []
      {
         if let name = LogicWalker.LOCAL_FIELDS[statement.text("stmt") ?? ""].flatMap(statement.text)
         {
            locals.insert(name)
         }

         ["body", "then", "else"].forEach { declare(statement[$0]) }
      }
   }

   // -- expressions --------------------------------------------------------------------------------------------------

   private func reference(_ node: JsonObject) -> EffectReference?
   {
      let parts = node["ref"].words.split(separator: ".", maxSplits: 1,
                                          omittingEmptySubsequences: false).map(String.init)

      guard parts.count > 1 else
      {
         return EffectReferences.GLOBAL[parts[0]]
      }

      let tables = LogicLanguage.REFERENCES
      return (["move", "field", "side"].contains(parts[0]) ? tables[parts[0]] : EffectReferences.BATTLER)?[parts[1]]
   }

   /// The kind of an expression's value when it is evident.
   private func kind(_ value: Json) -> String?
   {
      guard let node = value.object else
      {
         return nil
      }

      if node.has("ref")
      {
         return reference(node)?.kind
      }

      let passes = LogicWalker.PASSING_FUNCTIONS.contains(node.text("call") ?? "")
      return passes ? node.array("args")?.items.first.flatMap(kind) : nil
   }

   private mutating func expression(_ value: Json, at outer: JsonObject, expected: String? = nil)
   {
      guard let node = value.object else
      {
         return
      }

      let place = label(node).isEmpty ? outer : node
      let arguments = node.array("args")?.items ?? []

      if node.has("name")
      {
         name(node, at: place, expected)
      }
      else if node.has("ref")
      {
         argument(node, at: place)
      }
      else if let mark = node.text("op")
      {
         let compares = EffectLanguage.COMPARISONS.contains(mark) && arguments.count == LogicWalker.COMPARED

         for (index, argument) in arguments.enumerated()
         {
            expression(argument, at: place, expected: compares ? kind(arguments[1 - index]) : nil)
         }
      }
      else if let function = node.text("call")
      {
         let passed = LogicWalker.PASSING_FUNCTIONS.contains(function) ? expected : nil
         arguments.forEach { expression($0, at: place, expected: passed) }
      }
   }

   /// A name alone: a local value, a name of the expected kind, or of the one list that has it.
   private mutating func name(_ node: JsonObject, at place: JsonObject, _ expected: String?)
   {
      guard let name = node.text("name"), !locals.contains(name) else
      {
         return
      }

      let kinds = EffectLanguage.VALUE_KINDS
      let having = kinds.values.filter { has($0, name) }
      add(expected.flatMap { kinds[$0] } ?? (having.count == 1 ? having[0] : nil), node, "name", at: place)
   }

   private mutating func argument(_ node: JsonObject, at place: JsonObject)
   {
      guard let reference = reference(node), let name = node.text("arg") else
      {
         return
      }

      if reference.has == LogicWalker.ANY
      {
         add(EffectLanguage.HAS_LOOKUP.first { has($0.list, name) }?.list, node, "arg", at: place)
      }
      else if let list = reference.arg, list != LogicWalker.PLACE_ARGUMENT
      {
         add(LogicWalker.SLOT_ARGUMENTS.contains(list) ? "volatiles" : list, node, "arg", at: place)
      }
   }

   // -- statements ---------------------------------------------------------------------------------------------------

   private mutating func block(_ body: Json, at outer: JsonObject)
   {
      for statement in body.array?.items.compactMap(\.object) ?? []
      {
         self.statement(statement, at: label(statement).isEmpty ? outer : statement)
      }
   }

   private mutating func statement(_ node: JsonObject, at place: JsonObject)
   {
      let word = node.text("stmt") ?? ""

      switch word
      {
         case "let":
            expression(node["value"], at: place)

         case "assign":
            expression(node["target"], at: place)
            expression(node["value"], at: place, expected: kind(node["target"]))

         case "if", "chance", "repeat", "for":
            ["cond", "n", "m", "count"].forEach { expression(node[$0], at: place) }
            LogicTree.STATEMENT_BLOCKS[word]?.forEach { block(node[$0], at: place) }

         default:
            EffectPrimitives.ALL[word]?.forEach { parameter($0, of: node, word, at: place) }
      }
   }

   private mutating func parameter(_ parameter: EffectPrimitives.Parameter, of node: JsonObject, _ word: String,
                                   at place: JsonObject)
   {
      switch parameter
      {
         case .name(let field, let list), .optional_name(let field, let list), .keyword_name(let field, _, let list):
            add(list, node, field, at: place)

         case .expression(let field), .optional_expression(let field), .keyword_expression(let field, _):
            expression(node[field], at: place, expected: LogicWalker.EXPECTED["\(word) \(field)"])

         case .expressions(let field):
            for value in node.array(field)?.items ?? []
            {
               expression(value, at: place, expected: LogicWalker.EXPECTED["\(word) \(field)"])
            }

         default:
            break
      }
   }
}
