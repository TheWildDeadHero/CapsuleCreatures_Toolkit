/// Statements of effect code.
extension EffectParser
{
   private static let ASSIGNMENTS = ["=", "+=", "-="]

   /// Reads the statements between braces.
   mutating func block() throws -> [JsonObject]
   {
      try expect("{")
      var found: [JsonObject] = []

      while !is_symbol("}")
      {
         guard next.kind != .end else
         {
            throw error("missing '}' at the end of a block")
         }

         found.append(try statement())
      }

      try expect("}")
      return found
   }

   private mutating func body() throws -> Json { EffectParser.objects(try block()) }

   mutating func statement() throws -> JsonObject
   {
      let start = next

      if start.kind == .comment
      {
         return comment()
      }

      guard start.kind == .name else
      {
         throw error("expected a statement, got \(JsonText.repr(start.text))")
      }

      switch start.text
      {
         case "let":
            position += 1
            let node = JsonObject([("stmt", "let"), ("name", .string(try name("a local name")))])
            try expect("=")
            node["value"] = try expression()
            try expect(";")
            return at(node, start)

         case "if":
            return try if_statement()

         case "chance":
            return try chance_statement()

         case "repeat":
            return try repeat_statement()

         case "for":
            return try for_statement()

         case "call":
            position += 1
            let node = JsonObject([("stmt", "call"), ("sub", .string(try name("a sub name")))])
            try expect(";")
            return at(node, start)

         case "yield", "stop", "fail", "return":
            position += 1
            try expect(";")
            return at(JsonObject([("stmt", .string(start.text))]), start)

         case "ask":
            return try ask_statement()

         default:
            let after = token(after: 1)
            let is_assigned = after.kind == .symbol && (EffectParser.ASSIGNMENTS + ["."]).contains(after.text)
            return EffectPrimitives.ALL.contains(start.text) && !is_assigned ? try primitive() : try assignment()
      }
   }

   private mutating func if_statement() throws -> JsonObject
   {
      let start = next
      position += 1
      let node = JsonObject([("stmt", "if")])
      node["cond"] = try expression()
      node["then"] = try body()

      if skip(word: "else")
      {
         node["else"] = is_word("if") ? EffectParser.objects([try if_statement()]) : try body()
      }

      return at(node, start)
   }

   private mutating func chance_statement() throws -> JsonObject
   {
      let start = next
      position += 1
      let odds = try expression().object

      guard let odds, odds.text("op") == "/", let parts = odds.array("args") else
      {
         throw error("chance takes odds n/m", start)
      }

      let node = JsonObject([("stmt", "chance"), ("n", parts[0]), ("m", parts[1])])
      node["body"] = try body()

      if skip(word: "else")
      {
         node["else"] = try body()
      }

      return at(node, start)
   }

   private mutating func repeat_statement() throws -> JsonObject
   {
      let start = next
      position += 1
      let node = JsonObject([("stmt", "repeat")])
      node["count"] = try expression()

      guard skip(word: "max") else
      {
         throw error("repeat needs `max N` (its bound)")
      }

      guard next.kind == .number else
      {
         throw error("repeat max takes a number")
      }

      node["max"] = EffectParser.number(next.text)
      position += 1
      node["body"] = try body()
      return at(node, start)
   }

   private mutating func for_statement() throws -> JsonObject
   {
      let start = next
      position += 1
      let node = JsonObject([("stmt", "for"), ("var", .string(try name("a loop variable")))])

      guard skip(word: "in") else
      {
         throw error("expected `in`")
      }

      node["set"] = .string(try name("a battler set (\(BattleChecks.listed(EffectLanguage.BATTLER_SETS)))"))
      try expect("(")
      node["of"] = .string(try name("a subject"))
      try expect(")")
      node["body"] = try body()
      return at(node, start)
   }

