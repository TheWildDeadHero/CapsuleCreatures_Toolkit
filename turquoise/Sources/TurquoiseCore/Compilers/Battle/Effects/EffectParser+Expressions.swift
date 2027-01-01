/// Expressions of effect code.
extension EffectParser
{
   /// Two-sided operators by how tightly they bind, loosest first.
   private static let LEVELS = [["or"], ["and"], ["==", "!="], ["<", "<=", ">", ">="], ["<<", ">>"], ["+", "-"],
                                ["*", "/", "%"]]

   private static let DECIMAL = 10
   private static let HEX = 16
   private static let HEX_PREFIX = 2

   /// Reads an expression.
   mutating func expression() throws -> Json
   {
      var made: [JsonObject] = []
      let found = try binary(0, &made)

      // An operation has the place of the word after its whole expression, as in the engine.
      for node in made
      {
         at(node, next)
      }

      return found
   }

   /// A number's value; one too large to compute with keeps its digits.
   static func number(_ text: String) -> Json
   {
      let is_hex = text.lowercased().hasPrefix("0x")
      let digits = is_hex ? text.dropFirst(HEX_PREFIX) : text[...]
      return Int(digits, radix: is_hex ? HEX : DECIMAL).map(Json.int) ??
             .big(is_hex ? text : String(digits.drop { $0 == "0" }))
   }

   private static func operation(_ word: String, _ arguments: [Json]) -> JsonObject
   {
      return JsonObject([("op", .string(word)), ("args", .array(JsonArray(arguments)))])
   }

   /// The next word if it is one of some operators.
   private func operator_word(_ words: [String]) -> String?
   {
      guard next.kind == .symbol || next.kind == .name else
      {
         return nil
      }

      return words.contains(next.text) ? next.text : nil
   }

   private mutating func binary(_ level: Int, _ made: inout [JsonObject]) throws -> Json
   {
      guard level < EffectParser.LEVELS.count else
      {
         return try unary(&made)
      }

      var found = try binary(level + 1, &made)

      while let word = operator_word(EffectParser.LEVELS[level])
      {
         position += 1
         let node = EffectParser.operation(word, [found, try binary(level + 1, &made)])
         made.append(node)
         found = .object(node)
      }

      return found
   }

   private mutating func unary(_ made: inout [JsonObject]) throws -> Json
   {
      guard let word = operator_word(["-", "not"]) else
      {
         return try atom()
      }

      position += 1
      let inner = try unary(&made)

      if word == "-"
      {
         // A negated number is a number.
         switch inner
         {
            case .int(let value):
               return .int(-value)

            case .big(let digits):
               return .big(digits.hasPrefix("-") ? String(digits.dropFirst()) : "-" + digits)

            default:
               break
         }
      }

      let node = EffectParser.operation(word == "-" ? "neg" : word, [inner])
      made.append(node)
      return .object(node)
   }

   /// The next word, which must not be the end.
   private mutating func take() throws -> EffectToken
   {
      guard next.kind != .end else
      {
         throw error("expected a value, got the end")
      }

      position += 1
      return tokens[position - 1]
   }

   private mutating func take(_ symbol: String) throws
   {
      guard is_symbol(symbol) else
      {
         let got = next.kind == .end ? "the end" : JsonText.repr(next.text)
         throw error("expected \(symbol), got \(got)")
      }

      position += 1
   }

   /// Reads a number, a name, a text, a call, a reference or an expression in parentheses.
   mutating func atom() throws -> Json
   {
      let start = try take()

      switch start.kind
      {
         case .number:
            return EffectParser.number(start.text)

         case .decimal:
            return .object(at(JsonObject([("dec", .string(EffectParser.normal_decimal(start.text)))]), start))

         case .text:
            return .object(at(JsonObject([("name", .string(start.text))]), start))

         case .symbol where start.text == "(":
            let found = try expression()
            try take(")")
            return found

         case .name where !["and", "or", "not"].contains(start.text):
            return .object(try named(start))

         default:
            throw error("unexpected \(JsonText.repr(start.text))", start)
      }
   }

   /// The usual way to write a decimal number: no zeros at its ends but one.
   private static func normal_decimal(_ text: String) -> String
   {
      let parts = text.split(separator: ".")
      let whole = parts[0].drop { $0 == "0" }
      var share = parts[1]

      while share.last == "0"
      {
         share.removeLast()
      }

      return "\(whole.isEmpty ? "0" : whole).\(share.isEmpty ? "0" : share)"
   }

   /// What a name starts: a side's field, a call, a reference, a battler or a name alone.
   private mutating func named(_ start: EffectToken) throws -> JsonObject
   {
      let name = start.text

      if name == "side", skip("(")
      {
         let subject = try plain_word("a subject")
         try take(")")

         guard is_symbol(".") else
         {
            throw error("side(...) needs a field (side(x).layers(c), ...)", start)
         }

         return try reference([name], start, of: subject)
      }

      if skip("(")
      {
         var arguments = is_symbol(")") ? [] : [try expression()]

         while skip(",")
         {
            arguments.append(try expression())
         }

         try take(")")
         return at(JsonObject([("call", .string(name)), ("args", .array(JsonArray(arguments)))]), start)
      }

      if is_symbol(".")
      {
         return try reference([name], start)
      }

      let key = EffectLanguage.BATTLER_SUBJECTS.contains(name) ? "subject"
                                                               : EffectReferences.GLOBAL.contains(name) ? "ref" : "name"
      return at(JsonObject([(key, .string(name))]), start)
   }

   private mutating func plain_word(_ what: String) throws -> String
   {
      guard next.kind == .name else
      {
         throw error("expected \(what), got \(JsonText.repr(next.text))")
      }

      position += 1
      return tokens[position - 1].text
   }

   /// The fields after the start of a reference, and its argument.
   private mutating func reference(_ first: [String], _ start: EffectToken, of subject: String? = nil) throws
      -> JsonObject
   {
      var parts = first
      let node = JsonObject([("ref", "")])

      if let subject
      {
         node["of"] = .string(subject)
      }

      if parts == [EffectLanguage.INPUT_SUBJECT], is_symbol("."), token(after: 1).kind == .number
      {
         position += EffectParser.INPUT_TOKENS
         parts.append(tokens[position - 1].text)
      }

      while skip(".")
      {
         parts.append(try plain_word("a field name"))
      }

      if skip("(")
      {
         node["arg"] = try reference_argument()

         if skip(",")
         {
            let index = try reference_argument()

            guard index.text == nil else
            {
               throw error("a ref's second argument is an element number", tokens[position - 1])
            }

            node["index"] = index
         }

         try take(")")
      }

      node["ref"] = .string(parts.joined(separator: "."))
      return at(node, start)
   }

   private mutating func reference_argument() throws -> Json
   {
      let token = next

      guard [.name, .text, .number].contains(token.kind) else
      {
         throw error("expected a name or a number, got \(JsonText.repr(token.text))")
      }

      position += 1
      return token.kind == .number ? EffectParser.number(token.text) : .string(token.text)
   }
}
