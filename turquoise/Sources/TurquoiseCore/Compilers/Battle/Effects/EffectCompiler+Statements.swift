/// The statements of effect code.
extension EffectCompiler
{
   /// The places a loop over battlers takes: the battler and those that are left.
   private static let LOOP_PLACES = 2

   /// Compiles a block; true when nothing after it can run.
   @discardableResult
   func body(_ statements: [JsonObject]) -> Bool
   {
      let mark = locals.open()
      var has_ended = false
      var is_reported = false

      for statement in statements where statement.text("stmt") != "comment"
      {
         if has_ended, !is_reported
         {
            warn("unreachable", statement)
            is_reported = true
         }

         statement_node = statement

         if self.statement(statement)
         {
            has_ended = true
         }
      }

      locals.close(mark)
      return has_ended
   }

   private func body(_ node: JsonObject, _ key: String) -> Bool { body(node.objects(key)) }

   /// Adds a local.
   private func declare(_ name: String, _ node: JsonObject, _ kind: String, _ range: ValueRange?,
                        places: Int = 1) -> Int
   {
      let is_reserved = EffectLanguage.CONTEXT_WORDS.contains(name) || EffectLanguage.STATEMENT_WORDS.contains(name) ||
                        EffectPrimitives.ALL.contains(name) || EffectLanguage.FUNCTIONS.contains(name) ||
                        name == EffectLanguage.NONE_WORD

      if is_reserved
      {
         error("reserved", node, ["name": .string(name)])
      }
      else if locals.find(name) != nil
      {
         error("redeclared", node, ["name": .string(name)])
      }

      return locals.add(name, kind, range, places: places)
   }

   /// Compiles a statement; true when nothing after it can run.
   private func statement(_ node: JsonObject) -> Bool
   {
      let word = node.text("stmt") ?? ""

      if context.is_pure, word == "assign" || word == "call"
      {
         error("pure-hook", node, ["hook": .string(context.hook),
                                   "what": .string(word == "assign" ? "writing a ref" : "calling a sub")])
         return false
      }

      switch word
      {
         case "let":
            let kind = value(node["value"])
            let slot = declare(node.text("name")!, node, kind, range(of: node["value"]))
            program.assembler.emit("Store", slot)
            return false

         case "assign":
            assign(node)
            return false

         case "if":
            let (other, end) = (program.assembler.label(), program.assembler.label())
            jump_when_false(node["cond"], other)
            return branches(node, "then", other, end)

         case "chance":
            chance(node["n"], node["m"])
            let (other, end) = (program.assembler.label(), program.assembler.label())
            program.assembler.emit("Jz", target: other)
            return branches(node, "body", other, end)

         case "repeat":
            repeated(node)
            return false

         case "for":
            each_battler(node)
            return false

         case "call":
            call_sub(node)
            return false

         case "yield":
            wait(node, "yield")
            program.assembler.emit("Yield")
            program.flags |= EffectProgram.YIELDS
            return false

         case "stop", "fail":
            program.assembler.emit(word == "stop" ? "Stop" : "Fail")
            return true

         case "return":
            program.assembler.emit(context.is_sub ? "Ret" : "End")
            return true

         case "ask":
            ask(node)
            return false

         default:
            guard EffectPrimitives.ALL.contains(word) else
            {
               error("syntax", node, ["text": .string("unknown statement \(JsonText.repr(word))")])
               return false
            }

            return primitive(node, word)
      }
   }

   /// Reports a statement that waits where nothing may.
   func wait(_ node: JsonObject, _ what: String)
   {
      if !context.may_yield
      {
         error("yield-context", node, ["what": .string(what)])
      }
   }

   /// The two ways after a condition, whose jump to the second is written.
   private func branches(_ node: JsonObject, _ first: String, _ other: Int, _ end: Int) -> Bool
   {
      let has_ended = body(node, first)

      guard node.has("else") else
      {
         program.assembler.place(other)
         program.assembler.place(end)
         return false
      }

      program.assembler.emit("Jmp", target: end)
      program.assembler.place(other)
      let other_ended = body(node, "else")
      program.assembler.place(end)
      return has_ended && other_ended
   }

