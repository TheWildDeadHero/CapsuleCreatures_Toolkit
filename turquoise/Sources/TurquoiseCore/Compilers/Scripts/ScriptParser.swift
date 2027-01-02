/// A part of a parsed script: an object with its kind ("k"), its place ("line", "col") and what its kind needs. The
/// kinds and fields are those of the engine's compiler, so both can be compared.
public typealias ScriptNode = JsonObject

/// Reads one script source into its declarations (the engine's tools/script_compiler.py). The statements are read by
/// `ScriptParser+Statements`, `+Games` and `+Fields`.
public struct ScriptParser
{
   /// Where the brace of "movement NAME {" stands, seen from its first word.
   private static let BRACE_AHEAD = 2

   let language: ScriptLanguage
   private let file: String
   private let tokens: [ScriptToken]
   private var at = 0

   /// Splits a source.
   public init(_ source: String, file: String, _ language: ScriptLanguage) throws
   {
      self.language = language
      self.file = file
      tokens = try ScriptLexer.tokens(source, file: file, keywords: language.keywords)
   }

   /// The declarations of the whole source.
   public mutating func declarations() throws -> [ScriptNode]
   {
      var found: [ScriptNode] = []

      while next.kind != .end
      {
         found.append(try declaration())
      }

      return found
   }

   // -- tokens -------------------------------------------------------------------------------------------------------

   /// The next token.
   var next: ScriptToken { ahead(0) }

   /// A later token; behind the last one is the last one.
   func ahead(_ distance: Int) -> ScriptToken { tokens[min(at + distance, tokens.count - 1)] }

   /// An error at a token, or at the next one.
   func error(_ reason: String, _ token: ScriptToken? = nil) -> ScriptError
   {
      let token = token ?? next
      return ScriptError(reason, file: file, line: token.line, column: token.column)
   }

   /// A token as messages show it.
   func shown(_ token: ScriptToken) -> String
   {
      return JsonText.repr(.string(token.text.isEmpty ? "end of file" : token.text))
   }

   @discardableResult
   mutating func take() -> ScriptToken
   {
      let token = next
      at += 1
      return token
   }

   /// Whether a word or symbol comes next.
   func is_at(_ text: String) -> Bool
   {
      return next.text == text && (next.kind == .name || next.kind == .symbol)
   }

   /// Whether a name that is one of some words comes next.
   func is_at_name(_ words: some Sequence<String>) -> Bool { next.kind == .name && words.contains(next.text) }

   /// Takes a word or symbol, if it comes next.
   mutating func accept(_ text: String) -> Bool
   {
      guard is_at(text) else
      {
         return false
      }

      at += 1
      return true
   }

   /// Takes a word or symbol that has to come next.
   mutating func expect(_ text: String) throws
   {
      guard accept(text) else
      {
         throw error("expected '\(text)', found \(shown(next))")
      }
   }

   /// Takes a name that is no word of the language.
   mutating func name(_ what: String) throws -> String
   {
      guard next.kind == .name, !language.keywords.contains(next.text) else
      {
         throw error("expected \(what), found \(shown(next))")
      }

      return take().text
   }

   mutating func number() throws -> Int
   {
      guard next.kind == .number else
      {
         throw error("expected a number, found \(shown(next))")
      }

      return ScriptLexer.value(of: take().text)
   }

   /// Takes one of some words.
   mutating func word(_ allowed: [String]) throws -> String
   {
      guard allowed.contains(next.text) else
      {
         throw error("expected \(allowed.joined(separator: ", ")), found \(shown(next))")
      }

      return take().text
   }

   /// Takes one of some words, if one comes next.
   mutating func optional_word(_ allowed: [String]) -> String?
   {
      return allowed.contains(next.text) ? take().text : nil
   }

   /// A node at a token.
   func node(_ kind: String, _ token: ScriptToken, _ fields: KeyValuePairs<String, Json> = [:]) -> ScriptNode
   {
      return ScriptNode([("k", .string(kind)), ("line", .int(token.line)), ("col", .int(token.column))] +
                        fields.map { ($0.key, $0.value) })
   }

