/// Statements that imported event scripts need: locks, doors, weather, props, menus, names and sounds. Their first words
/// are no keywords; before a ":" or "(" they are names.
extension ScriptParser
{
   private static let WORDS = Set(ScriptLanguage.FIELD_STATEMENTS)

   private static let SET_METATILES_OPERANDS = 3
   private static let FLICKER_OPERANDS = 7
   private static let METATILE_OPERANDS = 4
   private static let HIGHEST_BYTE = Int(UInt8.max)

   /// The menu's words that a number follows, with their fields.
   private static let MENU_NUMBERS = [("default", "cursor"), ("columns", "columns"), ("rows", "rows"),
                                      ("delay", "delay"), ("cancel", "cancel")]

   mutating func port_statement(_ start: ScriptToken) throws -> ScriptNode?
   {
      guard start.kind == .name, ScriptParser.WORDS.contains(start.text), ![":", "("].contains(ahead(1).text) else
      {
         return nil
      }

      take()
      let words = language.machine.words

      switch start.text
      {
         case "lock", "release":
            let is_all = accept("all")
            return try ended(start.text, start, ["all": .bool(is_all)])

         case "wait_msg", "wait_state":
            return try ended(start.text, start)

         case "remove":
            let object = try object_operand()
            return try ended("remove", start, ["obj": .object(object)])

         case "visible":
            let object = try object_operand()
            let is_on = try word(["on", "off"]) == "on"
            return try ended("visible", start, ["obj": .object(object), "on": .bool(is_on)])

         case "set_template":
            let object = try object_operand()
            let kind = try word(words("TemplateOp"))
            let values = try operands(kind == "pos" ? 2 : kind == "movement" ? 1 : 0) + [.null, .null]
            return try ended("set_template", start, ["obj": .object(object), "kind": .string(kind), "a": values[0],
                                                     "b": values[1]])

         case "door":
            let kind = try word(words("DoorOp"))
            let cell = kind == "wait" ? [.null, .null] : try operands(2)
            return try ended("door", start, ["kind": .string(kind), "x": cell[0], "y": cell[1]])

         case "weather":
            let kind = try word(words("WeatherOp"))
            let value = kind == "set" ? Json.object(try operand()) : .null
            return try ended("weather", start, ["kind": .string(kind), "value": value])

         case "fade":
            return try fade(start)

         case "set_metatile":
            let values = try operands(ScriptParser.METATILE_OPERANDS)
            return try ended("set_metatile", start, ["x": values[0], "y": values[1], "id": values[2],
                                                     "solid": values[3]])

         case "set_metatiles", "flicker_metatile":
            let values = try operands(start.text == "set_metatiles" ? ScriptParser.SET_METATILES_OPERANDS
                                                                    : ScriptParser.FLICKER_OPERANDS)
            return try ended(start.text, start, ["args": .array(JsonArray(values))])

         case "respawn":
            let value = try operand()
            return try ended("respawn", start, ["value": .object(value)])

         case "prop":
            return try prop(start)

         case "counter":
            return try counter(start)

         case "stat":
            return try stat(start)

         case "name":
            return try name_slot(start)

         case "menu":
            return try menu(start)

         case "order":
            let object = try object_operand()
            let highest = ScriptParser.HIGHEST_BYTE
            let order = accept("reset") ? Json.null : .int(try number(0...highest) { "order: the order must be " +
                                                                                     "0-\(highest) or reset, not \($0)" })
            return try ended("order", start, ["obj": .object(object), "order": order])

         case "override":
            let kind = try word(["clear", "apply"])
            let name = try name("an override set's name")
            return try ended("override", start, ["kind": .string(kind), "set": .string(name)])

         case "set_warp":
            let kind = try word(language.warp_slots)
            let map = try name("a map name")
            let cell = try operands(2)
            return try ended("set_warp", start, ["kind": .string(kind), "map": .string(map), "x": cell[0],
                                                 "y": cell[1]])

         case "sound":
            return try sound(start)

         case "wait_sound":
            let kind = try word(words("SoundWait"))
            return try ended("wait_sound", start, ["kind": .string(kind)])

         default:
            let name = try name("a mart name")
            let kind = next.kind == .number ? try number() : 0
            return try ended("mart_open", start, ["name": .string(name), "kind": .int(kind)])
      }
   }