   private func repeated(_ node: JsonObject)
   {
      let bound = node.integer("max")

      if bound.map({ (1...EffectLanguage.MAX_REPEAT).contains($0) }) != true
      {
         error("repeat-bound", node, ["limit": .int(EffectLanguage.MAX_REPEAT), "value": node["max"]])
      }

      value(node["count"])
      program.assembler.push(0)
      program.assembler.push(bound ?? 1)
      program.assembler.emit("Clamp")
      program.assembler.emit("Dup")
      let mark = locals.open()
      let counter = locals.reserve()
      program.assembler.emit("Store", counter)
      let end = program.assembler.label()
      program.assembler.emit("Jz", target: end)
      let top = program.assembler.code.count
      context.repeats += 1
      _ = body(node, "body")
      context.repeats -= 1
      program.assembler.emit("Loop", counter, top)
      program.assembler.place(end)
      locals.close(mark)
   }

   private func each_battler(_ node: JsonObject)
   {
      let set = node.text("set") ?? ""
      let number = EffectLanguage.BATTLER_SETS.firstIndex(of: set)

      if number == nil
      {
         error("unknown-id", node, ["what": "battler set", "name": .string(set)])
      }

      let subject = subject(node.text("of")!, node)
      let mark = locals.open()
      let battler = declare(node.text("var")!, node, "battler", ValueRange(0, EffectLanguage.MAX_BATTLERS - 1),
                            places: EffectCompiler.LOOP_PLACES)
      let end = program.assembler.label()
      program.assembler.emit("ForEach", number ?? 0, subject, battler, target: end)
      let top = program.assembler.code.count
      _ = body(node, "body")
      program.assembler.emit("Next", battler, top)
      program.assembler.place(end)
      locals.close(mark)
   }

   private func call_sub(_ node: JsonObject)
   {
      let name = node.text("sub")!

      guard let target = subs[SubKey(owner: program.owner, name: name)] else
      {
         return
      }

      if programs[target].may_yield
      {
         wait(node, "sub \(name) suspends; it can be called")
      }

      program.assembler.emit("Call", target)
   }

   private func ask(_ node: JsonObject)
   {
      wait(node, "ask")
      let kind = node.text("kind") ?? ""
      let number = EffectLanguage.ASK_KINDS.firstIndex(of: kind)

      if number == nil
      {
         error("unknown-id", node, ["what": "request kind", "name": .string(kind)])
      }

      program.assembler.emit("Ask", number ?? 0, subject(node.text("who")!, node))
      program.assembler.emit("Store", declare(node.text("into")!, node, "int", nil))
      program.flags |= EffectProgram.ASKS | EffectProgram.YIELDS
   }

   private func assign(_ node: JsonObject)
   {
      let target = node.child("target")!
      let word = node.text("op")!
      let combines = word != "="

      if let name = target.text("name")
      {
         guard let local = locals.find(name) else
         {
            return error("undeclared", node, ["name": .string(name)])
         }

         if combines
         {
            program.assembler.emit("Load", local.slot)
         }

         value(node["value"], expecting: local.kind)

         if combines
         {
            program.assembler.emit(word == "+=" ? "Add" : "Sub")
         }

         program.assembler.emit("Store", local.slot)
         locals.forget_range(of: name)
         return
      }

      guard let read = resolve(target) else
      {
         return
      }

      let shown = target["ref"]

      if case .role = read.form
      {
         if let role = target.text("arg"), catalog.is_unstored(role: role)
         {
            return error("unstored-role", node, ["name": .string(role)])
         }
      }
      else if !read.reference.is_writable
      {
         return error("not-writable", node, ["ref": shown])
      }

      // Before a creature is picked, the target is the holder itself.
      if context.hook == EffectCompiler.TARGETLESS_HOOK,
         read.subject == EffectLanguage.BATTLER_SUBJECTS.firstIndex(of: "target")
      {
         return error("encounter-target", node, ["ref": shown])
      }

      if combines
      {
         emit(read)
      }

      value(node["value"])

      if combines
      {
         program.assembler.emit(word == "+=" ? "Add" : "Sub")
      }

      if case .role(let role, let element) = read.form
      {
         program.assembler.emit("RoleSet", read.subject, role, element)
      }
      else if case .field(let argument) = read.form
      {
         program.assembler.emit("Set", EffectReferences.number(read.reference.ref!), read.subject, argument)
      }
   }

   private static let TARGETLESS_HOOK = "encounter"
}
