/// The statements of effect code that change something.
extension EffectCompiler
{
   // Flags of the instructions.
   private static let FLAGS = ["typed": 1, "quiet": 2, "no_faint_check": 4, "add_layer": 1, "free": 1, "every_slot": 1]
   private static let CONDITION_QUIET = 1
   private static let RESOURCE_FULL = 2
   private static let STAGE_QUIET = 0x80
   private static let STAGE_SILENT = 0x40

   /// The number that leaves the choice of who comes next to the game.
   private static let GAME_PICKS = -1

   static let RATE_RANGE = ValueRange(-0xFF, 0xFF)
   private static let AMOUNT_RANGE = ValueRange(1, 0xFFFF)
   private static let INHERIT_OPERANDS = 2
   private static let MAX_INHERIT_PICK = 32
   private static let ENCOUNTER_OPERANDS = 3

   /// What each statement for an encounter takes, in the order it is pushed.
   private static let ENCOUNTER_ARGUMENTS: [String: [(field: String, range: ValueRange)]] = {
      let byte = EffectLanguage.BYTE_RANGE
      let odds = [("n", byte), ("d", ValueRange(1, byte.hi))]
      let shift = ValueRange(-byte.hi, byte.hi)
      return ["encounter_rate": odds, "encounter_levels": [("lo", shift), ("hi", shift)],
              "encounter_level_bias": [("amount", byte)], "encounter_skip_below": [("level", byte)],
              "encounter_type": odds, "encounter_field": [("value", EffectLanguage.WORD_RANGE)] + odds,
              "encounter_reroll": []]
   }()

   private static let INHERIT_ARGUMENTS = ["inherit": [], "inherit_pick": ["count"], "inherit_odds": ["n", "d"],
                                           "inherit_add": ["amount"]]

   /// Compiles a statement; true when nothing after it can run.
   func primitive(_ node: JsonObject, _ word: String) -> Bool
   {
      let shown: Json = .string(word)

      if context.is_point, word != "modify"
      {
         error("pure", node, ["what": shown])
         return false
      }

      if context.is_pure, word != "modify", word != "block"
      {
         error("pure-hook", node, ["hook": .string(context.hook), "what": shown])
         return false
      }

      check_place(node, word)

      switch word
      {
         case _ where EffectPrimitives.ENCOUNTER.contains(word):
            encounter(node, word)

         case _ where EffectPrimitives.INHERIT.contains(word):
            inherit(node, word)

         case "damage":
            program.assembler.emit("Damage")
            program.assembler.emit("Drop")

            if context.repeats > 0
            {
               // Every hit of a move with several is a step of its own.
               program.assembler.emit("Yield")
               program.flags |= EffectProgram.YIELDS
            }

         case "modify":
            modify(node)

         case "immune", "block":
            verdict(node, word)
            return true

         case "switch":
            switch_battler(node)

         default:
            plain(node, word)
      }

      return false
   }

   /// Refuses a statement in a place where it means nothing.
   private func check_place(_ node: JsonObject, _ word: String)
   {
      let is_battle_item = context.owner_kind == "item" && context.hook == "use_battle"
      let is_move = context.owner_kind == "move"

      switch word
      {
         case "absorb" where context.hook != "before_damage":
            error("absorb-context", node)

         case "recruit" where !is_battle_item:
            error("recruit-context", node)

         case "keep_item" where !is_battle_item:
            error("keep-context", node)

         case "damage" where !(is_move && ["hit", "land"].contains(context.hook) && context.is_handler):
            error("damage-context", node)

         case "set_target" where !(is_move && context.hook == "target"):
            error("target-context", node)

         default:
            break
      }
   }

   private var shown_hook: Json { .string(context.hook.isEmpty ? "a sub" : context.hook) }

   /// A factor in 8-bit fixed point; a whole number means that many times.
   private func factor(_ given: Json)
   {
      if let number = EffectCompiler.number(given)
      {
         program.assembler.push(EffectLanguage.product(number, EffectLanguage.Q8_ONE))
      }
      else
      {
         value(given)
      }
   }

