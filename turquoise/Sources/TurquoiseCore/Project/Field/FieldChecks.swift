/// Checks a field profile by the rules of the build, with its messages.
struct FieldChecks
{
   /// The hooks met so far: whether each is a condition, and those with arguments by their kinds.
   private var hooks: [String: Bool] = [:]
   private var typed: [String: FieldFormat.Hook] = [:]
   private var parts: Set<String> = []

   private init() {}

   /// What the build refuses, or nil.
   static func problem(_ data: JsonObject, _ place: String = "profile") -> String?
   {
      do
      {
         var checks = FieldChecks()
         try checks.check(data, place)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   private mutating func check(_ data: JsonObject, _ place: String) throws
   {
      try FieldChecks.check_keys(data, FieldFormat.KEYS, place)

      guard data.text("schema") == FieldFormat.SCHEMA else
      {
         throw DocumentError("\(place): schema is not \(FieldFormat.SCHEMA)")
      }

      guard data.has(FieldFormat.FRAME) else
      {
         throw DocumentError("\(place): no \"frame\"")
      }

      try check_parts(data.get(FieldFormat.PARTS, missing: [:]), "\(place): parts")
      try check_items(data[FieldFormat.FRAME], "\(place): frame", under: [])

      if data.has(FieldFormat.FADE)
      {
         try FieldChecks.check_fade(data[FieldFormat.FADE], "\(place): fade")
      }

      try check_warp(data.get(FieldFormat.WARP, missing: [:]), "\(place): warp")
      try check_steps(data.get(FieldFormat.STEPS, missing: ["order": .strings(FieldFormat.STEP_DEFAULT)]),
                      "\(place): step_events")
      try check_scripts(data.get(FieldFormat.SCRIPTS, missing: [:]), "\(place): scripts")
      try check_cells(data.get(FieldFormat.CELLS, missing: [:]), "\(place): field_cells")

      if data.has(FieldFormat.INTENT)
      {
         try note(data[FieldFormat.INTENT], .intent, "\(place): intent")
      }
   }

   private static func check_keys(_ data: JsonObject, _ known: Set<String>, _ place: String, _ more: String = "") throws
   {
      let unknown = data.keys.filter { !known.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("\(place): unknown keys \(JsonText.repr(.strings(unknown)))\(more)")
      }
   }

   // -- hooks --------------------------------------------------------------------------------------------------------

   private static func name(_ text: String, _ prefix: String, _ place: String) throws -> String
   {
      let name = String(text.dropFirst(prefix.count))

      guard FieldFormat.is_name(name) else
      {
         throw DocumentError("\(place): hook name \(JsonText.repr(name)) is not a lower-case identifier")
      }

      return name
   }

   private mutating func note(_ name: String, is_condition: Bool, _ place: String) throws
   {
      if typed[name] != nil
      {
         throw DocumentError("\(place): hook \(JsonText.repr(name)) is already used as another kind of hook")
      }

      guard hooks[name, default: is_condition] == is_condition else
      {
         throw DocumentError("\(place): hook \(JsonText.repr(name)) is used both as a hook and as a condition")
      }

      hooks[name] = is_condition
   }

   /// A hook with arguments of its own.
   private mutating func note(_ text: Json, _ kind: FieldFormat.Hook, _ place: String) throws
   {
      guard let text = text.text, text.hasPrefix(kind.prefix) else
      {
         throw DocumentError("\(place): \"\(kind.prefix)NAME\"")
      }

      let name = try FieldChecks.name(text, kind.prefix, place)

      guard hooks[name] == nil, typed[name, default: kind] == kind else
      {
         throw DocumentError("\(place): hook \(JsonText.repr(name)) is already used as another kind of hook")
      }

      typed[name] = kind
   }

   /// A hook of the warp or the scripts.
   private mutating func note_plain(_ text: Json, is_condition: Bool, _ place: String) throws
   {
      let prefix = is_condition ? FieldFormat.HOOK_CONDITION : FieldFormat.HOOK

      guard let text = text.text, text.hasPrefix(prefix) else
      {
         throw DocumentError("\(place): \"\(prefix)NAME\"")
      }

      try note(FieldChecks.name(text, prefix, place), is_condition: is_condition, place)
   }

   // -- the frame ----------------------------------------------------------------------------------------------------

   private mutating func check_parts(_ raw: Json, _ place: String) throws
   {
      guard let found = raw.object else
      {
         throw DocumentError("\(place): an object of named lists of items")
      }

      for (name, items) in found.entries
      {
         let here = "\(place).\(name)"

         guard FieldFormat.is_name(name) else
         {
            throw DocumentError("\(here): part name \(JsonText.repr(name)) is not a lower-case identifier")
         }

         try check_items(items, here, under: [], in_part: true)
         parts.insert(name)
      }
   }

   /// - Parameter under: the conditions that hold where the items run.
   private mutating func check_items(_ raw: Json, _ place: String, under: Set<String>, in_part: Bool = false) throws
   {
      guard let items = raw.array?.items else
      {
         throw DocumentError("\(place): a list of items")
      }

      for (index, item) in items.enumerated()
      {
         let here = "\(place)[\(index)]"

         if let text = item.text
         {
            try check_item(text, here, is_last: index == items.count - 1, under: under, in_part: in_part)
         }
         else if let choice = item.object, choice.keys == [FieldFormat.FIRST]
         {
            try check_choice(choice[FieldFormat.FIRST], "\(here).first", under: under, in_part: in_part)
         }
         else
         {
            throw DocumentError("\(here): a stage, \"hook:NAME\", \"part:NAME\", \"end\" or {\"first\": [...]}")
         }
      }
   }

   private mutating func check_item(_ item: String, _ here: String, is_last: Bool, under: Set<String>,
                                    in_part: Bool) throws
   {
      if item == FieldFormat.END
      {
         guard !in_part else
         {
            throw DocumentError("\(here): a part does not end the frame")
         }

         guard is_last else
         {
            throw DocumentError("\(here): \"end\" is the last item of its list")
         }
      }
      else if item.hasPrefix(FieldFormat.HOOK)
      {
         try note(FieldChecks.name(item, FieldFormat.HOOK, here), is_condition: false, here)
      }
      else if item.hasPrefix(FieldFormat.PART)
      {
         let name = try FieldChecks.name(item, FieldFormat.PART, here)

         guard !in_part else
         {
            throw DocumentError("\(here): a part runs no part")
         }

         guard parts.contains(name) else
         {
            throw DocumentError("\(here): no part \(JsonText.repr(name)) in \"parts\"")
         }
      }
      else
      {
         guard FieldFormat.STAGES.contains(item) else
         {
            throw DocumentError("\(here): unknown stage \(JsonText.repr(item))")
         }

         guard item != FieldFormat.RELEASE || under.contains(FieldFormat.RELEASE_NEEDS) else
         {
            throw DocumentError("\(here): \"release\" runs only inside a branch when \"\(FieldFormat.RELEASE_NEEDS)\"")
         }
      }
   }

   private mutating func check_choice(_ raw: Json, _ place: String, under: Set<String>, in_part: Bool) throws
   {
      guard let branches = raw.array?.items, !branches.isEmpty else
      {
         throw DocumentError("\(place): a non-empty list of branches")
      }

      for (index, branch) in branches.enumerated()
      {
         let here = "\(place)[\(index)]"
         let keys = Set(branch.object?.keys ?? [])

         if let branch = branch.object, keys == [FieldFormat.ELSE]
         {
            guard index == branches.count - 1 else
            {
               throw DocumentError("\(here): \"else\" is the last branch")
            }

            try check_items(branch[FieldFormat.ELSE], "\(here).else", under: under, in_part: in_part)
         }
         else if let branch = branch.object, keys == [FieldFormat.WHEN, FieldFormat.DO]
         {
            let (condition, is_negated) = try check_condition(branch[FieldFormat.WHEN], "\(here).when")
            try check_items(branch[FieldFormat.DO], "\(here).do", under: is_negated ? under : under.union([condition]),
                            in_part: in_part)
         }
         else
         {
            throw DocumentError("\(here): {\"when\": ..., \"do\": [...]} or, last, {\"else\": [...]}")
         }
      }
   }

   private mutating func check_condition(_ raw: Json, _ place: String) throws -> (name: String, is_negated: Bool)
   {
      guard let text = raw.text else
      {
         throw DocumentError("\(place): a condition is a string")
      }

      let is_negated = text.hasPrefix(FieldFormat.NOT)
      let bare = is_negated ? String(text.dropFirst()) : text

      if bare.hasPrefix(FieldFormat.HOOK_CONDITION)
      {
         try note(FieldChecks.name(bare, FieldFormat.HOOK_CONDITION, place), is_condition: true, place)
      }
      else if !FieldFormat.CONDITIONS.contains(bare)
      {
         throw DocumentError("\(place): unknown condition \(JsonText.repr(bare)) (one of " +
                             "\(FieldFormat.CONDITIONS.sorted().joined(separator: ", ")), or hook_if:NAME)")
      }

      return (bare, is_negated)
   }

   // -- the fade and the warp ----------------------------------------------------------------------------------------

   private static func check_number(_ value: Json, _ range: ClosedRange<Int>, _ place: String) throws
   {
      guard let number = value.integer, range.contains(number) else
      {
         throw DocumentError("\(place): a whole number from \(range.lowerBound) to \(range.upperBound)")
      }
   }

   private static func check_flag(_ value: Json, _ place: String) throws
   {
      guard value.flag != nil else
      {
         throw DocumentError("\(place): true or false")
      }
   }

   private static func check_fade(_ raw: Json, _ place: String) throws
   {
      guard let fade = raw.object, let style = fade.text(FieldFormat.STYLE),
            let known = FieldFormat.FADE_KEYS[style] else
      {
         throw DocumentError("\(place): an object whose style is one of linear, stepped")
      }

      try check_keys(fade, known, place, " for a \(style) fade")

      if style == FieldFormat.LINEAR
      {
         return try check_number(fade.get("frames", missing: 0), 0...FieldFormat.BYTE_MAX, "\(place).frames")
      }

      guard fade.has(FieldFormat.DELTA) else
      {
         throw DocumentError("\(place): a stepped fade needs \"delta\"")
      }

      try check_number(fade[FieldFormat.DELTA], 1...FieldFormat.FADE_FULL, "\(place).delta")
      try check_number(fade.get("hold", missing: 0), 0...FieldFormat.BYTE_MAX, "\(place).hold")
      try FieldFormat.FADE_FLAGS.forEach { try check_flag(fade.get($0, missing: false), "\(place).\($0)") }
   }

   private mutating func check_warp(_ raw: Json, _ place: String) throws
   {
      guard let warp = raw.object else
      {
         throw DocumentError("\(place): an object")
      }

      try FieldChecks.check_keys(warp, FieldFormat.WARP_KEYS, place)

      for (key, usual, other) in FieldFormat.WARP_CHOICES
      {
         guard let value = warp.get(key, missing: .string(usual)).text, [usual, other].contains(value) else
         {
            throw DocumentError("\(place).\(key): \"\(usual)\" or \"\(other)\"")
         }
      }

      for (key, is_condition) in FieldFormat.WARP_LISTS
      {
         guard let items = warp.get(key, missing: []).array?.items else
         {
            throw DocumentError("\(place).\(key): a list")
         }

         for (index, hook) in items.enumerated()
         {
            try note_plain(hook, is_condition: is_condition, "\(place).\(key)[\(index)]")
         }
      }

      try check_load_frames(warp, place)
      try check_arrival(warp, place)
   }

   private mutating func check_load_frames(_ warp: JsonObject, _ place: String) throws
   {
      let count = warp.get(FieldFormat.LOAD_FRAMES, missing: 0)
      try FieldChecks.check_number(count, 0...FieldFormat.BYTE_MAX, "\(place).load_frames")

      guard let hooks = warp.get(FieldFormat.ON_LOAD_FRAME, missing: [:]).object else
      {
         throw DocumentError("\(place).on_load_frame: an object of frame numbers")
      }

      for (key, hook) in hooks.entries
      {
         let here = "\(place).on_load_frame[\(key)]"

         guard let frame = Int(key), key.allSatisfy(\.isNumber), 1 <= frame, frame <= count.integer ?? 0 else
         {
            throw DocumentError("\(here): a covered frame, 1 to load_frames (\(count.words))")
         }

         try note_plain(hook, is_condition: false, here)
      }
   }

   private mutating func check_arrival(_ warp: JsonObject, _ place: String) throws
   {
      let arrive_with = warp.get(FieldFormat.ARRIVE_WITH, missing: .string(FieldFormat.ARRIVE_ENGINE))

      if arrive_with.text != FieldFormat.ARRIVE_ENGINE
      {
         try note_plain(arrive_with, is_condition: false, "\(place).arrive_with")
      }

      if !warp[FieldFormat.FADE_IN].is_null
      {
         guard let fade_in = warp.child(FieldFormat.FADE_IN),
               Set(fade_in.keys) == [FieldFormat.WHEN, FieldFormat.FADE_IN_STEP] else
         {
            throw DocumentError("\(place).fade_in: {\"when\": \"hook_if:NAME\", \"step\": N}")
         }

         try note_plain(fade_in[FieldFormat.WHEN], is_condition: true, "\(place).fade_in.when")
         try FieldChecks.check_number(fade_in[FieldFormat.FADE_IN_STEP], 1...FieldFormat.FADE_FULL,
                                      "\(place).fade_in.step")
      }

      if !warp[FieldFormat.EXIT_HOOK].is_null
      {
         try note_plain(warp[FieldFormat.EXIT_HOOK], is_condition: true, "\(place).exit_hook")
      }

      try FieldChecks.check_flag(warp.get(FieldFormat.FIELD_RUNS, missing: false), "\(place).field_runs")

      if !warp[FieldFormat.STARTING].is_null
      {
         try note(warp[FieldFormat.STARTING], .warp_start, "\(place).starting")
      }
   }

   // -- steps and scripts --------------------------------------------------------------------------------------------

   private mutating func check_steps(_ raw: Json, _ place: String) throws
   {
      guard let steps = raw.object, steps.has(FieldFormat.ORDER),
            steps.keys.allSatisfy([FieldFormat.ORDER, FieldFormat.NO_STEP].contains) else
      {
         throw DocumentError("\(place): {\"order\": [...], \"no_step_on\": [...]}")
      }

      guard let order = steps[FieldFormat.ORDER].array?.items, !order.isEmpty else
      {
         throw DocumentError("\(place).order: a non-empty list")
      }

      var names: [String] = []

      for (index, item) in order.enumerated()
      {
         let here = "\(place).order[\(index)]"

         if let plain = item.text, FieldFormat.STEP_ITEMS.contains(plain)
         {
            names.append(plain)
         }
         else if let hooked = item.object, hooked.count == 1,
                 let (key, kind) = FieldFormat.STEP_HOOKS.first(where: { hooked.has($0.0) })
         {
            try note(hooked[key], kind, here)
            names.append(key)
         }
         else
         {
            throw DocumentError("\(here): one of \(FieldFormat.STEP_ITEMS.joined(separator: ", ")), or " +
                                "{\"on_step\" | \"check\" | \"event\": HOOK}")
         }
      }

      let may_repeat = FieldFormat.STEP_HOOKS.map(\.0).filter { $0 != FieldFormat.EVENT }

      if let twice = names.first(where: { name in
         !may_repeat.contains(name) && names.filter { $0 == name }.count > 1
      })
      {
         throw DocumentError("\(place).order: \(JsonText.repr(twice)) more than once")
      }

      guard names.contains(FieldFormat.EVENT) else
      {
         throw DocumentError("\(place).order: \"event\" exactly once (the field's event is taken there)")
      }

      guard let kinds = steps.get(FieldFormat.NO_STEP, missing: []).array?.items,
            kinds.allSatisfy({ $0.text.map(FieldFormat.BEHAVIORS.contains) == true }) else
      {
         throw DocumentError("\(place).no_step_on: a list of \(FieldFormat.BEHAVIORS.joined(separator: ", "))")
      }
   }

   private mutating func check_scripts(_ raw: Json, _ place: String) throws
   {
      guard let scripts = raw.object, scripts.keys.allSatisfy(FieldFormat.SCRIPT_KEYS.contains) else
      {
         throw DocumentError("\(place): an object of \(FieldFormat.SCRIPT_KEYS.joined(separator: ", "))")
      }

      if scripts.has("start")
      {
         try note(scripts["start"], .script_start, "\(place).start")
      }

      if scripts.has("end")
      {
         try note(scripts["end"], .script_end, "\(place).end")
      }

      if scripts.has("stop")
      {
         try note_plain(scripts["stop"], is_condition: true, "\(place).stop")
      }

      if scripts.has(FieldFormat.RELEASE)
      {
         try note_plain(scripts[FieldFormat.RELEASE], is_condition: false, "\(place).release")
      }

      try FieldChecks.check_flag(scripts.get(FieldFormat.SPOTTERS_STOP, missing: false), "\(place).spotters_stop")
   }

   private mutating func check_cells(_ raw: Json, _ place: String) throws
   {
      let known = FieldFormat.CELL_HOOKS.map(\.0)

      guard let cells = raw.object, cells.keys.allSatisfy(known.contains) else
      {
         throw DocumentError("\(place): an object of \(known.joined(separator: ", "))")
      }

      for (key, kind) in FieldFormat.CELL_HOOKS where cells.has(key)
      {
         try note(cells[key], kind, "\(place).\(key)")
      }
   }
}
