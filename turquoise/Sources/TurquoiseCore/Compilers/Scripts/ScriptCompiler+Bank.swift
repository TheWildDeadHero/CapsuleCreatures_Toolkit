/// The bank: all scripts' code, the maps' triggers, the layout of flags and variables, and the engine's records.
extension ScriptCompiler
{
   private static let MAX_ENTRIES = 0xFFFF
   private static let MAX_BYTES = 0xFFFF
   private static let MAX_MAP_ENTRIES = 255
   private static let CODE_ALIGNMENT = 2
   private static let FLAGS_PER_BYTE = 8

   /// The bytes that hold a name slot's length.
   private static let NAME_LENGTH_BYTES = 1

   /// Triggers whose script must run to its end at once.
   private static let IMMEDIATE_TRIGGERS: Set = ["on_transition", "on_load", "on_resume", "on_warp_into", "on_dive",
                                                 "on_return"]

   /// Flags and variables of this lifetime are in no save.
   private static let SESSION = "session"

   /// A field action's bit when it asks first.
   private static let ASKS = 1

   /// The code of all scripts, and what is known about each.
   private struct Program
   {
      var code: [String: [UInt8]] = [:]
      var calls: [String: Set<String>] = [:]
      var jumps: [String: Set<String>] = [:]
      var waiting: Set<String> = []
      var using_self_switches: Set<String> = []
   }

   /// Compiles all scripts and lays out the bank.
   func build_bank(_ settings: ScriptSettings, _ placeholders: ScriptPlaceholders) throws
   {
      var bank = ScriptBank()
      try resolve(placeholders, &bank)
      var program = compile_scripts()
      check_depths(program, settings.stack_depth)
      inherit(&program)
      let conditions = compile_triggers(program, &bank)

      if settings.warns_unused
      {
         warn_unused(.flag, flags)
         warn_unused(.variable, variables)
      }

      lay_out_storage(&bank)
      let own = scripts.keys.map { (name: $0, code: program.code[$0] ?? [], waits: program.waiting.contains($0)) }
      lay_out_code(own + conditions.map { (name: $0.name, code: $0.code, waits: false) }, &bank)
      bank.script_count = scripts.count
      bank.natives = natives.keys
      bank.self_switch_users = program.using_self_switches

      bank.field_effects = battle.field_effects.map(record)
      bank.field_actions = battle.field_actions.map(record)
      bank.requirements = requirement_records()
      bank.flight_points = try (inputs.world?.flight_points ?? []).map(record)
      bank.step_effects = battle.step_effects.map(record)
      bank.hatch = hatch_record()
      bank.calls = call_record()
      bank.texts = text_pool
      self.bank = bank
   }

   // -- code ---------------------------------------------------------------------------------------------------------

   private func new_code() -> ScriptCode
   {
      return ScriptCode(machine) { [self] in operation_counts[$0, default: 0] += 1 }
   }

   private func compile_scripts() -> Program
   {
      var program = Program()

      for (name, node) in scripts.entries
      {
         let code = new_code()
         let flow = Flow()
         uses_self_switches = false

         // Falling off its end ends a script.
         if write(code, node.objects("body"), flow)
         {
            code.operation("End")
         }

         set_targets(code, node, flow)

         if code.bytes.count > ScriptCompiler.MAX_BYTES
         {
            error("script \(name) is \(code.bytes.count) bytes; the limit is 65,535", node)
         }

         program.code[name] = code.bytes
         program.calls[name] = flow.calls
         program.jumps[name] = flow.jumps

         if flow.waits
         {
            program.waiting.insert(name)
         }

         if uses_self_switches
         {
            program.using_self_switches.insert(name)
         }
      }

      return program
   }

