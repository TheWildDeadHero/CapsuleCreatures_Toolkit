/// A tree that is not effect code: a part is missing or of the wrong kind.
public struct EffectTreeError: MessageError
{
   public let message: String

   init(_ message: String) { self.message = message }

   static func missing(_ key: String) -> EffectTreeError { EffectTreeError("KeyError: \(JsonText.repr(key))") }

   static func wrong(_ key: String) -> EffectTreeError
   {
      return EffectTreeError("TypeError: \(JsonText.repr(key)) holds something else")
   }
}

/// Writes effect code from its tree, always in the same way.
public struct EffectFormatter
{
   private static let PRECEDENCE = ["or": 1, "and": 2, "==": 3, "!=": 3, "<": 4, "<=": 4, ">": 4, ">=": 4, "<<": 5,
                                    ">>": 5, "+": 6, "-": 6, "*": 7, "/": 7, "%": 7]
   private static let UNARY_PRECEDENCE = 8
   private static let TRAILING_GAP = "   "

   private(set) var lines: [String] = []

   /// The text of a file's tree, or of one owner's.
   public static func format(_ tree: JsonObject) throws -> String
   {
      let items = try tree.has("owners") ? objects(tree, "owners") : [tree]
      var writer = EffectFormatter()
      var previous: JsonObject?

      for item in items
      {
         let is_comment = item.text("stmt") == "comment"
         let is_trailing = item["trailing"].is_truthy

         // An empty line between owners; a comment stays with the owner below it unless it stands alone.
         if let previous
         {
            let sticks = previous.text("stmt") == "comment" && !previous["trailing"].is_truthy &&
                         !previous["gap"].is_truthy

            if !(is_comment && is_trailing) && !sticks
            {
               writer.lines.append("")
            }
         }

         if is_comment
         {
            try writer.comment(item, 0)
         }
         else
         {
            try writer.owner(item)
         }

         previous = item
      }

      return writer.lines.isEmpty ? "" : writer.lines.joined(separator: "\n") + "\n"
   }

   /// The first line of a handler or a statement, without what opens its block or ends it.
   public static func head(of node: JsonObject, is_handler: Bool) -> String
   {
      var writer = EffectFormatter()

      do
      {
         try is_handler ? writer.handler(node, 0) : writer.statement(node, 0)
      }
      catch
      {
         return "? \(node.text("stmt") ?? "member")"
      }

      let line = (writer.lines.first ?? "").trimmed_spaces
      let tail = [" {}", " {", ";"].first(where: line.hasSuffix) ?? ""
      return String(line.dropLast(tail.count))
   }

   /// A `point NAME` member's text after the name, as a manifest's handler holds it.
   static func point_code(_ member: JsonObject) throws -> String
   {
      var writer = EffectFormatter()
      try writer.handler(member, 0)
      let head = "point \(member["point"].words) "
      let text = writer.lines.joined(separator: "\n")
      return text.hasPrefix(head) ? String(text.dropFirst(head.count)) : text
   }

   // -- parts of a tree ----------------------------------------------------------------------------------------------

   private static func text(_ node: JsonObject, _ key: String) throws -> String
   {
      guard node.has(key) else
      {
         throw EffectTreeError.missing(key)
      }

      return node[key].words
   }

   private static func array(_ node: JsonObject, _ key: String) throws -> [Json]
   {
      guard node.has(key) else
      {
         throw EffectTreeError.missing(key)
      }

      guard let found = node.array(key) else
      {
         throw EffectTreeError.wrong(key)
      }

      return found.items
   }

   private static func objects(_ node: JsonObject, _ key: String) throws -> [JsonObject]
   {
      return try array(node, key).map { value in
         guard let object = value.object else
         {
            throw EffectTreeError.wrong(key)
         }

         return object
      }
   }

   // -- names and expressions ----------------------------------------------------------------------------------------