   /// Items separated by commas, at least one.
   mutating func list<Item>(_ item: (inout ScriptParser) throws -> Item) throws -> [Item]
   {
      var items = [try item(&self)]

      while accept(",")
      {
         items.append(try item(&self))
      }

      return items
   }

   // -- declarations -------------------------------------------------------------------------------------------------

   private mutating func declaration() throws -> ScriptNode
   {
      let start = next

      if accept("flag")
      {
         let name = try name("a flag name")
         let lifetime = accept(":") ? try lifetime() : language.lifetimes[0]
         try expect(";")
         return node("flag", start, ["name": .string(name), "lifetime": .string(lifetime)])
      }

      if accept("var")
      {
         return try variable(start)
      }

      if accept("const")
      {
         let name = try name("a constant name")
         try expect("=")
         let value = try number()
         try expect(";")
         return node("const", start, ["name": .string(name), "value": .int(value)])
      }

      if accept("native")
      {
         return try native(start)
      }

      if accept("script")
      {
         let name = try name("a script name")
         return node("script", start, ["name": .string(name), "body": try block()])
      }

      if accept("map_scripts")
      {
         return try map_scripts(start)
      }

      if is_at("when")
      {
         return try when(start) { try $0.declaration_block() }
      }

      if let found = try listed_declaration(start)
      {
         return found
      }

      throw error("expected a declaration (flag, var, const, native, script, map_scripts, when, movement, mart, " +
                  "step), found \(shown(start))")
   }

   private mutating func variable(_ start: ScriptToken) throws -> ScriptNode
   {
      let name = try name("a variable name")
      try expect(":")

      guard ScriptLanguage.TYPES[next.text] != nil else
      {
         throw error("expected a type: u8, u16 or u32")
      }

      let type = take().text
      let lifetime = language.lifetimes.contains(next.text) ? try lifetime() : language.lifetimes[0]
      var range = Json.null

      if next.kind == .number
      {
         let lowest = try number()
         try expect("..")
         range = .integers([lowest, try number()])
      }

      try expect(";")
      return node("var", start, ["name": .string(name), "type": .string(type), "lifetime": .string(lifetime),
                                 "range": range])
   }

   private mutating func native(_ start: ScriptToken) throws -> ScriptNode
   {
      let name = try name("a native name")
      try expect("(")
      let parameters = is_at(")") ? [] : try list { try $0.name("a parameter name") }
      try expect(")")
      let returns = accept("->")

      if returns
      {
         try expect("value")
      }

      let waits = accept("waits")
      try expect(";")
      return node("native", start, ["name": .string(name), "params": .strings(parameters), "returns": .bool(returns),
                                    "waits": .bool(waits)])
   }

   private mutating func map_scripts(_ start: ScriptToken) throws -> ScriptNode
   {
      let name = try name("a map name")
      try expect("{")
      let entries = JsonArray()

      while !accept("}")
      {
         let entry = next

         guard language.triggers.contains(entry.text) else
         {
            throw error("expected \(language.triggers.joined(separator: ", "))")
         }

         take()
         let condition = ScriptLanguage.CONDITION_TRIGGERS.contains(entry.text) ? Json.object(try condition()) : .null
         try expect("->")
         let script = try self.name("a script name")
         try expect(";")
         entries.append(.object(node("trigger", entry, ["kind": .string(entry.text), "cond": condition,
                                                        "script": .string(script)])))
      }

      return node("map_scripts", start, ["name": .string(name), "entries": .array(entries)])
   }

   /// A named move route, shop list or route step. Their words are no keywords, so what follows tells them apart.
   private mutating func listed_declaration(_ start: ScriptToken) throws -> ScriptNode?
   {
      let mark = ahead(ScriptParser.BRACE_AHEAD).text

      guard ["movement", "mart", "step"].contains(where: is_at), ahead(1).kind == .name,
            mark == (start.text == "step" ? ";" : "{") else
      {
         return nil
      }

      take()

      switch start.text
      {
         case "movement":
            let name = try name("a movement name")
            return node("movement", start, ["name": .string(name), "steps": try route_steps()])

         case "mart":
            let name = try name("a mart name")
            try expect("{")
            let items = is_at("}") ? [] : try list { Json.object(try $0.operand()) }
            try expect("}")
            return node("mart", start, ["name": .string(name), "items": .array(JsonArray(items))])

         default:
            let name = try name("a route step name")
            try expect(";")
            return node("step", start, ["name": .string(name)])
      }
   }

