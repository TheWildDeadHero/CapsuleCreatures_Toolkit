/// The expressions of effect code.
extension EffectCompiler
{
   private static let BINARY = ["+": "Add", "-": "Sub", "*": "Mul", "/": "Div", "%": "Mod", "<<": "Shl", ">>": "Shr",
                                "==": "Eq", "!=": "Ne", "<": "Lt", "<=": "Le", ">": "Gt", ">=": "Ge"]
   private static let CALLS = ["min": "Min", "max": "Max", "clamp": "Clamp", "abs": "Abs", "scale": "MulQ8",
                               "chance": "Chance", "between": "Between", "rand": "Rand"]
   private static let SAME_KIND: Set = ["min", "max", "clamp"]
   private static let ODDS_MOST = 0xFFFF

   /// A number of code; one that is too large counts as the largest.
   static func number(_ value: Json) -> Int?
   {
      if case .big(let digits) = value
      {
         return digits.hasPrefix("-") ? Int.min : Int.max
      }

      return value.integer
   }

   /// The arguments of an operation or a call.
   static func arguments(_ node: JsonObject) -> [Json] { node.array("args")?.items ?? [] }

   /// The kind of an expression's value where it is plain, to look up the names it is compared with.
   func plain_kind(_ value: Json) -> String?
   {
      if EffectCompiler.number(value) != nil
      {
         return "int"
      }

      guard let node = value.object else
      {
         return nil
      }

      if node.has("subject")
      {
         return "battler"
      }

      if let name = node.text("name")
      {
         return locals.find(name)?.kind
      }

      if let reference = node.text("ref")
      {
         let (head, field) = split(reference)
         return field.map { EffectReferences.table(head)[$0]?.kind } ?? EffectReferences.GLOBAL[reference]?.kind
      }

      if let call = node.text("call"), EffectCompiler.SAME_KIND.contains(call),
         let first = EffectCompiler.arguments(node).first
      {
         return plain_kind(first)
      }

      return nil
   }

   /// What a name alone stands for: its kind and its number, which is nil for a local.
   func name_value(_ node: JsonObject, expecting expected: String?) -> (kind: String, number: Int?)
   {
      let name = node.text("name")!

      if let local = locals.find(name)
      {
         return (local.kind, nil)
      }

      if name == EffectLanguage.NONE_WORD
      {
         guard let expected, let none = EffectLanguage.NONE_VALUES[expected] else
         {
            error("none-kind", node, ["kinds": .string(BattleChecks.listed(EffectLanguage.NONE_VALUES.keys))])
            return ("int", 0)
         }

         return (expected, none)
      }

      if let expected, let list = EffectLanguage.VALUE_KINDS[expected]
      {
         return (expected, number(list, name, node, expected, limit: EffectLanguage.MAX_ID16))
      }

      let found = EffectLanguage.VALUE_KINDS.entries.compactMap { kind, list in
         catalog.number(list, name).map { (kind, $0) }
      }

      if found.count == 1
      {
         return found[0]
      }

      if found.isEmpty
      {
         error("unknown-name", node, ["name": .string(name)])
      }
      else
      {
         error("ambiguous-name", node, ["name": .string(name),
                                        "kinds": .string(BattleChecks.listed(found.map(\.0)))])
      }

      return ("int", 0)
   }

   /// Writes the code of an expression, whose value then is on the stack; returns the value's kind.
   @discardableResult
   func value(_ given: Json, expecting expected: String? = nil) -> String
   {
      if let number = EffectCompiler.number(given)
      {
         program.assembler.push(number)
         return "int"
      }

      guard let node = given.object else
      {
         error("syntax", nil, ["text": .string("not an expression: \(JsonText.repr(given))")])
         return "int"
      }

      if let decimal = node.text("dec")
      {
         program.assembler.push(EffectLanguage.decimal_q8(decimal))
         return "int"
      }

      if node.has("name")
      {
         let (kind, number) = name_value(node, expecting: expected)

         if let number
         {
            program.assembler.push(number)
         }
         else
         {
            program.assembler.emit("Load", locals.find(node.text("name")!)!.slot)
         }

         return kind
      }

      if let name = node.text("subject")
      {
         program.assembler.emit("Subj", subject(name, node))
         return "battler"
      }

      if node.has("ref")
      {
         guard let read = resolve(node) else
         {
            program.assembler.push(0)
            return "int"
         }

         emit(read)
         return read.reference.kind
      }

      return node.has("call") ? call(node, expecting: expected) : operation(node)
   }

   private func operation(_ node: JsonObject) -> String
   {
      let word = node.text("op") ?? ""
      let arguments = EffectCompiler.arguments(node)

      switch word
      {
         case "and", "or":
            let (no, end) = (program.assembler.label(), program.assembler.label())
            jump_when_false(.object(node), no)
            program.assembler.push(1)
            program.assembler.emit("Jmp", target: end)
            program.assembler.place(no)
            program.assembler.push(0)
            program.assembler.place(end)
            return "bool"

         case "not", "neg":
            value(arguments[0])
            program.assembler.emit(word == "not" ? "Not" : "Neg")
            return word == "not" ? "bool" : "int"

         default:
            guard let instruction = EffectCompiler.BINARY[word] else
            {
               error("syntax", node, ["text": .string("unknown operator \(JsonText.repr(word))")])
               return "int"
            }

            value(arguments[0], expecting: plain_kind(arguments[1]))
            value(arguments[1], expecting: plain_kind(arguments[0]))
            program.assembler.emit(instruction)
            _ = range(of: .object(node))
            return EffectLanguage.COMPARISONS.contains(word) ? "bool" : "int"
      }
   }

