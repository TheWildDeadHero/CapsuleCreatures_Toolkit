/// Puts the programs of effect code together: their locals, stacks and events.
extension EffectCompiler
{
   func link()
   {
      var callers = [[Int]](repeating: [], count: programs.count)

      for (index, targets) in calls.enumerated()
      {
         for target in targets
         {
            callers[target].append(index)
         }
      }

      let order = callers_first(callers)

      for index in order
      {
         let base = callers[index].map { programs[$0].base + programs[$0].own_locals }.max() ?? 0
         programs[index].base = base
         programs[index].code = EffectAssembler.moved(programs[index].code, programs[index].assembler.locals, by: base)
      }

      for index in order.reversed()
      {
         let called = calls[index]
         let own = programs[index].base + programs[index].own_locals
         programs[index].locals = called.reduce(own) { max($0, programs[$1].locals) }
         let stacks = Dictionary(called.map { ($0, programs[$0].max_stack) }) { $1 }
         programs[index].max_stack = EffectAssembler.deepest_stack(programs[index].code, stacks)
         programs[index].flags = called.reduce(programs[index].flags) { $0 | programs[$1].flags }
         check(index, "too-many-locals", programs[index].locals, EffectLanguage.EFFECT_LOCALS)
         check(index, "stack-depth", programs[index].max_stack, EffectLanguage.EFFECT_STACK)
      }

      for index in programs.indices where !programs[index].is_sub
      {
         let program = programs[index]
         let events = cost(of: index, 1).worst
         programs[index].events = events
         let is_step = owners[program.owner].kind == "move" && EffectHooks.UNIT_PHASES.contains(program.hook) ||
                       program.may_yield
         check(index, is_step ? "step-budget" : "hook-budget", events,
               is_step ? EffectLanguage.EVENTS_PER_STEP : EffectLanguage.HOOK_EVENT_BUDGET)
      }

      for index in programs.indices where programs[index].is_sub
      {
         programs[index].events = cost(of: index, 1).worst
      }
   }

   private func check(_ index: Int, _ code: String, _ count: Int, _ limit: Int)
   {
      if count > limit
      {
         error(code, programs[index].node, ["label": .string(programs[index].label), "count": .int(count),
                                            "limit": .int(limit)])
      }
   }

   /// The programs, each after all that call it.
   private func callers_first(_ callers: [[Int]]) -> [Int]
   {
      var order: [Int] = []
      var seen: Set<Int> = []

      func place(_ index: Int)
      {
         guard seen.insert(index).inserted else
         {
            return
         }

         callers[index].forEach(place)
         order.append(index)
      }

      programs.indices.forEach(place)
      return order
   }

   // -- events -------------------------------------------------------------------------------------------------------

   /// The most events of a program that runs inside others.
   private func cost(of index: Int, _ depth: Int) -> EffectSegments
   {
      let key = DepthKey(name: String(index), depth: depth)

      if let known = program_costs[key]
      {
         return known
      }

      program_costs[key] = EffectSegments()
      let found = cost(of: programs[index].body, depth, programs[index].owner, in_loop: false)
      program_costs[key] = found
      return found
   }

   private func cost(of body: [JsonObject], _ depth: Int, _ owner: Int, in_loop: Bool) -> EffectSegments
   {
      return body.reduce(EffectSegments()) { $0.then(cost(of: $1, depth, owner, in_loop: in_loop)) }
   }

