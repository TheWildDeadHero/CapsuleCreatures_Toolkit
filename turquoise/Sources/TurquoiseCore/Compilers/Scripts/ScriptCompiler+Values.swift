/// Values, conditions and texts.
extension ScriptCompiler
{
   private static let NEGATIONS = ["==": "!=", "!=": "==", "<": ">=", "<=": ">", ">": "<=", ">=": "<"]
   private static let MAX_OBJECT = 63
   private static let SHORT_RANGE = Int(Int16.min)...Int(Int16.max)
   private static let MAX_BUFFER = 0xFFFF_FFFF

   // -- values -------------------------------------------------------------------------------------------------------

   /// A number at a statement's place.
   func number(_ value: Int, at node: ScriptNode) -> ScriptNode
   {
      return ScriptNode([("k", "num"), ("line", node["line"]), ("col", node["col"]), ("value", .int(value))])
   }

   /// An operand of a node; the reader has checked that it is there.
   func operand(_ node: ScriptNode, _ key: String) -> ScriptNode { node.child(key) ?? number(0, at: node) }

   /// An operand's value, or nil when only the running script knows it.
   func value(of node: ScriptNode) -> Int?
   {
      let name = node.text("name") ?? ""

      switch node.text("k")
      {
         case "num":
            let value = node.integer("value") ?? 0

            guard ScriptCompiler.LONG_RANGE.contains(value) else
            {
               error("values must fit 32 bits", node)
               return 0
            }

            return value

         case "constname":
            guard let value = constants[name]?.integer("value") ?? bestiary?.constants[name] else
            {
               error("unknown constant \(JsonText.repr(name))", node)
               return 0
            }

            return value

         case "ref":
            // The key's 32 bits, read as a signed number.
            return Int(Int32(truncatingIfNeeded: key(node.text("ref") ?? "", "reference", node)))

         case "mapref":
            return map_index(name, node)

         case "levelref":
            return level_index(name, node)

         case "scriptref":
            guard scripts.contains(name) else
            {
               error("unknown script \(JsonText.repr(name))", node)
               return 0
            }

            used.insert(ScriptName(.script, name))
            return script_ids[name] ?? 0

         default:
            return nil
      }
   }

   private func map_index(_ name: String, _ node: ScriptNode) -> Int
   {
      guard let world = inputs.world else
      {
         error("map(...) needs the world manifest (its map order)", node)
         return 0
      }

      guard let index = world.maps.firstIndex(of: name) else
      {
         error("unknown map \(JsonText.repr(name))", node)
         return 0
      }

      return index
   }

   private func level_index(_ name: String, _ node: ScriptNode) -> Int
   {
      let kind = node.text("level") ?? ""

      guard let world = inputs.world else
      {
         error("\(kind)(...) needs the world manifest (its worlds tree)", node)
         return 0
      }

      let levels = world.levels[kind] ?? []

      guard let level = levels.first(where: { $0.name == name }) else
      {
         error("unknown \(kind) \(JsonText.repr(name)) (the world's worlds tree names " +
               "\(listed(levels.map(\.name))))", node)
         return 0
      }

      return level.index
   }

   /// Names as messages list them.
   func listed(_ names: [String], none: String = "none") -> String
   {
      return names.isEmpty ? none : names.joined(separator: ", ")
   }

   /// The key of a "kind:NAME" reference.
   func key(_ reference: String, _ where_: String, _ node: ScriptNode) -> Int
   {
      return attempt(node, or: 0) { try SequenceValue.asset(.string(reference), where_) }
   }

   /// The kind of an asset, or nil when the game's assets are not known or lack it.
   func asset_kind(_ key: Int) -> String? { inputs.assets?[UInt32(truncatingIfNeeded: key)] }

   /// Checks a map object's number.
   func check_object(_ object: ScriptNode, _ node: ScriptNode, allows_last: Bool = false)
   {
      guard let value = value(of: object) else
      {
         return
      }

      let word = object.text("obj")

      if word == "last" && !allows_last
      {
         error("last names the object last given a route only in wait_moves", node)
      }

      let first = settings?.object_base ?? 0
      let last = first + ScriptCompiler.MAX_OBJECT

      if word == nil && !(first...last).contains(value)
      {
         error("object \(value) is not a local ID (\(first)-\(last)); use self or player for those", node)
      }
   }

   func variable_id(_ name: String, _ node: ScriptNode) -> Int
   {
      guard variables.contains(name) else
      {
         error("unknown variable \(JsonText.repr(name))", node)
         return 0
      }

      used.insert(ScriptName(.variable, name))
      return variable_ids[name] ?? 0
   }