   // -- calls --------------------------------------------------------------------------------------------------------

   /// Refuses an unknown function and a wrong number of arguments.
   func is_call_right(_ node: JsonObject) -> Bool
   {
      let name = node.text("call")!
      let count = EffectCompiler.arguments(node).count

      guard let allowed = EffectLanguage.FUNCTIONS[name] else
      {
         error("unknown-function", node, ["name": .string(name)])
         return false
      }

      guard allowed.contains(count) else
      {
         let (fewest, most) = (allowed.lowerBound, allowed.upperBound)
         error("arity", node, ["name": .string(name), "got": .int(count),
                               "want": .string(fewest == most ? String(fewest) : "\(fewest)-\(most)")])
         return false
      }

      return true
   }

   /// Reports a random number where none may be drawn.
   private func draws(_ node: JsonObject?, _ what: String)
   {
      if context.is_point
      {
         error("pure", node, ["what": .string("\(what) (it draws)")])
      }
      else if context.is_pure
      {
         error("pure-hook", node, ["hook": .string(context.hook), "what": .string("\(what) (it draws)")])
      }

      program.flags |= EffectProgram.RANDOM
   }

   private func call(_ node: JsonObject, expecting expected: String?) -> String
   {
      guard is_call_right(node) else
      {
         program.assembler.push(0)
         return "int"
      }

      let name = node.text("call")!
      let arguments = EffectCompiler.arguments(node)

      if EffectLanguage.RANDOM_FUNCTIONS.contains(name)
      {
         draws(node, "\(name)()")
      }

      switch name
      {
         case "odds":
            odds(node, arguments)
            return "bool"

         case "is_foe", "is_ally":
            let side = EffectReferences.number("side")
            let subjects = arguments.map { battler_subject($0, node) }

            for subject in subjects
            {
               program.assembler.emit("Get", side, subject, 0)
            }

            program.assembler.emit(name == "is_foe" ? "Ne" : "Eq")
            return "bool"

         default:
            break
      }

      var first = "int"

      for (index, argument) in arguments.enumerated()
      {
         let keeps_kind = EffectCompiler.SAME_KIND.contains(name) || name == "pick" && index > 0
         let kind = value(argument, expecting: keeps_kind ? expected : nil)
         first = index == 0 ? kind : first
      }

      guard name != "pick" else
      {
         program.assembler.emit("Pick", arguments.count - 1)
         return "int"
      }

      program.assembler.emit(EffectCompiler.CALLS[name]!)
      _ = range(of: .object(node))
      return name == "chance" ? "bool" : EffectCompiler.SAME_KIND.contains(name) ? first : "int"
   }

   private func odds(_ node: JsonObject, _ arguments: [Json])
   {
      for (which, operand) in zip(["n", "m"], arguments)
      {
         if let range = range(of: operand), range.hi > EffectCompiler.ODDS_MOST
         {
            error("odds-range", operand.object, ["which": .string(which), "hi": .int(range.hi),
                                                 "limit": .int(EffectCompiler.ODDS_MOST)])
         }
      }

      value(arguments[0])
      value(arguments[1])

      for (index, missing) in EffectLanguage.ODDS_DEFAULT_SUBJECTS.enumerated()
      {
         let place = EffectLanguage.ODDS_FIRST_BATTLER + index

         if place < arguments.count
         {
            value(arguments[place], expecting: "battler")
         }
         else
         {
            program.assembler.emit("Subj", subject(missing, node))
         }
      }

      program.assembler.emit("Odds")
      _ = range(of: .object(node))
   }

   /// The number of a battler given by an expression, kept in a local where it is not a word for one.
   private func battler_subject(_ given: Json, _ node: JsonObject) -> Int
   {
      if let name = given.object?.text("subject")
      {
         return subject(name, node)
      }

      if let name = given.object?.text("name"), let local = locals.find(name)
      {
         return EffectAssembler.LOCAL_SUBJECT + local.slot
      }

      value(given)
      let slot = locals.reserve()
      program.assembler.emit("Store", slot)
      return EffectAssembler.LOCAL_SUBJECT + slot
   }

   /// Draws a chance of n in m.
   func chance(_ n: Json, _ m: Json)
   {
      if context.is_point || context.is_pure
      {
         draws(nil, "chance")
      }

      value(n)
      value(m)
      program.assembler.emit("Chance")
      program.flags |= EffectProgram.RANDOM
   }

   // -- conditions ---------------------------------------------------------------------------------------------------

   func jump_when_false(_ given: Json, _ label: Int)
   {
      let arguments = given.object.map(EffectCompiler.arguments) ?? []

      switch given.object?.text("op")
      {
         case "and":
            jump_when_false(arguments[0], label)
            jump_when_false(arguments[1], label)

         case "or":
            let yes = program.assembler.label()
            jump_when_true(arguments[0], yes)
            jump_when_false(arguments[1], label)
            program.assembler.place(yes)

         case "not":
            jump_when_true(arguments[0], label)

         default:
            value(given)
            program.assembler.emit("Jz", target: label)
      }
   }

   private func jump_when_true(_ given: Json, _ label: Int)
   {
      let arguments = given.object.map(EffectCompiler.arguments) ?? []

      switch given.object?.text("op")
      {
         case "or":
            jump_when_true(arguments[0], label)
            jump_when_true(arguments[1], label)

         case "and":
            let no = program.assembler.label()
            jump_when_false(arguments[0], no)
            jump_when_true(arguments[1], label)
            program.assembler.place(no)

         case "not":
            jump_when_false(arguments[0], label)

         default:
            value(given)
            program.assembler.emit("Jnz", target: label)
      }
   }
}