   private func modify(_ node: JsonObject)
   {
      if context.is_handler, context.spec?.value == nil
      {
         error("no-value", node, ["hook": shown_hook])
      }

      let mode = node.text("mode") ?? ""

      guard let number = EffectLanguage.MODIFY_MODES.firstIndex(of: mode) else
      {
         return error("unknown-id", node, ["what": "modify mode", "name": .string(mode)])
      }

      if number == 0
      {
         factor(node["value"])
      }
      else
      {
         value(node["value"])
      }

      program.assembler.emit("Modify", number)
   }

   private func verdict(_ node: JsonObject, _ word: String)
   {
      if context.is_handler, context.spec?.results.contains(word) != true
      {
         error("no-result", node, ["what": .string(word), "hook": shown_hook])
      }

      guard word == "immune" else
      {
         let text = node.text("text").map { text_number($0, node) } ?? EffectLanguage.NO_TEXT
         return program.assembler.emit("Block", text)
      }

      if node.has("heal")
      {
         factor(node["heal"])
      }
      else
      {
         program.assembler.push(0)
      }

      program.assembler.emit("Immune")
   }

   private func switch_battler(_ node: JsonObject)
   {
      let subject = subject(node.text("who")!, node)
      let mode = node.text("mode") ?? ""

      guard let number = EffectLanguage.SWITCH_MODES.firstIndex(of: mode) else
      {
         return error("unknown-id", node, ["what": "switch mode", "name": .string(mode)])
      }

      if mode == "random"
      {
         program.assembler.push(EffectCompiler.GAME_PICKS)
      }
      else
      {
         wait(node, "switch ... \(mode) (it asks)")
         program.assembler.emit("Ask", EffectLanguage.ASK_KINDS.firstIndex(of: "switch_target")!, subject)
         program.flags |= EffectProgram.ASKS | EffectProgram.YIELDS
      }

      program.assembler.emit("Switch", subject, number)
   }

   // -- statements with an instruction of their own ------------------------------------------------------------------

   private func flags(_ node: JsonObject, _ word: String) -> Int
   {
      guard case .flags(let words) = EffectPrimitives.ALL[word]!.last else
      {
         return 0
      }

      return words.filter { node[$0].is_truthy }.reduce(0) { found, flag in
         switch word
         {
            case "stage":
               return found | (flag == "quiet" ? EffectCompiler.STAGE_QUIET : EffectCompiler.STAGE_SILENT)

            case "inflict", "cure":
               return found | EffectCompiler.CONDITION_QUIET

            default:
               return found | EffectCompiler.FLAGS[flag]!
         }
      }
   }

   /// Refuses a constant outside a range.
   private func check_constant(_ given: Json, _ allowed: ValueRange, _ code: String, _ node: JsonObject,
                               _ fields: (Int) -> [String: Json])
   {
      if let range = range(of: given), range.lo == range.hi, !allowed.holds(range)
      {
         error(code, given.object ?? node, fields(range.lo))
      }
   }

   /// Writes a statement: its operands, then its instruction.
   private func plain(_ node: JsonObject, _ word: String)
   {
      if word == "say", ["at", "about", "value"].contains(where: node.has)
      {
         return say_about(node)
      }

      let instruction = operands(node, word) ?? EffectPrimitives.OPERATIONS[word]!
      var immediates: [Int] = []

      if word == "self_hit"
      {
         immediates = [0]
      }
      else if let name = node.text("who")
      {
         immediates = [subject(name, node)]
      }
      else if let name = node.text("side")
      {
         immediates = [subject(name, node) | EffectCompiler.SUBJECT_SIDE]
      }

      immediates += named_operand(node, word)

      if word == "stage"
      {
         immediates[1] |= flags(node, word)
      }
      else if EffectOpcodes.operation(instruction).operands.last == .flags
      {
         let is_full = word == "restore" && !node.has("amount")
         immediates.append(flags(node, word) | (is_full ? EffectCompiler.RESOURCE_FULL : 0))
      }

      write(instruction, immediates)

      if EffectOpcodes.operation(instruction).pushes > 0
      {
         program.assembler.emit("Drop")
      }
   }