   /// Takes a number of a range. The message gets the number as it is written.
   private mutating func number(_ range: ClosedRange<Int>, _ message: (String) -> String) throws -> Int
   {
      let token = next
      let value = try number()

      guard range.contains(value) else
      {
         throw error(message(token.text))
      }

      return value
   }

   /// Takes two numbers that place a cell.
   private mutating func cell(_ range: ClosedRange<Int>, _ message: (String) -> String) throws -> Json
   {
      let first = next
      let x = try number()
      let second = next
      let y = try number()

      guard range.contains(x), range.contains(y) else
      {
         throw error(message("\(first.text) \(second.text)"))
      }

      return .integers([x, y])
   }

   private mutating func fade(_ start: ScriptToken) throws -> ScriptNode
   {
      let kind = try word(language.machine.words("FadeOp"))
      var speed = 0
      var swaps = false

      while let part = optional_word(["speed", "swap"])
      {
         if part == "speed"
         {
            speed = try number()
         }
         else
         {
            swaps = true
         }
      }

      return try ended("fade", start, ["kind": .string(kind), "speed": .int(speed), "swap": .bool(swaps)])
   }

   private mutating func sound(_ start: ScriptToken) throws -> ScriptNode
   {
      let kind = try word(language.sounds.map(\.word))
      let most = language.sounds.first { $0.word == kind }?.operands ?? 0
      var values: [Json] = []

      while values.count < most && !is_at(";")
      {
         values.append(.object(try operand()))
      }

      return try ended("sound", start, ["kind": .string(kind), "args": .array(JsonArray(values))])
   }

   private mutating func prop(_ start: ScriptToken) throws -> ScriptNode
   {
      let kind = try word(language.machine.words("PropOp"))
      let highest = ScriptParser.HIGHEST_BYTE
      let number = try number(0...highest) { "prop: its number must be 0-\(highest), not \($0)" }

      if kind == "place"
      {
         let sprite = try asset("prop place: expected a", "sprite")
         let cell = try operands(2)
         let level = try self.number(0...highest) { "prop place: its level must be 0-\(highest), not \($0)" }
         let facing = try word(ScriptLanguage.DIRECTIONS)
         return try ended("prop", start, ["kind": .string(kind), "id": .int(number), "sprite": .string(sprite),
                                          "x": cell[0], "y": cell[1], "elevation": .int(level),
                                          "facing": .string(facing)])
      }

      let facing = kind == "face" ? Json.string(try word(ScriptLanguage.DIRECTIONS)) : .null
      return try ended("prop", start, ["kind": .string(kind), "id": .int(number), "facing": facing])
   }

   /// Takes a reference to an asset of a kind.
   private mutating func asset(_ message: String, _ kind: String) throws -> String
   {
      let token = take()

      guard token.kind == .reference, token.text.hasPrefix("\(kind):") else
      {
         throw error("\(message) \(kind):NAME, found \(shown(token))")
      }

      return token.text
   }

   private mutating func counter(_ start: ScriptToken) throws -> ScriptNode
   {
      let kind = try word(language.machine.words("CounterOp"))
      let box = try name("a counter box's name")
      var place = Json.null

      if kind == "show"
      {
         try expect("at")
         let highest = ScriptParser.HIGHEST_BYTE
         place = try cell(0...highest) { "counter show: cells 0-\(highest), not \($0)" }
      }

      return try ended("counter", start, ["kind": .string(kind), "box": .string(box), "at": place])
   }

   private mutating func stat(_ start: ScriptToken) throws -> ScriptNode
   {
      let reads = accept("get")

      if !reads
      {
         try expect("add")
      }

      // A statistic may have the name of a word of the language.
      let stat = take()

      guard stat.kind == .name else
      {
         throw error("stat \(reads ? "get" : "add"): expected a game statistic's name, found \(shown(stat))")
      }

      if reads
      {
         let result = try result()
         return try ended("stat_get", start, ["stat": .string(stat.text), "result": result])
      }

      let amount = is_at(";") ? Json.null : .object(try operand())
      return try ended("stat", start, ["stat": .string(stat.text), "amount": amount])
   }