   /// Fills in where a script's jumps go.
   private func set_targets(_ code: ScriptCode, _ node: ScriptNode, _ flow: Flow)
   {
      for jump in code.jumps
      {
         if let place = code.labels[jump.label]
         {
            code.set_target(jump, place)
         }
         else if jump.is_goto, let id = script_ids[jump.label]
         {
            // A goto to another script: nothing comes back from there.
            operation_counts["Goto", default: 1] -= 1
            code.replace_operation(at: jump.at - 1, "Jump")
            code.set_target(jump, id)
            used.insert(ScriptName(.script, jump.label))
            flow.jumps.insert(jump.label)
         }
         else
         {
            error("unknown label \(JsonText.repr(jump.label))", jump.node ?? node)
         }
      }
   }

   private func check_depths(_ program: Program, _ stack_depth: Int)
   {
      let graph = ScriptCallGraph(scripts.keys, calls: program.calls, jumps: program.jumps)
      let (depths, cycles) = graph.check()

      for cycle in cycles
      {
         error("recursion: \(cycle.joined(separator: " -> ")) (scripts may not call themselves, directly or " +
               "indirectly; a goto to a script adds no depth)", scripts[cycle[0]])
      }

      for (name, node) in scripts.entries
      {
         let depth = depths[name] ?? 0

         if depth > stack_depth
         {
            error("script \(name) calls \(depth) deep; the VM stack holds \(stack_depth) (stack_depth)", node)
         }
      }
   }

   /// A script waits, or uses its object's switches, when one it calls or jumps to does.
   private func inherit(_ program: inout Program)
   {
      let reached = program.calls.merging(program.jumps) { $0.union($1) }

      let spread = { (marked: Set<String>) -> Set<String> in
         var marked = marked
         var before = -1

         while before != marked.count
         {
            before = marked.count
            marked.formUnion(reached.filter { !$1.isDisjoint(with: marked) }.keys)
         }

         return marked
      }

      program.waiting = spread(program.waiting)
      program.using_self_switches = spread(program.using_self_switches)
   }

   /// Lays the code of scripts one after the other; equal code is stored once.
   private func lay_out_code(_ parts: [(name: String, code: [UInt8], waits: Bool)], _ bank: inout ScriptBank)
   {
      var places: [[UInt8]: Int] = [:]

      for part in parts
      {
         if places[part.code] == nil
         {
            while bank.code.count % ScriptCompiler.CODE_ALIGNMENT != 0
            {
               bank.code.append(0)
            }

            places[part.code] = bank.code.count
            bank.code += part.code
         }

         bank.scripts.append(ScriptBank.Script(name: part.name, offset: places[part.code] ?? 0, length: part.code.count,
                                               waits: part.waits))
      }

      if bank.scripts.count > ScriptCompiler.MAX_ENTRIES
      {
         error("too many scripts (65,535 at most)")
      }
   }

   // -- triggers -----------------------------------------------------------------------------------------------------

   private typealias Condition = (name: String, code: [UInt8])

   /// Lists the maps' triggers.
   /// - Returns: the scripts of their conditions.
   private func compile_triggers(_ program: Program, _ bank: inout ScriptBank) -> [Condition]
   {
      var conditions: [Condition] = []

      for (map, node) in maps.entries
      {
         let first = bank.triggers.count
         var counts: [String: Int] = [:]

         for trigger in node.objects("entries")
         {
            add(trigger, of: map, program, &bank, &conditions, &counts)
         }

         let most = machine.constant("kMaxTriggers")
         let on_frame = counts["on_frame"] ?? 0
         let count = bank.triggers.count - first

         if on_frame > most
         {
            error("map \(map) has \(on_frame) on_frame triggers; at most \(most)", node)
         }

         if count > ScriptCompiler.MAX_MAP_ENTRIES
         {
            error("map \(map) has \(count) entries; at most \(ScriptCompiler.MAX_MAP_ENTRIES)", node)
         }

         bank.maps.append(ScriptBank.Map(name: map, key: UInt32(truncatingIfNeeded: key("map:\(map)", "map", node)),
                                         first_trigger: first, trigger_count: count))
      }

      if max(bank.triggers.count, bank.dependencies.count) > ScriptCompiler.MAX_ENTRIES
      {
         error("too many map triggers or trigger dependencies in the bank (65,535 at most)")
      }

      // The engine looks maps up by their keys.
      bank.maps.sort { $0.key < $1.key }
      return conditions
   }

