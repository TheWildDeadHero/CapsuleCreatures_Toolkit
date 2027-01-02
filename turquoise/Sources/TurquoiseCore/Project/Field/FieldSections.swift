/// Changes of a profile's fade, warp, scripts and input. What says the same as the engine does by itself is left out of
/// the file.
enum FieldSections
{
   /// The step a stepped fade starts with: the usual one of handheld games.
   private static let NEW_DELTA = 2

   /// The name of a hook as it is typed, checked.
   private static func name(_ typed: String) throws -> String
   {
      let name = typed.trimmed

      guard !name.isEmpty, !name.contains(":"), !name.contains(where: \.isWhitespace) else
      {
         throw DocumentError("\(JsonText.repr(typed)): a hook is named by a plain function name")
      }

      return name
   }

   /// Runs a change of one of the profile's objects; an empty one leaves the file.
   private static func change(_ data: JsonObject, _ key: String, _ work: (JsonObject) throws -> Void) throws
   {
      let section = data.child(key) ?? JsonObject()
      data[key] = .object(section)
      try work(section)

      if section.count == 0
      {
         data.remove(key)
      }
   }

   private static func set(_ section: JsonObject, _ key: String, _ value: Json?)
   {
      if let value
      {
         section[key] = value
      }
      else
      {
         section.remove(key)
      }
   }

   private static func hook(_ prefix: String, _ typed: String?) throws -> Json?
   {
      return try typed.flatMap { $0.isEmpty ? nil : .string(prefix + (try name($0))) }
   }

   // -- the fade -----------------------------------------------------------------------------------------------------

   /// - Parameter style: nil: the engine's own fade.
   static func set_fade_style(_ data: JsonObject, _ style: String?) throws
   {
      guard let style else
      {
         return data.remove(FieldFormat.FADE)
      }

      guard FieldFormat.FADE_KEYS[style] != nil else
      {
         throw DocumentError("a fade's style is one of linear, stepped")
      }

      if data.child(FieldFormat.FADE)?.text(FieldFormat.STYLE) != style
      {
         let fade = JsonObject([(FieldFormat.STYLE, .string(style))])
         set(fade, FieldFormat.DELTA, style == FieldFormat.STEPPED ? .int(NEW_DELTA) : .none)
         data[FieldFormat.FADE] = .object(fade)
      }
   }

   /// Sets one of the fade's numbers or switches.
   static func set_fade_value(_ data: JsonObject, _ key: String, _ value: Json) throws
   {
      guard let fade = data.child(FieldFormat.FADE) else
      {
         throw DocumentError("choose the fade's style first")
      }

      let style = fade.text(FieldFormat.STYLE) ?? "None"

      guard key != FieldFormat.STYLE, FieldFormat.FADE_KEYS[style]?.contains(key) == true else
      {
         throw DocumentError("a \(style) fade has no \(JsonText.repr(key))")
      }

      set(fade, key, key == FieldFormat.DELTA || value.is_truthy ? value : .none)
   }

   // -- the warp -----------------------------------------------------------------------------------------------------

   static func set_warp_choice(_ data: JsonObject, _ key: String, _ value: String) throws
   {
      let choice = FieldFormat.WARP_CHOICES.first { $0.0 == key }

      guard let choice, [choice.1, choice.2].contains(value) else
      {
         let known = choice.map { "\($0.1), \($0.2)" } ?? ""
         throw DocumentError("\(JsonText.repr(key)) is one of \(known)")
      }

      try change(data, FieldFormat.WARP) { set($0, key, value == choice.1 ? nil : .string(value)) }
   }

   /// Sets one of the warp's lists of hooks, in order.
   static func set_warp_hooks(_ data: JsonObject, _ key: String, _ names: [String]) throws
   {
      guard let (_, is_condition) = FieldFormat.WARP_LISTS.first(where: { $0.0 == key }) else
      {
         throw DocumentError("the warp has no hook list \(JsonText.repr(key))")
      }

      let prefix = is_condition ? FieldFormat.HOOK_CONDITION : FieldFormat.HOOK
      let hooks = try names.map { prefix + (try name($0)) }
      try change(data, FieldFormat.WARP) { set($0, key, hooks.isEmpty ? nil : .strings(hooks)) }
   }

   /// Sets what loads the destination, or the game's own way out.
   static func set_warp_hook(_ data: JsonObject, _ key: String, _ name: String?) throws
   {
      let prefixes = [FieldFormat.ARRIVE_WITH: FieldFormat.HOOK, FieldFormat.EXIT_HOOK: FieldFormat.HOOK_CONDITION]

      guard let prefix = prefixes[key] else
      {
         throw DocumentError("the warp has no hook \(JsonText.repr(key))")
      }

      try change(data, FieldFormat.WARP) { set($0, key, try hook(prefix, name)) }
   }

