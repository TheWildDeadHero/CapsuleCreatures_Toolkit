/// Statements about what a game is made of: the bag, the boxes, the party, encounters, battles, the dex. Most of their
/// first words are no keywords, so they only count where what follows fits.
extension ScriptParser
{
   private static let ITEM_STATEMENTS: [String: (is_counted: Bool, needs_result: Bool)] =
      ["give_item": (true, false), "take_item": (true, false), "count_item": (false, true), "item_room": (true, true),
       "item_pocket": (false, true), "item_pc": (true, true)]
   private static let BOX_MOVES: Set = ["deposit_box", "withdraw_box"]
   private static let BOX_QUERIES: Set = ["count_boxed", "open_boxes"]
   private static let FIELD_QUERIES: Set = ["open_bag", "time_of_day"]
   private static let ROLE_GET_TAIL = 1
   private static let ROLE_SET_TAIL = 2
   private static let CAMERA_SHAKE_OPERANDS = 4
   private static let PICTURE_OPERANDS = 3

   /// Where the end of a statement with one named operand stands.
   private static let OPERAND_END_AHEAD = 2

   /// Tokens of "var(name)".
   private static let VARIABLE_TOKENS = 4

   private static let NURSERY_OPERAND: Set = ["deposit", "withdraw", "levels", "fee", "name"]
   private static let NURSERY_WAITING: Set = ["pick", "name"]
   private static let CONTACT_METHODS: Set = ["status", "odds", "fee", "call", "ringing", "answer", "ignore"]
   private static let CONTACT_OPERANDS = ["add": 1, "meet": 2, "drop": 1, "species": 1, "calls": 1, "role": 1,
                                          "status": 1, "odds": 1, "fee": 1, "call": 1]
   private static let COMBINE_CHOOSING: Set = ["run", "fee", "option"]
   private static let PARTY_ANSWERS: Set = ["count", "find", "give", "give egg", "lead", "count alive", "has type",
                                            "find species"]
   private static let DEX_OPERANDS = ["param": 2, "area": 2, "number": 2, "tier": 3, "shown": 2]