   private func add(_ trigger: ScriptNode, of map: String, _ program: Program, _ bank: inout ScriptBank,
                    _ conditions: inout [Condition], _ counts: inout [String: Int])
   {
      let target = trigger.text("script") ?? ""
      let kind = trigger.text("kind") ?? ""

      guard let script = script_ids[target] else
      {
         error("unknown script \(JsonText.repr(target))", trigger)
         return
      }

      used.insert(ScriptName(.script, target))

      if ScriptCompiler.IMMEDIATE_TRIGGERS.contains(kind) && program.waiting.contains(target)
      {
         error("\(kind) script \(target) waits (messages, menus, delays or waiting natives); it must run to its end at " +
               "once", trigger)
      }

      let first = bank.dependencies.count
      var condition = ScriptBank.NO_SCRIPT

      if ScriptLanguage.CONDITION_TRIGGERS.contains(kind)
      {
         counts[kind, default: 0] += 1
         condition = scripts.count + conditions.count
         let decision = trigger.child("cond") ?? number(0, at: trigger)
         conditions.append((name: "\(map).\(kind).\(counts[kind] ?? 0)", code: compile(decision)))
         bank.dependencies += dependencies(of: decision, trigger)
      }

      bank.triggers.append(ScriptBank.Trigger(script: script, condition: condition, first_dependency: first,
                                              dependency_count: bank.dependencies.count - first,
                                              kind: language.triggers.firstIndex(of: kind) ?? 0))
   }

   /// A script that says whether a condition holds.
   private func compile(_ condition: ScriptNode) -> [UInt8]
   {
      let code = new_code()
      let otherwise = code.new_label()
      jump(code, condition, otherwise, when: false)
      code.operation("TriggerTrue")
      code.place(otherwise)
      code.operation("End")
      code.jumps.forEach { code.set_target($0, code.labels[$0.label] ?? 0) }
      return code.bytes
   }

   /// The numbers of the flags and variables that decide about a trigger.
   private func dependencies(of condition: ScriptNode, _ trigger: ScriptNode) -> [Int]
   {
      let is_on_frame = trigger.text("kind") == "on_frame"
      let dynamic = dynamic_parts(of: condition).sorted()
      let names = dependencies(of: condition)
      let read = names.filter { $0.kind == .flag }.map(\.name).sorted().compactMap { flag_ids[$0] } +
                 names.filter { $0.kind == .variable }.map(\.name).sorted().compactMap { variable_ids[$0] }.map {
                    ScriptCompiler.VARIABLE_MARK | $0
                 }
      let most = machine.constant("kMaxTriggerDeps")

      if !dynamic.isEmpty && is_on_frame
      {
         error("on_frame conditions are re-checked only when flags and variables change, so they cannot read " +
               "\(dynamic.joined(separator: ", ")); use a parallel object instead", trigger)
      }

      if read.count > most
      {
         error("a trigger condition reads at most \(most) flags and variables", trigger)
      }

      if read.isEmpty && is_on_frame
      {
         warn("this condition reads no flag or variable: it is decided once, on entry", trigger)
      }

      return read
   }

   // -- flags and variables ------------------------------------------------------------------------------------------

   private func warn_unused(_ kind: ScriptName.Kind, _ declared: OrderedMap<String, ScriptNode>)
   {
      let world_uses = inputs.world?.uses ?? []

      for (name, node) in declared.entries where !used.contains(ScriptName(kind, name)) &&
                                                 !world_uses.contains(ScriptName(kind, name))
      {
         warn("\(kind.rawValue) \(name) is never used", node)
      }
   }