   private mutating func name_slot(_ start: ScriptToken) throws -> ScriptNode
   {
      let slot = take()

      guard slot.kind == .reference || slot.kind == .name else
      {
         throw error("name: expected a name placeholder, found \(shown(slot))")
      }

      try expect("=")
      let source = next
      let name = Json.string(slot.text)

      if is_text()
      {
         let text = try text()
         return try ended("name_set", start, ["slot": name, "source": "text", "text": .object(text)])
      }

      if source.kind == .reference && source.text.hasPrefix("list:")
      {
         take()
         let index = try operand()
         return try ended("name_set", start, ["slot": name, "source": "list", "list": .string(source.text),
                                              "index": .object(index)])
      }

      if accept("number")
      {
         let value = try operand()
         return try ended("name_set", start, ["slot": name, "source": "number", "value": .object(value)])
      }

      // A kind may be a word of the language, too.
      let kind = take()

      guard kind.kind == .name else
      {
         throw error("name: expected a name kind, number, text:KEY or list:NAME, found \(shown(kind))")
      }

      let number = try operand()
      let count = accept("count") ? Json.object(try operand()) : .null
      return try ended("name_set", start, ["slot": name, "source": "kind", "kind": .string(kind.text),
                                           "id": .object(number), "count": count])
   }

   // -- menus --------------------------------------------------------------------------------------------------------

   private mutating func menu(_ start: ScriptToken) throws -> ScriptNode
   {
      let style_delay = language.machine.constant("kMenuStyleDelay")
      let anchor_end = language.machine.constant("kMenuAnchorEnd")
      let list = try asset("menu: expected a", "list")
      let menu = node("menu", start, ["cursor": 0, "columns": 1, "rows": 0, "delay": .int(style_delay), "cancel": nil,
                                      "at": nil, "flags": 0, "back": true, "style": nil, "show": nil])

      while !is_at("->")
      {
         try menu_field(menu, longest_delay: style_delay - 1, anchor_end: anchor_end)
      }

      menu["list"] = .string(list)
      menu["name"] = try result()
      try expect(";")

      guard menu.integer("columns") != 0 else
      {
         throw error("menu: columns must be 1 or more")
      }

      guard (menu.integer("flags") ?? 0) & anchor_end == 0 || menu.array("at") != nil else
      {
         throw error("menu: anchor end needs at x y (the bottom-right cell)")
      }

      return menu
   }

   private mutating func menu_field(_ menu: ScriptNode, longest_delay: Int, anchor_end: Int) throws
   {
      let highest = ScriptParser.HIGHEST_BYTE
      let flags = menu.integer("flags") ?? 0
      let start = next

      if accept("at")
      {
         menu["at"] = try cell(0...highest - 1) { "menu: at needs cells 0-\(highest - 1), not \($0)" }
      }
      else if start.kind == .name, let (word, field) = ScriptParser.MENU_NUMBERS.first(where: { $0.0 == start.text })
      {
         take()
         let most = word == "delay" ? longest_delay : highest
         menu[field] = .int(try number(0...most) { "menu: \(word) must be 0-\(most), not \($0)" })
      }
      else if accept("fadewait")
      {
         menu["flags"] = .int(flags | language.machine.constant("kMenuFadeWait"))
      }
      else if accept("wide")
      {
         menu["flags"] = .int(flags | language.machine.constant("kMenuWidthAll"))
      }
      else if accept("noback")
      {
         menu["back"] = false
      }
      else if accept("show")
      {
         menu["show"] = .object(try operand())
      }
      else if accept("anchor")
      {
         try expect("end")
         menu["flags"] = .int(flags | anchor_end)
      }
      else if accept("style")
      {
         menu["style"] = .string(try asset("menu: style needs a", "text_box"))
      }
      else
      {
         throw error("menu: unknown field \(shown(next))")
      }
   }
}