   func flag_id(_ name: String, _ node: ScriptNode) -> Int
   {
      guard flags.contains(name) else
      {
         error("unknown flag \(JsonText.repr(name))", node)
         return 0
      }

      used.insert(ScriptName(.flag, name))
      return flag_ids[name] ?? 0
   }

   /// A script's number, noted as used and among the ones a flow reaches.
   func script_id(_ name: String, _ node: ScriptNode, _ note: (String) -> Void) -> Int
   {
      guard scripts.contains(name) else
      {
         error("unknown script \(JsonText.repr(name))", node)
         return 0
      }

      used.insert(ScriptName(.script, name))
      note(name)
      return script_ids[name] ?? 0
   }

   /// Writes the variable a field of a node names, or that there is none.
   func write_variable(_ code: ScriptCode, _ node: ScriptNode, _ key: String = "result")
   {
      code.word(node.text(key).map { variable_id($0, node) } ?? machine.constant("kNoVar"))
   }

   func write_operand(_ code: ScriptCode, _ node: ScriptNode)
   {
      if node.text("k") == "query"
      {
         write_query(code, node)
         return
      }

      guard let value = value(of: node) else
      {
         code.byte(machine.constant("kOpVar"))
         code.word(variable_id(node.text("name") ?? "", node))
         return
      }

      // The smallest form that holds it.
      if (0...ScriptCompiler.MAX_BYTE).contains(value)
      {
         code.byte(machine.constant("kOpConst8"))
         code.byte(value)
      }
      else if ScriptCompiler.SHORT_RANGE.contains(value)
      {
         code.byte(machine.constant("kOpConst16"))
         code.word(value)
      }
      else
      {
         code.byte(machine.constant("kOpConst32"))
         code.long(value)
      }
   }

   private func write_query(_ code: ScriptCode, _ node: ScriptNode)
   {
      code.byte(machine.constant("kOpQuery"))
      code.byte(index(node, "query", "Query"))

      guard let object = node.child("obj") else
      {
         code.byte(0)
         return
      }

      var number = value(of: object)

      if number == nil
      {
         error("a query names its object with self, player or a constant local ID", node)
         number = 0
      }
      else
      {
         check_object(object, node)
      }

      code.byte(number ?? 0)
   }

   /// Writes the operands of fields that may be missing.
   func write_operands(_ code: ScriptCode, _ node: ScriptNode, _ keys: String...)
   {
      keys.compactMap(node.child).forEach { write_operand(code, $0) }
   }

   /// The number of a node's word in a kind of the machine.
   func index(_ node: ScriptNode, _ key: String, _ kind: String) -> Int
   {
      return machine.words(kind).firstIndex(of: node.text(key) ?? "") ?? 0
   }

   // -- ranges -------------------------------------------------------------------------------------------------------

   private func range(of name: String) -> ClosedRange<Int>?
   {
      return variables[name].map { variable in
         let lowest = variable.integer("lo") ?? 0
         return lowest...max(lowest, variable.integer("hi") ?? 0)
      }
   }

   /// Checks that a variable holds all a statement may store.
   func check_span(_ node: ScriptNode, _ key: String, _ span: ClosedRange<Int>, _ what: String)
   {
      let name = node.text(key) ?? ""

      if let range = range(of: name), !(range.contains(span.lowerBound) && range.contains(span.upperBound))
      {
         error("\(what) stores \(span.lowerBound)..\(span.upperBound), outside \(name)'s range " +
               "\(range.lowerBound)..\(range.upperBound)", node)
      }
   }

   func check_range(_ name: String, _ node: ScriptNode, _ value: Int?)
   {
      if let range = range(of: name), let value, !range.contains(value)
      {
         error("\(value) is outside \(name)'s range \(range.lowerBound)..\(range.upperBound)", node)
      }
   }

   // -- texts --------------------------------------------------------------------------------------------------------

   func write_text(_ code: ScriptCode, _ node: ScriptNode)
   {
      switch node.text("k")
      {
         case "textbuffer":
            let index = node.integer("index") ?? 0

            if !(0...ScriptCompiler.MAX_BUFFER).contains(index)
            {
               error("buffer(\(index)) is past a text buffer's index", node)
            }

            code.byte(machine.constant("kTextBuffer"))
            code.long(index)

         case "inline":
            code.byte(machine.constant("kTextInline"))
            code.long(place(of: codes(of: node)))

         default:
            let reference = node.text("ref") ?? ""
            let key = key(reference, "text", node)

            if inputs.assets != nil && asset_kind(key) != "text"
            {
               error("\(reference) is not a text asset of the game", node)
            }

            code.byte(machine.constant("kTextAsset"))
            code.long(key)
      }
   }