   /// Gives flags a bit and variables bytes among those of their lifetime.
   private func lay_out_storage(_ bank: inout ScriptBank)
   {
      var places: [String: Int] = [:]

      for lifetime in language.lifetimes
      {
         let kept = flags(lasting: lifetime)
         bank.first_flags.append(bank.flags.count)
         bank.flags += kept
         let flag_bytes = (kept.count + ScriptCompiler.FLAGS_PER_BYTE - 1) / ScriptCompiler.FLAGS_PER_BYTE
         var end = 0

         // The widest first, so nothing is lost to their alignment.
         let sized = variables.entries.filter { $1.text("lifetime") == lifetime }.map { ($0, $1.integer("width") ?? 1) }

         for bytes in Set(sized.map(\.1)).sorted(by: >)
         {
            for (name, _) in sized.filter({ $0.1 == bytes })
            {
               places[name] = end
               end += bytes
            }
         }

         bank.flag_bytes.append(flag_bytes)
         bank.variable_bytes.append(end)

         if max(end, flag_bytes) > ScriptCompiler.MAX_BYTES
         {
            error("the \(lifetime) bank is larger than 64 KB")
         }
      }

      bank.first_flags.append(bank.flags.count)
      bank.variables = variables.entries.map { name, node in
         ScriptBank.Variable(name: name, lowest: node.integer("lo") ?? 0, highest: node.integer("hi") ?? 0,
                             offset: places[name] ?? 0,
                             lifetime: language.lifetimes.firstIndex(of: node.text("lifetime") ?? "") ?? 0,
                             bytes: node.integer("width") ?? 1)
      }
   }

   /// The bytes flags, variables and name slots take in a save.
   public var save_bytes: Int
   {
      guard let bank, let session = language.lifetimes.firstIndex(of: ScriptCompiler.SESSION) else
      {
         return 0
      }

      return (bank.flag_bytes[..<session] + bank.variable_bytes[..<session]).reduce(bank.name_bytes, +)
   }

   // -- placeholders -------------------------------------------------------------------------------------------------

   private func resolve(_ placeholders: ScriptPlaceholders, _ bank: inout ScriptBank) throws
   {
      for binding in placeholders.bindings
      {
         var (slot, id, text) = (0, 0, 0)

         switch binding.kind
         {
            case .name:
               slot = binding.value.integer ?? 0
               text = bank.name_bytes
               bank.name_bytes += ScriptCompiler.NAME_LENGTH_BYTES + slot

            case .variable:
               let name = binding.value.text ?? ""

               if let found = variable_ids[name]
               {
                  id = found
                  used.insert(ScriptName(.variable, name))
               }
               else
               {
                  error("placeholder {\(binding.name)}: unknown variable \(JsonText.repr(name))")
               }

            case .term:
               text = place(of: try placeholders.term_codes(binding))

            case .record:
               let role = battle.role(binding.value.text ?? "")
               slot = binding.slot
               id = role?.id ?? 0
               text = role.map(placeholders.text_codes) ?? 0
         }

         bank.placeholders.append(ScriptBank.Placeholder(name: binding.name, kind: binding.kind.number, slot: slot,
                                                         id: id, text: text))
      }

      if bank.name_bytes > ScriptCompiler.MAX_BYTES
      {
         error("the name slots take more than 64 KB")
      }
   }

   // -- the engine's records -----------------------------------------------------------------------------------------

   private func record(_ effect: ScriptBattle.FieldEffect) -> [Int]
   {
      let label = place(ofLabel: effect.label, "\(manifest_name("battle")): field_effects: \(effect.name)")
      return [label, variable_ids[effect.variable] ?? 0, script_ids[effect.end_script] ?? ScriptBank.NO_SCRIPT,
              effect.unit, effect.stacking, effect.flags]
   }