   /// A name as an expression has it: in quotes when it would read as something else.
   public static func format_name(_ name: String) -> String
   {
      let is_word = EffectLanguage.CONTEXT_WORDS.contains(name) || ["and", "or", "not"].contains(name) ||
                    EffectLanguage.FUNCTIONS.contains(name)
      return is_word ? quoted(name) : format_id(name)
   }

   /// A name after a statement's word or in a reference: in quotes only with spaces or marks.
   public static func format_id(_ name: String) -> String
   {
      return EffectLexer.is_plain_name(name) ? name : quoted(name)
   }

   private static func quoted(_ name: String) -> String { JsonText.format_flat(.string(name)) }

   /// An expression, with only the parentheses it needs.
   public static func format_expression(_ value: Json, _ precedence: Int = 0) throws -> String
   {
      switch value
      {
         case .int, .big:
            let text = JsonText.number_text(value)
            return text.hasPrefix("-") && precedence > UNARY_PRECEDENCE ? "(\(text))" : text

         case .object(let node):
            return try format_operation(node, precedence)

         default:
            throw ScriptError("not an expression: \(JsonText.repr(value))")
      }
   }

   private static func format_operation(_ node: JsonObject, _ precedence: Int) throws -> String
   {
      if node.has("dec")
      {
         return try text(node, "dec")
      }

      if node.has("name")
      {
         return format_name(try text(node, "name"))
      }

      if node.has("subject")
      {
         return try text(node, "subject")
      }

      if node.has("ref")
      {
         return try format_reference(node)
      }

      if node.has("call")
      {
         let arguments = try array(node, "args").map { try format_expression($0) }
         return "\(try text(node, "call"))(\(BattleChecks.listed(arguments)))"
      }

      let word = try text(node, "op")
      let arguments = try array(node, "args")

      if word == "not" || word == "neg"
      {
         guard let operand = arguments.first else
         {
            throw EffectTreeError("IndexError: list index out of range")
         }

         let inner = try format_expression(operand, UNARY_PRECEDENCE)
         let made = word == "not" ? "not \(inner)" : "-\(inner)"
         return precedence > UNARY_PRECEDENCE ? "(\(made))" : made
      }

      guard let own = PRECEDENCE[word] else
      {
         throw EffectTreeError.missing(word)
      }

      guard arguments.count == BattleChecks.PAIR else
      {
         throw EffectTreeError.wrong("args")
      }

      let made = "\(try format_expression(arguments[0], own)) \(word) \(try format_expression(arguments[1], own + 1))"
      return precedence > own ? "(\(made))" : made
   }

   private static func format_reference(_ node: JsonObject) throws -> String
   {
      var made = try text(node, "ref")

      if node.has("of")
      {
         let fields = made.split(separator: ".", omittingEmptySubsequences: false).dropFirst().joined(separator: ".")
         made = "side(\(try text(node, "of"))).\(fields)"
      }

      guard node.has("arg") else
      {
         return made
      }

      let argument = node.text("arg").map(format_id) ?? node["arg"].words
      return made + (node.has("index") ? "(\(argument), \(node["index"].words))" : "(\(argument))")
   }

   // -- statements ---------------------------------------------------------------------------------------------------

   private static func format_primitive(_ node: JsonObject, _ word: String) throws -> String
   {
      var parts = [word]

      for parameter in EffectPrimitives.ALL[word]!
      {
         switch parameter
         {
            case .subject(let field), .mode(let field, _, _):
               parts.append(try text(node, field))

            case .side(let field):
               parts.append("side(\(try text(node, field)))")

            case .name(let field, _), .optional_name(let field, _):
               parts += node.has(field) ? [format_id(try text(node, field))] : []

            case .expression(let field), .optional_expression(let field):
               parts += node.has(field) ? [try format_expression(node[field])] : []

            case .expressions(let field):
               parts.append(BattleChecks.listed(try array(node, field).map { try format_expression($0) }))

            case .flags(let words):
               parts += words.filter { node[$0].is_truthy }

            case .keyword_expression(let field, let keyword):
               parts += node.has(field) ? [keyword, try format_expression(node[field])] : []

            case .keyword_subject(let field, let keyword):
               parts += node.has(field) ? [keyword, try text(node, field)] : []

            case .keyword_name(let field, let keyword, _):
               parts += node.has(field) ? [keyword, format_id(try text(node, field))] : []
         }
      }

      return parts.joined(separator: " ")
   }