   private func cost(of node: JsonObject, _ depth: Int, _ owner: Int, in_loop: Bool) -> EffectSegments
   {
      let word = node.text("stmt") ?? ""
      let block = { (key: String, in_loop: Bool) in
         self.cost(of: node.objects(key), depth, owner, in_loop: in_loop)
      }

      switch word
      {
         case "if", "chance":
            return block(word == "if" ? "then" : "body", in_loop).or(block("else", in_loop))

         case "repeat":
            return block("body", true).repeated(node.integer("max") ?? 1)

         case "for":
            return block("body", in_loop).repeated(EffectLanguage.MAX_POSITIONS)

         case "call":
            return subs[SubKey(owner: owner, name: node.text("sub") ?? "")].map { cost(of: $0, depth) }
                   ?? EffectSegments()

         case "yield":
            return .WAIT

         case "ask":
            return EffectCompiler.ASK_COST

         default:
            guard EffectPrimitives.EVENTS[word] != nil else
            {
               return EffectSegments()
            }

            let own = EffectSegments(through: events(of: node, word, depth, owner))

            if word == "switch", node.text("mode") != "random"
            {
               return EffectCompiler.ASK_COST.then(own)
            }

            return word == "damage" && in_loop ? own.then(.WAIT) : own
      }
   }

   private static let ASK_COST = EffectSegments(through: EffectPrimitives.EVENTS["ask"]!.count).then(.WAIT)

   private static let NAME_FIELDS = ["statuses": "status", "volatiles": "volatile", "side_conditions": "condition",
                                     "field_conditions": "condition", "weathers": "weather"]

   /// The events of a statement and of the hooks it runs.
   private func events(of node: JsonObject, _ word: String, _ depth: Int, _ owner: Int) -> Int
   {
      let (own, triggers) = EffectPrimitives.EVENTS[word]!
      let first = own + (word == "reset_stages" ? catalog.names("stages").count : 0)

      return triggers.reduce(first) { found, trigger in
         if trigger == "before_damage", word == "damage_hp", !node["typed"].is_truthy
         {
            return found
         }

         if trigger == EffectHooks.RECRUITED
         {
            return found + own_cost("items", owners[owner].name, [trigger], depth + 1)
         }

         let parts = trigger.split(separator: ":").map(String.init)

         guard parts.count > 1 else
         {
            return found + hook_cost(trigger, depth + 1)
         }

         let (list, hook) = (parts[1], parts[2])

         // A new weather ends the one before it, whichever that was.
         let name = list == "weathers" && hook == "end" ? nil : node.text(EffectCompiler.NAME_FIELDS[list]!)
         return found + own_cost(list, name, hook == "start" ? ["start", "already"] : [hook], depth + 1)
      }
   }

   /// The most events of an owner's handlers of a hook.
   private func events(of owner: EffectOwner, _ hook: String, _ depth: Int) -> Int
   {
      let number = EffectHooks.number(hook)
      return owner.handlers.filter { !$0.is_point && $0.hook == number }.reduce(0) {
         $0 + cost(of: $1.program, depth).worst
      }
   }

   /// The most events of a condition's own hooks.
   private func own_cost(_ list: String, _ name: String?, _ hooks: [String], _ depth: Int) -> Int
   {
      guard depth <= EffectLanguage.EFFECT_DEPTH else
      {
         return 0
      }

      return owners.filter { EffectLanguage.OWNER_KINDS[$0.kind] == list && (name == nil || $0.name == name) }
                   .flatMap { owner in hooks.map { events(of: owner, $0, depth) } }.max() ?? 0
   }

   /// The most events of a hook that runs for a battler: the worst of what it has one of, and all of the rest.
   private func hook_cost(_ hook: String, _ depth: Int) -> Int
   {
      let key = DepthKey(name: hook, depth: depth)

      guard depth <= EffectLanguage.EFFECT_DEPTH else
      {
         return 0
      }

      if let known = hook_costs[key]
      {
         return known
      }

      hook_costs[key] = 0
      var totals: [String: Int] = [:]

      for owner in owners where owner.kind != "move"
      {
         let events = events(of: owner, hook, depth)
         let before = totals[owner.kind] ?? 0
         totals[owner.kind] = EffectLanguage.SINGLE_KINDS.contains(owner.kind) ? max(before, events) : before + events
      }

      let found = totals.values.reduce(0, +)
      hook_costs[key] = found
      return found
   }
}