   mutating func game_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      return try item_statement(start) ?? scene_statement(start) ?? world_statement(start) ??
             creature_statement(start) ?? named_statement(start) ?? role_statement(start)
   }

   private func kinds(_ kind: String) -> [String] { language.machine.words(kind) }

   /// Whether a word comes next and one of a kind's words after it.
   private func is_at(_ word: String, _ kind: String) -> Bool { is_at(word) && kinds(kind).contains(ahead(1).text) }

   /// Whether a word comes next and a value that ends the statement, or a number or variable, after it.
   private func is_at_value(_ word: String, ends_with ends: [String] = [";"]) -> Bool
   {
      let value = ahead(1)
      return is_at(word) && (value.kind == .number || value.text == "var" ||
                             value.kind == .name && ends.contains(ahead(ScriptParser.OPERAND_END_AHEAD).text))
   }

   // -- the bag and the boxes ----------------------------------------------------------------------------------------

   private mutating func item_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard start.kind == .name else
      {
         return nil
      }

      let (kind, mark) = (Json.string(start.text), ahead(1).text)

      if mark == "(", let rule = ScriptParser.ITEM_STATEMENTS[start.text]
      {
         take()
         try expect("(")
         let item = try item()
         let count = rule.is_counted && accept(",") ? try operand() : node("num", start, ["value": 1])
         try expect(")")
         let result = rule.needs_result ? try result(start.text, start) : try optional_result()
         return try ended("item_op", start, ["kind": kind, "item": .object(item), "count": .object(count),
                                             "result": result])
      }

      if mark == "(", ScriptParser.BOX_MOVES.contains(start.text)
      {
         take()
         try expect("(")
         let place = try operand()
         try expect(")")
         let result = try optional_result()
         return try ended("box_op", start, ["kind": kind, "at": .object(place), "result": result])
      }

      if mark == "(", start.text == "transform"
      {
         take()
         try expect("(")
         let member = try operand()
         try expect(")")
         let result = try result("transform", start)
         return try ended("transform", start, ["member": .object(member), "name": result])
      }

      if mark == "->", ScriptParser.BOX_QUERIES.contains(start.text)
      {
         take()
         let result = try result()
         return try ended("box_query", start, ["kind": kind, "name": result])
      }

      if mark == "->", ScriptParser.FIELD_QUERIES.contains(start.text)
      {
         take()
         let result = try result()
         return try ended(start.text, start, ["name": result])
      }

      guard start.text == "shop", ahead(1).kind == .text else
      {
         return nil
      }

      take()
      let shop = take().text

      guard accept("money") else
      {
         throw error("shop \"Name\" money var(v); names the variable it is paid from", start)
      }

      let money = try variable_name()
      return try ended("shop", start, ["shop": .string(shop), "name": .string(money)])
   }

   /// An item: its name in quotes, or a value.
   private mutating func item() throws -> ScriptNode
   {
      let start = next
      return start.kind == .text ? node("item_name", start, ["name": .string(take().text)]) : try operand()
   }

   // -- the scene ----------------------------------------------------------------------------------------------------

   private mutating func scene_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("field_effect", "FieldEffectOp")
      {
         take()
         let kind = take().text
         let name = try name("a field effect name")
         let amount = kind == "start" ? Json.object(try operand()) : .null
         let result = kind == "start" ? try optional_result() : try result("field_effect \(kind)", start)
         return try ended("field_effect", start, ["kind": .string(kind), "name": .string(name), "amount": amount,
                                                  "result": result])
      }

      if is_at_value("darkness")
      {
         take()
         let level = try operand()
         let fades = accept("fade")
         return try ended("darkness", start, ["level": .object(level), "fade": .bool(fades)])
      }

      if is_at("map", "MapViewOp")
      {
         take()
         let kind = take().text
         let map = kind == "layout" ? Json.object(try operand()) : .null
         return try ended("map_view", start, ["kind": .string(kind), "n": map])
      }

      if is_at("animation", "AnimationOp")
      {
         take()
         let kind = take().text
         let first = try operand()
         let value = kind == "arg" ? Json.object(try operand()) : .null
         return try ended("animation", start, ["kind": .string(kind), "first": .object(first), "value": value])
      }

      if is_at("camera", "CameraOp")
      {
         take()
         var kind = take().text
         let shake = kind == "shake" ? try operands(ScriptParser.CAMERA_SHAKE_OPERANDS) : []

         if !shake.isEmpty && accept("silent")
         {
            kind = "shake silent"
         }

         return try ended("camera", start, ["kind": .string(kind), "shake": .array(JsonArray(shake))])
      }

      return nil
   }

   // -- the world ----------------------------------------------------------------------------------------------------

   private mutating func world_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("clock", "ClockOp")
      {
         take()
         let kind = take().text
         let hours = kind == "wait" ? Json.object(try operand()) : .null
         let has_result = kind != "reset" && (kind != "events" || is_at("->"))
         let result = has_result ? try result() : .null
         return try ended("clock", start, ["kind": .string(kind), "hours": hours, "result": result])
      }

      if is_at("dex"), language.dex_kinds.contains(where: { $0.split(separator: " ").first == ahead(1).text[...] })
      {
         return try dex(start)
      }

      if is_at("save") && ahead(1).text == "->"
      {
         take()
         let result = try result()
         return try ended("save", start, ["result": result])
      }

      if is_at("boxes"), language.boxes_kinds.contains(where: { $0.split(separator: " ").first == ahead(1).text[...] })
      {
         take()
         var (kind, move) = (take().text, Json.null)

         if kind == "find"
         {
            try expect("move")
            (kind, move) = ("find move", .object(try operand()))
         }

         let result = try result()
         return try ended("boxes", start, ["kind": .string(kind), "result": result, "move": move])
      }

      if let found = try plot(start)
      {
         return found
      }

      if is_at("picture", "PictureOp")
      {
         take()
         let kind = take().text
         let values = kind == "show" ? try operands(ScriptParser.PICTURE_OPERANDS) : []
         return try ended("picture", start, ["kind": .string(kind), "show": .array(JsonArray(values))])
      }

      if is_at_value("screen")
      {
         take()
         let screen = try operand()
         return try ended("screen", start, ["screen": .object(screen)])
      }

      return try travel(start)
   }

   private mutating func plot(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard is_at("plot") else
      {
         return nil
      }

      if ahead(1).text == "at"
      {
         take()
         take()
         let object = try object_operand()
         let result = try result()
         return try ended("plot", start, ["kind": "at", "plot": .object(object), "crop": nil, "result": result])
      }

      let kind_ahead = 1 + (ahead(1).text == "var" ? ScriptParser.VARIABLE_TOKENS : 1)
      let kind = ahead(kind_ahead).text

      guard kind != "at", language.plot_kinds.contains(kind) else
      {
         return nil
      }

      take()
      let plot = try operand()
      take()
      let crop = kind == "plant" ? Json.object(try operand()) : .null
      let result = language.plot_answers.contains(kind) ? try result() : .null
      return try ended("plot", start, ["kind": .string(kind), "plot": .object(plot), "crop": crop, "result": result])
   }

   /// Flight points, the escape point and the field's actions.
   private mutating func travel(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("flight", "FlightOp")
      {
         take()
         let kind = take().text

         if kind == "menu"
         {
            let result = try result("flight menu", start)
            return try ended("flight", start, ["kind": .string(kind), "point": nil,
                                               "transition": .string(ScriptLanguage.DEFAULT_TRANSITION),
                                               "result": result])
         }

         let point = try name("a flight point name")
         let transition = kind == "visit" ? transition() : .string(ScriptLanguage.DEFAULT_TRANSITION)
         return try ended("flight", start, ["kind": .string(kind), "point": .string(point), "transition": transition,
                                            "result": nil])
      }

      if is_at("escape"), ([";", "->"] + language.transitions).contains(ahead(1).text)
      {
         take()
         let transition = transition()
         let result = try optional_result()
         return try ended("escape", start, ["transition": transition, "result": result])
      }

      guard is_at("field_action", "FieldActionOp") else
      {
         return nil
      }

      take()
      let kind = take().text
      let name = try name("a field action name")
      let result = try result("field_action \(kind)", start)
      return try ended("field_action", start, ["kind": .string(kind), "name": .string(name), "result": result])
   }

   // -- creatures ----------------------------------------------------------------------------------------------------

   private mutating func creature_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("encounter", "EncounterOp")
      {
         return try encounter(start)
      }

      if is_at("party"), language.party_kinds.contains(where: { $0.split(separator: " ").first == ahead(1).text[...] })
      {
         return try party(start)
      }

      if is_at_value("member", ends_with: language.member_fields)
      {
         take()
         let slot = try operand()
         let field = take()

         guard language.member_fields.contains(field.text) else
         {
            throw error("member reads \(language.member_fields.joined(separator: ", ")), found " +
                        JsonText.repr(.string(field.text)), field)
         }

         let data = field.text == "data" ? Json.object(try operand()) : .null
         let result = try result()
         return try ended("member", start, ["slot": .object(slot), "field": .string(field.text), "result": result,
                                            "data": data])
      }

      return is_at("battle") ? try battle(start) : nil
   }

   private mutating func battle(_ start: ScriptToken) throws -> ScriptNode?
   {
      var kind = ahead(1).text
      let is_query = kind == "rematch" && ["due", "ready"].contains(ahead(2).text)

      if is_query || kind == "prepare" || kind == "outcome"
      {
         take()
         take()

         if is_query
         {
            kind += " " + take().text
         }

         var values: [Json] = []
         var flags = 0
         var result = Json.null

         if kind == "prepare"
         {
            values = try operands(2)

            if accept("item")
            {
               values.append(.object(try operand()))
            }

            if accept("event")
            {
               flags |= language.machine.constant("kPrepareEvent")
            }
         }
         else
         {
            result = try self.result()
         }

         return try ended("battle_setup", start, ["kind": .string(kind), "args": .array(JsonArray(values)),
                                                  "result": result, "flags": .int(flags)])
      }

      guard kinds("BattleKind").contains(kind) else
      {
         return nil
      }

      take()
      take()
      var values = kind == "unowned" ? try operands(2) : kind == "scripted" ? try operands(1) : []

      if kind == "unowned" && !is_at("->") && !is_at(";")
      {
         values.append(.object(try operand()))
      }

      let result = try optional_result()
      return try ended("battle", start, ["kind": .string(kind), "args": .array(JsonArray(values)), "result": result])
   }

   private mutating func party(_ start: ScriptToken) throws -> ScriptNode
   {
      take()
      var kind = take().text

      if kind == "count" && accept("alive")
      {
         kind = "count alive"
      }
      else if kind == "has"
      {
         try expect("type")
         kind = "has type"
      }
      else if !language.party_kinds.contains(kind)
      {
         throw error("party takes \(language.party_kinds.joined(separator: ", ")), found " +
                     JsonText.repr(.string(kind)), start)
      }

      var (move, species, result, given, level, item) = (Json.null, Json.null, Json.null, Json.null, Json.null, Json.null)
      let leaves_eggs = kind == "count" && accept("hatched")

      switch kind
      {
         case "count alive":
            given = accept("except") ? .object(try operand()) : .null

         case "has type":
            given = .object(try operand())

         case "find":
            if accept("species")
            {
               kind = "find species"
               given = .object(try operand())
            }
            else
            {
               try expect("move")
               move = .object(try operand())
            }

         case "give":
            if accept("egg")
            {
               kind = "give egg"
            }

            given = .object(try operand())

            if kind == "give"
            {
               level = .object(try operand())
               item = accept("item") ? .object(try operand()) : .null
            }

         case "forget":
            given = .object(try operand())
            move = .object(try operand())

         default:
            break
      }

      if ScriptParser.PARTY_ANSWERS.contains(kind)
      {
         result = try self.result()

         if kind == "find" && accept("species")
         {
            species = .string(try variable_name())
         }
      }

      return try ended("party", start, ["kind": .string(kind), "hatched": .bool(leaves_eggs), "move": move,
                                        "result": result, "species": species, "given": given, "level": level,
                                        "item": item])
   }

   private mutating func encounter(_ start: ScriptToken) throws -> ScriptNode
   {
      take()
      let kind = take().text
      let statement = node("encounter", start, ["kind": .string(kind)])

      switch kind
      {
         case "set":
            try encounter_side(statement)

         case "select":
            let side = next

            if let value = language.encounter_sides.first(where: { $0.word == side.text && side.text != "current" })?.value
            {
               take()
               statement["side"] = .object(node("num", side, ["value": .int(value)]))
            }
            else
            {
               statement["side"] = .object(try operand())
            }

         case "get":
            let field = try word(language.encounter_fields)
            statement["field"] = .string(field)
            statement["result"] = try result("encounter get \(field)", start)

         case "text":
            statement["which"] = .string(try word(language.encounter_texts.map(\.word)))
            statement["flags"] = .int(message_flags())

         case "next":
            statement["result"] = try optional_result()

         default:
            break
      }

      try expect(";")
      return statement
   }

   /// Reads what an "encounter set" puts on a side.
   private mutating func encounter_side(_ statement: ScriptNode) throws
   {
      statement["side"] = .string(try word(language.encounter_sides.map(\.word)))
      statement["party"] = .object(try operand())
      statement["obj"] = .object(try object_operand())
      let texts = JsonObject()
      let bits = language.encounter_bits.map(\.word)
      let text_words = language.encounter_texts.map(\.word)
      var chosen: Set<String> = []

      for (key, value) in [("beaten", Json.null), ("texts", .object(texts)), ("after", nil), ("then", nil), ("mode", 0)]
      {
         statement[key] = value
      }

      while !is_at(";")
      {
         let part = next

         if accept("beaten")
         {
            statement["beaten"] = .string(try flag_name())
         }
         else if text_words.contains(part.text)
         {
            take()
            texts[part.text] = .object(try text())
         }
         else if accept("after")
         {
            statement["after"] = .string(try name("a script name"))
         }
         else if accept("then")
         {
            statement["then"] = .string(try name("a script name"))
         }
         else if accept("mode")
         {
            statement["mode"] = .int(try number())
         }
         else if bits.contains(part.text)
         {
            chosen.insert(take().text)
         }
         else
         {
            let words = ["beaten"] + text_words + ["after", "then", "mode"] + bits
            throw error("encounter set: expected \(words.joined(separator: ", ")), found " +
                        JsonText.repr(.string(part.text)), part)
         }
      }

      statement["bits"] = .strings(chosen.sorted())
   }

   // -- the dex ------------------------------------------------------------------------------------------------------

   private mutating func dex(_ start: ScriptToken) throws -> ScriptNode
   {
      take()
      let first = take().text
      var kind = first
      var species = Json.null
      var values = Json.null
      var is_regional = false

      switch first
      {
         case let first where ScriptParser.DEX_OPERANDS[first] != nil:
            values = .array(JsonArray(try (0..<(ScriptParser.DEX_OPERANDS[first] ?? 0)).map { _ in try dex_operand() }))

         case "held":
            kind += " " + (try dex_part(first, ["item", "chance"], separator: " or "))
            values = [try dex_operand(), .object(try operand())]

         case "in":
            kind += " " + (try dex_part(first, ["world", "region", "subregion"], separator: ", "))
            values = [try dex_operand(), .object(try operand())]

         case "research":
            kind += " " + (try dex_part(first, ["points", "level"], separator: " or "))
            values = [try dex_operand()]

         case "raise":
            let (entry, parameter) = (try dex_operand(), try dex_operand())
            let has_amount = !is_at("->") && !is_at(";")
            let amount = has_amount ? try operand() : node("num", start, ["value": 1])
            let result = try optional_result()
            return try ended("dex", start, ["kind": "raise", "regional": false, "species": nil, "result": result,
                                            "operands": [entry, parameter, .object(amount)]])

         case "enable":
            try expect("national")
            return try ended("dex", start, ["kind": "enable national", "regional": false, "species": nil,
                                            "result": nil])

         case "seen", "caught", "complete":
            if first != "complete" && accept("species")
            {
               kind += " species"
               species = .object(try operand())
            }
            else
            {
               is_regional = accept("regional")
            }

         default:
            break
      }

      guard language.dex_kinds.contains(kind) else
      {
         throw error("dex: unknown kind \(JsonText.repr(.string(kind)))")
      }

      let result = try result()
      return try ended("dex", start, ["kind": .string(kind), "regional": .bool(is_regional), "species": species,
                                      "result": result, "operands": values])
   }

   /// Takes the second word of a dex statement.
   private mutating func dex_part(_ first: String, _ allowed: [String], separator: String) throws -> String
   {
      let part = take().text

      guard allowed.contains(part) else
      {
         throw error("dex \(first): \(allowed.joined(separator: separator)), got \(JsonText.repr(.string(part)))")
      }

      return part
   }

   /// A name of the bestiary in quotes, or a value.
   private mutating func dex_operand() throws -> Json
   {
      let start = next
      return .object(start.kind == .text ? node("bestiary_name", start, ["name": .string(take().text)])
                                         : try operand())
   }

   // -- what a battle manifest names -----------------------------------------------------------------------------------

   private mutating func named_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if is_at("nursery", "NurseryOp")
      {
         take()
         let kind = take().text
         let value = ScriptParser.NURSERY_OPERAND.contains(kind) ? Json.object(try operand()) : .null
         let is_named = !ScriptParser.NURSERY_WAITING.contains(kind) && accept("in")
         let nursery = is_named ? Json.string(try name("a nursery name")) : .null
         let money = kind == "withdraw" && accept("pay") ? Json.string(try variable_name()) : .null
         let result = try result("nursery \(kind)", start)
         return try ended("nursery", start, ["kind": .string(kind), "arg": value, "where": nursery, "money": money,
                                             "result": result])
      }

      if is_at("contact", "ContactOp")
      {
         return try contact(start)
      }

      return is_at("combine", "CombineOp") ? try combine(start) : nil
   }

   private mutating func contact(_ start: ScriptToken) throws -> ScriptNode
   {
      take()
      let kind = take().text
      let name = try name(ScriptParser.CONTACT_METHODS.contains(kind) ? "a call method name" : "a contact list name")
      let values = try operands(ScriptParser.CONTACT_OPERANDS[kind] ?? 0)
      let (role, role_name) = kind == "role" ? try role() : (.null, .null)
      let money = kind == "call" && accept("pay") ? Json.string(try variable_name()) : .null
      let result = try result("contact \(kind)", start)
      return try ended("contact", start, ["kind": .string(kind), "name": .string(name),
                                          "args": .array(JsonArray(values)), "role": role, "role_name": role_name,
                                          "money": money, "result": result])
   }

   /// A role of a record: its number, or its name.
   private mutating func role() throws -> (number: Json, name: Json)
   {
      return next.kind == .number ? (.int(try number()), .null) : (.null, .string(try name("a role name or ID")))
   }

   private mutating func combine(_ start: ScriptToken) throws -> ScriptNode
   {
      take()
      let kind = take().text
      let name = try name("a combination method name")
      var members: [Json] = []
      var chosen = Json.null

      if kind != "open"
      {
         try expect("(")
         members = try list { Json.object(try $0.combine_input()) }
         try expect(")")

         if ScriptParser.COMBINE_CHOOSING.contains(kind) && accept("at")
         {
            chosen = .object(try operand())
         }
         else if kind == "option"
         {
            throw error("combine option needs at <n> (which of its results, from 1)", start)
         }
      }

      let result = try result("combine \(kind)", start)
      return try ended("combine", start, ["kind": .string(kind), "name": .string(name),
                                          "members": .array(JsonArray(members)), "chosen": chosen, "result": result])
   }

   /// What goes into a combination: a party member, a storage slot or an item.
   private mutating func combine_input() throws -> ScriptNode
   {
      // Without a value after it, "box" is a constant's name.
      if is_at("box"), ![",", ")"].contains(ahead(1).text)
      {
         let start = take()
         return node("box_slot", start, ["slot": .object(try operand())])
      }

      return try item()
   }

   // -- records ------------------------------------------------------------------------------------------------------

   private mutating func role_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      if accept("vehicle")
      {
         let (number, name) = next.kind == .number ? (Json.int(try number()), Json.null)
                                                   : (.null, .string(try name("a vehicle class name or number")))
         return try ended("vehicle", start, ["name": name, "index": number])
      }

      guard is_at_name(["role_get", "role_set"]) else
      {
         return nil
      }

      let reads = take().text == "role_get"
      try expect("(")
      let slot = try operand()
      try expect(",")
      let (role, role_name) = try role()
      let values = accept(",") ? try list { Json.object(try $0.operand()) } : []
      try expect(")")
      let most = reads ? ScriptParser.ROLE_GET_TAIL : ScriptParser.ROLE_SET_TAIL

      guard values.count <= most, reads || !values.isEmpty else
      {
         throw error(reads ? "role_get takes (slot, role, element)" : "role_set takes (slot, role, [element,] value)",
                     start)
      }

      let element = values.count == most ? values[0] : .object(node("num", start, ["value": 0]))

      if reads
      {
         // Some of its bits: the first and how many.
         let bits = accept("bits") ? Json.integers([try number(), try number()]) : .null
         let result = try result()
         return try ended("role_get", start, ["slot": .object(slot), "role": role, "role_name": role_name,
                                              "element": element, "name": result, "bits": bits])
      }

      return try ended("role_set", start, ["slot": .object(slot), "role": role, "role_name": role_name,
                                           "element": element, "value": values[values.count - 1]])
   }
}