   private func record(_ effect: ScriptBattle.StepEffect) -> [Int]
   {
      let where_ = "\(manifest_name("battle")): step_effects: \(effect.name)"
      let label = place(ofLabel: effect.label, where_)
      let script = declared_script(effect.script) { "\(where_): its script \($0) is not declared" }
      return [label, variable_ids[effect.variable] ?? 0, effect.every, script, effect.damage] + effect.messages
   }

   /// The number of a script the battle manifest names, with an error when the scripts do not have it.
   private func declared_script(_ name: String?, _ message: (String) -> String) -> Int
   {
      if let name, script_ids[name] == nil
      {
         error(message(JsonText.repr(name)))
      }

      return name.flatMap { script_ids[$0] } ?? ScriptBank.NO_SCRIPT
   }

   private func record(_ action: ScriptBattle.FieldAction) -> [Int]
   {
      let where_ = "\(field_action_file): \(action.name)"
      let label = place(ofLabel: action.label, where_)
      let target = target_number(action, where_)
      var script = declared_script(action.script) { "\(where_): its script \($0) is not declared" }

      if action.question != nil
      {
         script = script_ids[action.asking_script] ?? ScriptBank.NO_SCRIPT
      }

      return [label, script, action.target.number, target, action.question == nil ? 0 : ScriptCompiler.ASKS]
   }

   private func target_number(_ action: ScriptBattle.FieldAction, _ where_: String) -> Int
   {
      guard action.target != .none else
      {
         return 0
      }

      let target = "\(where_): its target \(action.target.rawValue) \(JsonText.repr(action.target_name))"

      guard let names = inputs.world?.lists[action.target.list] else
      {
         error("\(target) needs the manifest's world")
         return 0
      }

      guard let index = names.firstIndex(of: action.target_name) else
      {
         error("\(target) is not one of the world's \(action.target.list) (\(listed(names)))")
         return 0
      }

      // Object kinds count from 1; 0 is an object without one.
      return index + (action.target == .object ? 1 : 0)
   }

   /// The numbers of the flags and variables requirements read.
   private func requirement_records() -> [(name: ScriptName, id: Int)]
   {
      let of_actions = ScriptBattle.references(in: battle.field_actions.map(\.requirement))

      return requirements.map { name in
         let id = name.kind == .flag ? flag_ids[name.name] : variable_ids[name.name]

         if id == nil
         {
            let reader = of_actions.contains(name) ? field_action_file : combine_file
            error("\(reader): a requirement reads \(name.kind.rawValue).\(name.name), which the scripts do not declare")
         }

         return (name: name, id: id ?? 0)
      }
   }

   private func record(_ point: FlightPoint) throws -> [Int]
   {
      let label = place(ofLabel: point.label, "\(field_action_file): flight point \(point.name)")
      let key = Int(try SequenceValue.asset(.string("map:\(point.map)"), "flight point"))
      return [label, key, point.cell.x, point.cell.y, flag_ids[FieldNames.FLIGHT_FLAG + point.name] ?? 0, point.facing]
   }

   private func hatch_record() -> [Int]?
   {
      guard battle.eggs.has_eggs else
      {
         return nil
      }

      let script = declared_script(battle.eggs.hatch_script) { "eggs: the hatch script \($0) is not declared" }
      return [script, variable_ids[ScriptBattle.Eggs.MEMBER] ?? machine.constant("kNoVar")]
   }

   private func call_record() -> [Int]?
   {
      guard !battle.calls.lists.isEmpty else
      {
         return nil
      }

      let scripts = ScriptBattle.Calls.EVENTS.map { event in
         declared_script(battle.calls.scripts[event]) { "calls: the \(event) script \($0) is not declared" }
      }
      return scripts + [ScriptBattle.Calls.METHOD, ScriptBattle.Calls.CONTACT].map {
         variable_ids[$0] ?? machine.constant("kNoVar")
      }
   }
}
