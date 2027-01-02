/// The checks after the player moved: their order, and the ground where a step does not count as one.
enum FieldSteps
{
   struct Item: Equatable
   {
      let name: String

      /// The game's function, or nil: the engine's own check.
      let hook: String?
   }

   static func order(_ data: JsonObject) -> [Item]
   {
      guard let steps = data.child(FieldFormat.STEPS) else
      {
         return FieldFormat.STEP_DEFAULT.map { Item(name: $0, hook: nil) }
      }

      return (steps[FieldFormat.ORDER].array?.items ?? []).compactMap { item in
         item.text.map { Item(name: $0, hook: nil) } ?? item.object.flatMap { hooked in
            hooked.count == 1 ? Item(name: hooked.keys[0], hook: FieldFormat.bare(hooked[hooked.keys[0]]) ?? "") : nil
         }
      }
   }

   static func no_step_on(_ data: JsonObject) -> [String]
   {
      return data.child(FieldFormat.STEPS)?.texts(FieldFormat.NO_STEP) ?? []
   }

   private static func write(_ data: JsonObject, _ order: [Item], _ kinds: [String]) throws
   {
      let hooked = FieldFormat.STEP_HOOKS
      let written = try order.map { item -> Json in
         if item.hook == nil, FieldFormat.STEP_ITEMS.contains(item.name)
         {
            return .string(item.name)
         }

         guard let hook = item.hook, let (_, kind) = hooked.first(where: { $0.0 == item.name }) else
         {
            throw DocumentError("\(JsonText.repr(item.name)): one of " +
                                "\(FieldFormat.STEP_ITEMS.joined(separator: ", ")), or " +
                                "\(hooked.map(\.0).joined(separator: ", ")) with a hook")
         }

         let name = hook.trimmed

         guard !name.isEmpty, !name.contains(":"), !name.contains(where: \.isWhitespace) else
         {
            throw DocumentError("\(JsonText.repr(hook)): a hook is named by a plain function name")
         }

         return .object(JsonObject([(item.name, .string(kind.prefix + name))]))
      }

      guard kinds.allSatisfy(FieldFormat.BEHAVIORS.contains) else
      {
         throw DocumentError("no_step_on: one of \(FieldFormat.BEHAVIORS.joined(separator: ", "))")
      }

      if kinds.isEmpty, written.map(\.text) == FieldFormat.STEP_DEFAULT
      {
         return data.remove(FieldFormat.STEPS)
      }

      let steps = JsonObject([(FieldFormat.ORDER, .array(JsonArray(written)))])

      if !kinds.isEmpty
      {
         steps[FieldFormat.NO_STEP] = .strings(FieldFormat.BEHAVIORS.filter(kinds.contains))
      }

      data[FieldFormat.STEPS] = .object(steps)
   }

   /// Adds a check at the end. The field's event is there exactly once, so adding one replaces it in its place.
   /// - Returns: its place.
   static func add(_ data: JsonObject, _ item: Item) throws -> Int
   {
      var order = order(data)

      if item.name == FieldFormat.EVENT, let place = order.firstIndex(where: { $0.name == FieldFormat.EVENT })
      {
         order[place] = item
         try write(data, order, no_step_on(data))
         return place
      }

      guard item.hook != nil || !order.contains(where: { $0.name == item.name }) else
      {
         throw DocumentError("\(JsonText.repr(item.name)) is already in the step events")
      }

      try write(data, order + [item], no_step_on(data))
      return order.count
   }

   static func remove(_ data: JsonObject, _ place: Int) throws
   {
      var order = order(data)

      guard order.indices.contains(place) else
      {
         throw DocumentError("no step item \(place + 1)")
      }

      guard order[place].name != FieldFormat.EVENT else
      {
         throw DocumentError("the field's event is taken exactly once: move it, or give it a hook")
      }

      order.remove(at: place)
      try write(data, order, no_step_on(data))
   }

   /// - Returns: the check's place afterwards.
   static func move(_ data: JsonObject, _ place: Int, by step: Int) throws -> Int
   {
      var order = order(data)

      guard order.indices.contains(place), order.indices.contains(place + step) else
      {
         return place
      }

      order.swapAt(place, place + step)
      try write(data, order, no_step_on(data))
      return place + step
   }

   static func set_no_step_on(_ data: JsonObject, _ kinds: [String]) throws { try write(data, order(data), kinds) }
}