   private mutating func declaration_block() throws -> Json
   {
      try expect("{")
      let body = JsonArray()

      while !accept("}")
      {
         body.append(.object(try declaration()))
      }

      return .array(body)
   }

   /// A choice made when the game is built: "when [not] game(a, b)" or "when [not] glitch("id")", and what it holds.
   mutating func when(_ start: ScriptToken, _ block: (inout ScriptParser) throws -> Json) throws -> ScriptNode
   {
      try expect("when")
      let is_negated = accept("not")
      var games: [String] = []
      var glitch = Json.null

      if is_at("glitch") && ahead(1).text == "("
      {
         take()
         try expect("(")

         guard next.kind == .text, !next.text.isEmpty else
         {
            throw error("glitch(...) names a glitch id as a string")
         }

         glitch = .string(take().text)
      }
      else
      {
         try expect("game")
         try expect("(")
         games = try list { try $0.name("a game name") }
      }

      try expect(")")
      let body = try block(&self)
      let other = accept("else") ? try block(&self) : .null
      return node("when", start, ["negate": .bool(is_negated), "games": .strings(games), "glitch": glitch, "body": body,
                                  "other": other])
   }

   private mutating func lifetime() throws -> String
   {
      guard language.lifetimes.contains(next.text) else
      {
         throw error("expected a lifetime: permanent, daily, area or map")
      }

      return take().text
   }

   /// The words of each step of a route in braces.
   mutating func route_steps() throws -> Json
   {
      try expect("{")
      let steps = JsonArray()

      while !accept("}")
      {
         var words: [String] = []

         while !is_at(";") && !is_at("}")
         {
            let token = take()

            guard token.kind != .end else
            {
               throw error("expected ';' before the end of the file", token)
            }

            words.append(token.text)
         }

         _ = accept(";")

         if !words.isEmpty
         {
            steps.append(.strings(words))
         }
      }

      return .array(steps)
   }

   // -- operands -----------------------------------------------------------------------------------------------------

   /// Takes "word(name)".
   mutating func reference(_ word: String, _ what: String) throws -> String
   {
      try expect(word)
      try expect("(")
      let name = try name(what)
      try expect(")")
      return name
   }

   mutating func variable_name() throws -> String { try reference("var", "a variable name") }
   mutating func flag_name() throws -> String { try reference("flag", "a flag name") }

   /// Takes "-> var(name)".
   mutating func result() throws -> Json
   {
      try expect("->")
      return .string(try variable_name())
   }

   /// Takes "-> var(name)", if it comes next.
   mutating func optional_result() throws -> Json { is_at("->") ? try result() : .null }

   /// Takes "-> var(name)", whose lack is an error at a statement's start.
   mutating func result(_ statement: String, _ start: ScriptToken) throws -> Json
   {
      guard is_at("->") else
      {
         throw error("\(statement) needs -> var(v)", start)
      }

      return try result()
   }

   /// A value: a number, a constant, a variable, a query or a reference.
   mutating func operand() throws -> ScriptNode
   {
      let start = next

      switch start.kind
      {
         case .number:
            return node("num", start, ["value": .int(try number())])

         case .reference:
            return node("ref", start, ["ref": .string(take().text)])

         default:
            break
      }

      if let found = try called_operand(start)
      {
         return found
      }

      if let takes_object = language.queries[start.text]
      {
         take()
         var object = Json.null

         if takes_object.is_truthy
         {
            try expect("(")
            object = .object(try object_operand())
            try expect(")")
         }

         return node("query", start, ["query": .string(start.text), "obj": object])
      }

      if let value = ["yes": 1, "true": 1, "no": 0, "false": 0][start.text]
      {
         take()
         return node("num", start, ["value": .int(value)])
      }

      guard start.kind == .name, !language.keywords.contains(start.text) else
      {
         throw error("expected a value (number, constant, var(...), yes / no), found " +
                     JsonText.repr(.string(start.text)))
      }

      return node("constname", start, ["name": .string(take().text)])
   }