   private static func indent(_ depth: Int) -> String { String(repeating: EffectLanguage.INDENT, count: depth) }

   private mutating func comment(_ node: JsonObject, _ depth: Int) throws
   {
      let words = try EffectFormatter.text(node, "text")
      let made = "#" + (words.isEmpty ? "" : " \(words)")

      if node["trailing"].is_truthy, !lines.isEmpty
      {
         lines[lines.count - 1] += EffectFormatter.TRAILING_GAP + made
      }
      else
      {
         lines.append(EffectFormatter.indent(depth) + made)
      }
   }

   private mutating func block(_ head: String, _ body: [JsonObject], _ depth: Int) throws
   {
      let lead = EffectFormatter.indent(depth)
      lines.append(lead + head + (body.isEmpty ? " {}" : " {"))
      try rest(of: body, depth)
   }

   /// The statements of a block that is open, and what closes it.
   private mutating func rest(of body: [JsonObject], _ depth: Int) throws
   {
      guard !body.isEmpty else
      {
         return
      }

      for statement in body
      {
         try self.statement(statement, depth + 1)
      }

      lines.append(EffectFormatter.indent(depth) + "}")
   }

   private mutating func otherwise(_ node: JsonObject, _ depth: Int, joins_if: Bool) throws
   {
      guard node.has("else") else
      {
         return
      }

      let body = try EffectFormatter.objects(node, "else")

      if joins_if, body.count == 1, body[0].text("stmt") == "if"
      {
         let condition = try EffectFormatter.format_expression(try EffectFormatter.part(body[0], "cond"))
         let then = try EffectFormatter.objects(body[0], "then")
         lines[lines.count - 1] += " else if \(condition)" + (then.isEmpty ? " {}" : " {")
         try rest(of: then, depth)
         return try otherwise(body[0], depth, joins_if: true)
      }

      lines[lines.count - 1] += body.isEmpty ? " else {}" : " else {"
      try rest(of: body, depth)
   }

   private static func part(_ node: JsonObject, _ key: String) throws -> Json
   {
      guard node.has(key) else
      {
         throw EffectTreeError.missing(key)
      }

      return node[key]
   }

   mutating func statement(_ node: JsonObject, _ depth: Int) throws
   {
      let word = try EffectFormatter.text(node, "stmt")
      let lead = EffectFormatter.indent(depth)
      let text = { (key: String) in try EffectFormatter.text(node, key) }
      let expression = { (key: String, precedence: Int) in
         try EffectFormatter.format_expression(try EffectFormatter.part(node, key), precedence)
      }

      switch word
      {
         case "comment":
            try comment(node, depth)

         case "let":
            lines.append("\(lead)let \(try text("name")) = \(try expression("value", 0));")

         case "assign":
            lines.append("\(lead)\(try expression("target", 0)) \(try text("op")) \(try expression("value", 0));")

         case "if":
            try block("if \(try expression("cond", 0))", try EffectFormatter.objects(node, "then"), depth)
            try otherwise(node, depth, joins_if: true)

         case "chance":
            let precedence = EffectFormatter.PRECEDENCE["/"]!
            let odds = "\(try expression("n", precedence))/\(try expression("m", precedence + 1))"
            try block("chance \(odds)", try EffectFormatter.objects(node, "body"), depth)
            try otherwise(node, depth, joins_if: false)

         case "repeat":
            try block("repeat \(try expression("count", 0)) max \(try text("max"))",
                      try EffectFormatter.objects(node, "body"), depth)

         case "for":
            try block("for \(try text("var")) in \(try text("set"))(\(try text("of")))",
                      try EffectFormatter.objects(node, "body"), depth)

         case "call":
            lines.append("\(lead)call \(try text("sub"));")

         case "yield", "stop", "fail", "return":
            lines.append("\(lead)\(word);")

         case "ask":
            lines.append("\(lead)ask \(try text("kind")) \(try text("who")) into \(try text("into"));")

         default:
            guard EffectPrimitives.ALL.contains(word) else
            {
               throw ScriptError("unknown statement \(JsonText.repr(word))")
            }

            lines.append("\(lead)\(try EffectFormatter.format_primitive(node, word));")
      }
   }