   private func write(_ instruction: String, _ values: [Int])
   {
      switch values.count
      {
         case 0:
            program.assembler.emit(instruction)

         case 1:
            program.assembler.emit(instruction, values[0])

         case 2:
            program.assembler.emit(instruction, values[0], values[1])

         default:
            program.assembler.emit(instruction, values[0], values[1], values[2])
      }
   }

   /// Pushes what a statement takes; returns its instruction when that is another than usual.
   private func operands(_ node: JsonObject, _ word: String) -> String?
   {
      switch word
      {
         case "damage_hp", "heal", "train", "credit", "reward", "raise":
            value(node["amount"])

         case "self_hit":
            value(node["power"])

         case "stage":
            value(node["delta"])

         case "vol_on", "side_on", "field_on", "weather":
            if node.has("turns")
            {
               value(node["turns"])
            }
            else
            {
               program.assembler.push(usual_turns(node, word))
            }

         case "use_move", "teach":
            value(node["move"], expecting: "move")
            return node.has("unless") ? "CallMove" : nil

         case "set_item":
            value(node["item"], expecting: "item")

         case "set_passive":
            value(node["passive"], expecting: "passive")

         case "set_types":
            let types = node.array("types")?.items ?? []

            if !(1...EffectLanguage.MAX_ACTION_ARGS).contains(types.count)
            {
               error("too-many-types", node, ["limit": .int(EffectLanguage.MAX_ACTION_ARGS)])
            }

            for type in types.prefix(EffectLanguage.MAX_ACTION_ARGS)
            {
               value(type, expecting: "type")
            }

         case "set_target":
            value(node["who"], expecting: "battler")

         case "restore":
            if node.has("amount")
            {
               value(node["amount"])
            }
            else
            {
               program.assembler.push(0)
            }

         case "recruit":
            value(node["bonus"])

            guard node.has("rate") else
            {
               return nil
            }

            let allowed = EffectCompiler.RATE_RANGE
            check_constant(node["rate"], allowed, "rate-range", node) {
               ["lo": .int(allowed.lo), "hi": .int(allowed.hi), "value": .int($0)]
            }
            value(node["rate"])
            return "RecruitRate"

         case "field_effect":
            let allowed = EffectCompiler.AMOUNT_RANGE
            check_constant(node["amount"], allowed, "field-effect-amount", node) {
               ["amount": .int($0), "max": .int(allowed.hi)]
            }
            value(node["amount"])

         case "delay":
            value(node["amount"])
            value(node["turns"])

         case "delay_hit":
            value(node["turns"])

         default:
            break
      }

      return nil
   }

   /// How long a condition lasts when its statement does not say.
   private func usual_turns(_ node: JsonObject, _ word: String) -> Int
   {
      let (list, field) = ["vol_on": ("volatiles", "volatile"), "side_on": ("side_conditions", "condition"),
                           "field_on": ("field_conditions", "condition"), "weather": ("weathers", "weather")][word]!
      return catalog.turns(list, node.text(field) ?? "")
   }

   /// The number of the name a statement gives, or how many values it takes.
   private func named_operand(_ node: JsonObject, _ word: String) -> [Int]
   {
      let named = { (list: String, field: String, what: String) in
         [self.number(list, node.text(field)!, node, what)]
      }

      switch word
      {
         case "use_move":
            return node.has("unless") ? named("move_flags", "unless", "move flag") : []

         case "delay_hit":
            return named("delayed_hits", "hit", "delayed hit")

         case "form":
            return named("forms", "form", "form")

         case "train":
            return named("stats", "stat", "stat")

         case "field_effect":
            return named("field_effects", "effect", "field effect")

         case "inflict":
            return named("statuses", "status", "status")

         case "stage":
            return [number("stages", node.text("stage")!, node, "stage", limit: EffectCompiler.STAGE_SILENT - 1)]

         case "vol_on", "vol_off":
            return named("volatiles", "volatile", "volatile")

         case "side_on", "side_off":
            return named("side_conditions", "condition", "side condition")

         case "field_on", "field_off":
            return named("field_conditions", "condition", "field condition")

         case "weather":
            return named("weathers", "weather", "weather")

         case "set_types":
            return [min(node.array("types")!.count, EffectLanguage.MAX_ACTION_ARGS)]

         case "text":
            return [text_number(node.text("text")!, node)]

         case "say":
            return named("messages", "msg", "message")

         case "cue":
            return named("cues", "cue", "cue")

         case "restore", "raise":
            return named("resources", "resource", "resource")

         default:
            return []
      }
   }