   /// An operand that names something in parentheses.
   private mutating func called_operand(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard ahead(1).text == "(" else
      {
         return nil
      }

      if is_at("var")
      {
         return node("varop", start, ["name": .string(try variable_name())])
      }

      if is_at("map")
      {
         return node("mapref", start, ["name": .string(try reference("map", "a map name"))])
      }

      if ScriptLanguage.LEVELS.contains(start.text)
      {
         let name = try reference(start.text, "a \(start.text) name")
         return node("levelref", start, ["level": .string(start.text), "name": .string(name)])
      }

      if is_at("script")
      {
         return node("scriptref", start, ["name": .string(try reference("script", "a script name"))])
      }

      return nil
   }

   /// Some operands, one after another.
   mutating func operands(_ count: Int) throws -> [Json]
   {
      return try (0..<count).map { _ in .object(try operand()) }
   }

   /// A map object: self, player, another word for one, or a value.
   mutating func object_operand() throws -> ScriptNode
   {
      let start = next
      let own = ["self": "kObjectSelf", "player": "kObjectPlayer"]
      var value = is_at_name(own.keys) ? own[start.text].map(language.machine.constant) : nil

      if value == nil, start.kind == .name, ahead(1).text != "("
      {
         value = language.object_words[start.text]
      }

      guard let value else
      {
         return try operand()
      }

      take()
      return node("num", start, ["value": .int(value), "obj": .string(start.text)])
   }

   /// Whether a text starts at a token.
   func is_text(ahead distance: Int = 0) -> Bool
   {
      let token = ahead(distance)
      return token.kind == .text || token.kind == .reference && token.text.hasPrefix("text:") ||
             token.text == "buffer" && ahead(distance + 1).text == "("
   }

   /// A text: quoted, a text asset or one of the game's buffers.
   mutating func text() throws -> ScriptNode
   {
      let start = next

      guard is_text() else
      {
         throw error("expected a text: \"...\", text:key or buffer(N)")
      }

      take()

      switch start.kind
      {
         case .text:
            return node("inline", start, ["text": .string(start.text)])

         case .reference:
            return node("textkey", start, ["ref": .string(start.text)])

         default:
            try expect("(")
            let index = try number()
            try expect(")")
            return node("textbuffer", start, ["index": .int(index)])
      }
   }

   /// Takes "self(A)".
   mutating func self_switch() throws -> String
   {
      try expect("self")
      try expect("(")
      let token = next
      let letter = try name("a self switch letter (A-D)")

      guard ScriptLanguage.SELF_SWITCHES.contains(letter) else
      {
         throw error("self switches are A, B, C and D, not \(JsonText.repr(.string(letter)))", token)
      }

      try expect(")")
      return letter
   }

   // -- conditions ---------------------------------------------------------------------------------------------------

   mutating func condition() throws -> ScriptNode
   {
      return try chain("||", "or") { parser in try parser.chain("&&", "and") { try $0.single_condition() } }
   }

   /// Conditions joined by a symbol, from left to right.
   private mutating func chain(_ symbol: String, _ kind: String,
                               _ part: (inout ScriptParser) throws -> ScriptNode) throws -> ScriptNode
   {
      var left = try part(&self)

      while is_at(symbol)
      {
         let token = take()
         left = node(kind, token, ["a": .object(left), "b": .object(try part(&self))])
      }

      return left
   }

   private mutating func single_condition() throws -> ScriptNode
   {
      let start = next

      if accept("!")
      {
         return node("not", start, ["a": .object(try single_condition())])
      }

      if accept("(")
      {
         let inner = try condition()
         try expect(")")
         return inner
      }

      if is_at("flag")
      {
         return node("flagc", start, ["name": .string(try flag_name())])
      }

      if is_at("self") && ahead(1).text == "("
      {
         return node("selfc", start, ["letter": .string(try self_switch())])
      }

      let left = try operand()
      let compare = next

      guard language.compares.contains(compare.text) else
      {
         throw error("expected a comparison (== != < <= > >=)")
      }

      take()
      return node("cmp", compare, ["op": .string(compare.text), "a": .object(left), "b": .object(try operand())])
   }
}