   // -- owners -------------------------------------------------------------------------------------------------------

   mutating func handler(_ node: JsonObject, _ depth: Int) throws
   {
      guard node.text("stmt") != "comment" else
      {
         return try comment(node, depth)
      }

      let key = ["sub", "on", "point"].first(where: node.has)
      var head = try key.map { "\($0) \(try EffectFormatter.text(node, $0))" } ?? EffectFormatter.text(node, "phase")

      if key == "on", node[EffectHooks.PER_FOE_WORD].is_truthy
      {
         head += " \(EffectHooks.PER_FOE_WORD)"
      }

      if node.has("when")
      {
         head += " when \(try EffectFormatter.format_expression(node["when"]))"
      }

      try block(head, try EffectFormatter.objects(node, "body"), depth)
   }

   private mutating func owner(_ node: JsonObject) throws
   {
      guard let owner = node.child("owner") else
      {
         throw node.has("owner") ? EffectTreeError.wrong("owner") : EffectTreeError.missing("owner")
      }

      let head = "\(try EffectFormatter.text(owner, "kind")) " +
                 EffectFormatter.quoted(try EffectFormatter.text(owner, "name"))
      let members = try node.has("handlers") ? EffectFormatter.objects(node, "handlers") : []
      let is_announced = node["announce"].is_truthy

      guard !members.isEmpty || node.has("tags") || is_announced else
      {
         return lines.append(head + " {}")
      }

      lines.append(head + " {")
      let first = members.prefix { $0.text("stmt") == "comment" && $0["trailing"].is_truthy }

      for comment in first
      {
         try self.comment(comment, 1)
      }

      if node.has("tags")
      {
         let tags = try EffectFormatter.array(node, "tags").map { EffectFormatter.format_id($0.words) }
         lines.append("\(EffectLanguage.INDENT)tags [\(BattleChecks.listed(tags))];")
      }

      if is_announced
      {
         lines.append("\(EffectLanguage.INDENT)announce;")
      }

      for member in members.dropFirst(first.count)
      {
         try handler(member, 1)
      }

      lines.append("}")
   }

   // -- trees from elsewhere -----------------------------------------------------------------------------------------

   /// A tree with its negated numbers as numbers.
   public static func normalized(_ value: Json) -> Json
   {
      switch value
      {
         case .array(let list):
            return .array(JsonArray(list.items.map(normalized)))

         case .object(let node):
            let made = JsonObject(node.entries.map { ($0, normalized($1)) })

            if made.text("op") == "neg", let arguments = made.array("args"), arguments.count == 1,
               let number = arguments[0].integer
            {
               return .int(-number)
            }

            return .object(made)

         default:
            return value
      }
   }

   /// A file's or an owner's tree given as JSON.
   public static func tree(from value: Json) throws -> JsonObject
   {
      guard let given = value.object, given.get("schema", missing: .string(EffectLanguage.SCHEMA)).text ==
            EffectLanguage.SCHEMA else
      {
         throw ScriptError("not a \(EffectLanguage.SCHEMA) document")
      }

      guard given.has("owners") || given.has("owner") else
      {
         throw ScriptError("an effect AST has \"owners\" (a file) or \"owner\" (one owner)")
      }

      return normalized(value).object!
   }
}