   private mutating func ask_statement() throws -> JsonObject
   {
      let start = next
      position += 1
      let kinds = BattleChecks.listed(EffectLanguage.ASK_KINDS)
      let node = JsonObject([("stmt", "ask"), ("kind", .string(try name("a request kind (\(kinds))")))])
      node["who"] = .string(try name("a subject"))

      guard skip(word: "into") else
      {
         throw error("expected `into NAME`")
      }

      node["into"] = .string(try name("a local name"))
      try expect(";")
      return at(node, start)
   }

   private mutating func assignment() throws -> JsonObject
   {
      let start = next
      let target = try atom()

      guard let object = target.object, object.has("ref") || object.has("name") else
      {
         throw error("expected a statement", start)
      }

      guard next.kind == .symbol, EffectParser.ASSIGNMENTS.contains(next.text) else
      {
         throw error("expected a statement (unknown word \(JsonText.repr(start.text)))", start)
      }

      let node = JsonObject([("stmt", "assign"), ("target", target), ("op", .string(next.text))])
      position += 1
      node["value"] = try expression()
      try expect(";")
      return at(node, start)
   }

   // -- statements by signature --------------------------------------------------------------------------------------

   private mutating func primitive() throws -> JsonObject
   {
      let start = next
      let word = start.text
      let parameters = EffectPrimitives.ALL[word]!
      let node = JsonObject([("stmt", .string(word))])
      position += 1

      for parameter in parameters
      {
         try read(parameter, word, parameters, into: node)
      }

      try expect(";")
      return at(node, start)
   }

   private mutating func read(_ parameter: EffectPrimitives.Parameter, _ word: String,
                              _ parameters: [EffectPrimitives.Parameter], into node: JsonObject) throws
   {
      switch parameter
      {
         case .subject(let field):
            node[field] = .string(try name("a subject"))

         case .side(let field):
            guard skip(word: "side") else
            {
               throw error("\(word) takes side(subject)")
            }

            try expect("(")
            node[field] = .string(try name("a subject"))
            try expect(")")

         case .name(let field, let list):
            node[field] = .string(try name_or_text("a name from \(list)"))

         case .optional_name(let field, let list):
            if !is_symbol(";")
            {
               node[field] = .string(try name_or_text("a name from \(list)"))
            }

         case .expression(let field):
            node[field] = try expression()

         case .optional_expression(let field):
            var flags: [String] = []

            if case .flags(let words) = parameters.last
            {
               flags = words
            }

            if !is_symbol(";") && !(next.kind == .name && flags.contains(next.text))
            {
               node[field] = try expression()
            }

         case .expressions(let field):
            var found = [try expression()]

            while skip(",")
            {
               found.append(try expression())
            }

            node[field] = .array(JsonArray(found))

         case .flags(let words):
            try flags(words, word, into: node)

         case .mode(let field, let missing, let words):
            if next.kind == .name, words.contains(next.text)
            {
               node[field] = .string(next.text)
               position += 1
            }
            else if let missing
            {
               node[field] = .string(missing)
            }
            else
            {
               throw error("\(word) takes one of \(BattleChecks.listed(words))")
            }

         case .keyword_expression(let field, let keyword):
            if skip(word: keyword)
            {
               node[field] = try expression()
            }

         case .keyword_subject(let field, let keyword):
            if skip(word: keyword)
            {
               node[field] = .string(try name("a subject"))
            }

         case .keyword_name(let field, let keyword, let list):
            if skip(word: keyword)
            {
               node[field] = .string(try name_or_text("a name from \(list)"))
            }
      }
   }

   private mutating func flags(_ words: [String], _ word: String, into node: JsonObject) throws
   {
      while next.kind == .name, words.contains(next.text)
      {
         guard !node.has(next.text) else
         {
            throw error("\(next.text) is given twice")
         }

         node[next.text] = true
         position += 1
      }

      if word == "lock", is_word("no_pp")
      {
         throw error("lock's no_pp is `free` now (the locked action pays no cost)")
      }
   }
}