   private func codes(of node: ScriptNode) -> [Int]
   {
      do
      {
         return try placeholders?.field?.encode(node["text"], "text") ?? inputs.page.encode(node["text"], "text", nil)
      }
      catch
      {
         self.error(words(for: error).replacing("text: ", with: ""), node)
         return [TextFormat.END]
      }
   }

   /// The place of a name shown to the player.
   func place(ofLabel label: String, _ where_: String) -> Int
   {
      let codes = attempt_label(where_) { try inputs.page.encode(.string(label), "label", nil) }
      return place(of: codes)
   }

   private func attempt_label(_ where_: String, _ work: () throws -> [Int]) -> [Int]
   {
      do
      {
         return try work()
      }
      catch
      {
         self.error("\(where_): \(words(for: error))")
         return [TextFormat.END]
      }
   }

   // -- conditions ---------------------------------------------------------------------------------------------------

   /// What a condition reads that changes without a flag or variable.
   func dynamic_parts(of condition: ScriptNode) -> Set<String>
   {
      switch condition.text("k")
      {
         case "and", "or", "not", "cmp":
            return ["a", "b"].compactMap(condition.child).reduce(into: []) { $0.formUnion(dynamic_parts(of: $1)) }

         case "selfc":
            return ["self switches"]

         case "query":
            return [condition.text("query") ?? ""]

         default:
            return []
      }
   }

   /// The flags and variables a condition reads.
   func dependencies(of condition: ScriptNode) -> Set<ScriptName>
   {
      let name = condition.text("name") ?? ""

      switch condition.text("k")
      {
         case "and", "or", "not", "cmp":
            return ["a", "b"].compactMap(condition.child).reduce(into: []) { $0.formUnion(dependencies(of: $1)) }

         case "flagc":
            return [ScriptName(.flag, name)]

         case "varop":
            return [ScriptName(.variable, name)]

         default:
            return []
      }
   }

   /// Writes a jump taken when a condition holds, or when it does not.
   func jump(_ code: ScriptCode, _ condition: ScriptNode, _ label: String, when holds: Bool)
   {
      let kind = condition.text("k") ?? ""

      switch kind
      {
         case "not":
            jump(code, operand(condition, "a"), label, when: !holds)

         case "and", "or":
            // "a && b" holds when both do, "a || b" when either does: one of the two needs a way around the second.
            let needs_both = holds == (kind == "and")
            let around = needs_both ? code.new_label() : label
            jump(code, operand(condition, "a"), around, when: needs_both ? !holds : holds)
            jump(code, operand(condition, "b"), label, when: holds)

            if needs_both
            {
               code.place(around)
            }

         case "flagc":
            code.operation(holds ? "IfFlagSet" : "IfFlagClear")
            code.word(flag_id(condition.text("name") ?? "", condition))
            code.target(label, condition)

         case "selfc":
            code.operation(holds ? "IfSelfSet" : "IfSelfClear")
            code.byte(self_switch(condition))
            code.target(label, condition)
            uses_self_switches = true

         default:
            compare(code, condition, label, when: holds)
      }
   }

   private func compare(_ code: ScriptCode, _ condition: ScriptNode, _ label: String, when holds: Bool)
   {
      let written = condition.text("op") ?? ""
      let compare = holds ? written : ScriptCompiler.NEGATIONS[written] ?? written
      let (left, right) = (operand(condition, "a"), operand(condition, "b"))
      let (a, b) = (value(of: left), value(of: right))

      // Two constants are compared now.
      if let a, let b
      {
         let is_true = ["==": a == b, "!=": a != b, "<": a < b, "<=": a <= b, ">": a > b, ">=": a >= b][compare]

         if is_true == true
         {
            code.operation("Goto")
            code.target(label, condition)
         }

         return
      }

      code.operation("IfCompare")
      code.byte(language.compares.firstIndex(of: compare) ?? 0)
      write_operand(code, left)
      write_operand(code, right)
      code.target(label, condition)
   }

   /// The number of an object's switch, A to D.
   func self_switch(_ node: ScriptNode) -> Int
   {
      return ScriptLanguage.SELF_SWITCHES.sorted().firstIndex(of: node.text("letter") ?? "") ?? 0
   }
}