   /// Sets how many frames the screen stays covered before the destination loads.
   static func set_load_frames(_ data: JsonObject, _ frames: Int) throws
   {
      guard (0...FieldFormat.BYTE_MAX).contains(frames) else
      {
         throw DocumentError("load frames: 0 to \(FieldFormat.BYTE_MAX)")
      }

      try change(data, FieldFormat.WARP)
      { warp in
         let used = (warp.child(FieldFormat.ON_LOAD_FRAME)?.keys ?? []).compactMap { Int($0) }.filter { $0 > frames }

         if let last = used.max()
         {
            throw DocumentError("covered frame \(last) has a hook: clear it first")
         }

         set(warp, FieldFormat.LOAD_FRAMES, frames > 0 ? .int(frames) : .none)
      }
   }

   /// Sets the hook of one of the covered frames, which count from 1.
   static func set_load_frame_hook(_ data: JsonObject, _ frame: Int, _ name: String?) throws
   {
      try change(data, FieldFormat.WARP)
      { warp in
         let frames = warp.integer(FieldFormat.LOAD_FRAMES) ?? 0

         guard frame >= 1, frame <= frames else
         {
            throw DocumentError("a covered frame is 1 to the load frames (\(frames))")
         }

         try change(warp, FieldFormat.ON_LOAD_FRAME) { set($0, String(frame), try hook(FieldFormat.HOOK, name)) }

         if let hooks = warp.child(FieldFormat.ON_LOAD_FRAME)
         {
            let sorted = hooks.entries.sorted { (Int($0.0) ?? 0) < (Int($1.0) ?? 0) }
            warp[FieldFormat.ON_LOAD_FRAME] = .object(JsonObject(sorted.map { ($0.0, $0.1) }))
         }
      }
   }

   static func set_field_runs(_ data: JsonObject, _ runs: Bool) throws
   {
      try change(data, FieldFormat.WARP) { set($0, FieldFormat.FIELD_RUNS, runs ? true : .none) }
   }

   /// Sets the slow fade-in: while the game's condition holds, it goes by a number of levels a frame.
   static func set_fade_in(_ data: JsonObject, _ name: String?, _ step: Int) throws
   {
      try change(data, FieldFormat.WARP)
      { warp in
         guard let name, !name.isEmpty else
         {
            return warp.remove(FieldFormat.FADE_IN)
         }

         guard (1...FieldFormat.FADE_FULL).contains(step) else
         {
            throw DocumentError("the slow fade-in's step: 1 to \(FieldFormat.FADE_FULL)")
         }

         warp[FieldFormat.FADE_IN] = ["when": .string(FieldFormat.HOOK_CONDITION + (try self.name(name))),
                                      "step": .int(step)]
      }
   }

   /// Sets the hook that is told of each warp a script or a warp slot starts.
   static func set_warp_start(_ data: JsonObject, _ name: String?) throws
   {
      try change(data, FieldFormat.WARP)
      {
         set($0, FieldFormat.STARTING, try hook(FieldFormat.Hook.warp_start.prefix, name))
      }
   }

   // -- scripts and input --------------------------------------------------------------------------------------------

   /// The hooks of the scripts on maps with how a profile writes them.
   static let SCRIPT_HOOKS = [("start", FieldFormat.Hook.script_start.prefix),
                              ("end", FieldFormat.Hook.script_end.prefix),
                              ("stop", FieldFormat.HOOK_CONDITION),
                              (FieldFormat.RELEASE, FieldFormat.HOOK)]

   static func set_script_hook(_ data: JsonObject, _ key: String, _ name: String?) throws
   {
      guard let (_, prefix) = SCRIPT_HOOKS.first(where: { $0.0 == key }) else
      {
         throw DocumentError("the scripts have no hook \(JsonText.repr(key)) in the engine in use")
      }

      try change(data, FieldFormat.SCRIPTS) { set($0, key, try hook(prefix, name)) }
   }

   /// Sets the hook that translates the game's ids in a script's map edits.
   static func set_cell_hook(_ data: JsonObject, _ key: String, _ name: String?) throws
   {
      guard let (_, kind) = FieldFormat.CELL_HOOKS.first(where: { $0.0 == key }) else
      {
         throw DocumentError("the map edits have no hook \(JsonText.repr(key))")
      }

      try change(data, FieldFormat.CELLS) { set($0, key, try hook(kind.prefix, name)) }
   }

   /// Whether the end of a spotter's script stops its group from spotting.
   static func set_spotters_stop(_ data: JsonObject, _ stops: Bool) throws
   {
      try change(data, FieldFormat.SCRIPTS) { set($0, FieldFormat.SPOTTERS_STOP, stops ? true : .none) }
   }

   /// Sets the hook that gives the walker's input.
   static func set_intent(_ data: JsonObject, _ name: String?) throws
   {
      set(data, FieldFormat.INTENT, try hook(FieldFormat.Hook.intent.prefix, name))
   }
}