   /// A message about chosen battlers and with a value.
   private func say_about(_ node: JsonObject)
   {
      if node.has("value")
      {
         value(node["value"])
      }
      else
      {
         program.assembler.push(0)
      }

      let about = node.text("about").map { subject($0, node) } ?? EffectCompiler.SUBJECT_NONE
      let message = number("messages", node.text("msg")!, node, "message")
      let at = node.text("at").map { subject($0, node) } ?? 0
      program.assembler.emit("SayAt", message, at, about)
   }

   // -- combinations and encounters ----------------------------------------------------------------------------------

   private func check_argument(_ node: JsonObject, _ word: String, _ field: String, _ allowed: ValueRange)
   {
      if let range = range(of: node[field]), !allowed.holds(range)
      {
         error("encounter-arg", node.child(field) ?? node,
               ["what": .string(word), "which": .string(field), "lo": .int(range.lo), "hi": .int(range.hi),
                "min": .int(allowed.lo), "max": .int(allowed.hi)])
      }
   }

   private func inherit(_ node: JsonObject, _ word: String)
   {
      let shown: Json = .string(word)

      if context.hook != EffectHooks.COMBINE
      {
         error("combine-context", node, ["what": shown])
      }

      let name = node.text("role")!
      var role = 0

      if catalog.is_unstored(role: name)
      {
         error("inherit-role", node, ["what": shown, "name": .string(name),
                                      "why": "it is not stored: computed on read"])
      }
      else if let found = catalog.role(name)
      {
         role = found & EffectLanguage.MAX_ID8
      }
      else
      {
         error("unknown-id", node, ["what": "role", "name": .string(name)])
      }

      var source = EffectCompiler.SUBJECT_NONE

      if word == "inherit" || word == "inherit_odds"
      {
         if let from = node.text("from")
         {
            source = subject(from, node)
         }
         else
         {
            error("ref-arg", node, ["ref": shown, "need": "needs `from input.N` (or input.ROLE)"])
         }
      }

      if word == "inherit_pick"
      {
         check_argument(node, word, "count", ValueRange(0, EffectCompiler.MAX_INHERIT_PICK))
      }

      let fields = EffectCompiler.INHERIT_ARGUMENTS[word]!

      for field in fields
      {
         value(node[field])
      }

      for _ in fields.count..<EffectCompiler.INHERIT_OPERANDS
      {
         program.assembler.push(0)
      }

      program.assembler.emit("Inherit", source, role, EffectPrimitives.INHERIT.firstIndex(of: word)!)
      program.assembler.emit("Drop")
   }

   private func encounter(_ node: JsonObject, _ word: String)
   {
      if !EffectHooks.ENCOUNTER_HOOKS.contains(context.hook)
      {
         error("encounter-context", node, ["what": .string(word)])
      }
      else if word == "encounter_reroll", context.hook != "encounter_made"
      {
         error("reroll-context", node)
      }

      let arguments = EffectCompiler.ENCOUNTER_ARGUMENTS[word]!

      for argument in arguments
      {
         check_argument(node, word, argument.field, argument.range)
         value(node[argument.field])
      }

      for _ in arguments.count..<EffectCompiler.ENCOUNTER_OPERANDS
      {
         program.assembler.push(0)
      }

      let extra = word == "encounter_type"
                  ? number("types", node.text("type")!, node, "type")
                  : word == "encounter_field" ? number("species_fields", node.text("field")!, node, "species field") : 0
      program.assembler.emit("Encounter", EffectPrimitives.ENCOUNTER.firstIndex(of: word)!, extra)
   }
}
