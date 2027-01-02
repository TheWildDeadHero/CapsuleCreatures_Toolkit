/// Changes of the functions, of an entry's habitat, and of the spawn-rarity tiers.
extension Bestiary
{
   // -- functions ----------------------------------------------------------------------------------------------------

   /// Adds something the engine computes for every entry.
   public func add_function(_ name: String, kind: String = "habitat") throws
   {
      let name = try Bestiary.clean(name, "function")
      let made = JsonObject([("name", .string(name)), ("kind", .string(kind))])

      switch BestiaryFormat.FunctionKind(rawValue: kind)
      {
         case .reveal:
            made["rules"] = []

         case .research:
            made["tasks"] = []
            made["levels"] = []

         case .habitat, .held_items, nil:
            break
      }

      try change("Add function \(name)") { $0.array_or_new("functions").append(.object(made)) }
   }

   private func named_function(_ name: String) throws -> JsonObject
   {
      guard let found = functions.first(where: { $0.text("name") == name }) else
      {
         throw DocumentError("no function \(JsonText.repr(name))")
      }

      return found
   }

   /// Removes a function with the entries' changes of its result.
   /// - Returns: how many of those went.
   @discardableResult
   public func remove_function(_ name: String) throws -> Int
   {
      _ = try named_function(name)
      return try change("Remove function \(name)") { data in
         Bestiary.remove(name, from: "functions", data)
         Bestiary.drop_subject(data, name)
         return Bestiary.drop_values(data, name)
      }
   }

   /// Renames a function; the entries' changes of its result and the reveal rules follow.
   /// - Returns: how many entries did.
   @discardableResult
   public func rename_function(_ old: String, to new: String) throws -> Int
   {
      let new = try Bestiary.clean(new, "function")
      _ = try named_function(old)
      return try change("Rename function \(old)") { data in
         try named_function(old)["name"] = .string(new)
         Bestiary.rename_subject(data, old, to: new)
         return Bestiary.rename_values(data, old, to: new)
      }
   }

   // -- an entry's habitat -------------------------------------------------------------------------------------------

   /// How an entry's habitat differs from the one the tables give.
   public struct Override: Equatable
   {
      public var add: [String] = []
      public var remove: [String] = []
      public var is_hidden = false
   }

   private func habitat_name() throws -> String
   {
      guard let name = function_name(.habitat) else
      {
         throw DocumentError("the bestiary declares no habitat function (`bestiary PROJECT function add habitat`)")
      }

      return name
   }

   /// Drops what an override leaves empty, and the override when nothing is left.
   static func tidy_override(_ data: JsonObject, _ key: String, _ habitat: String)
   {
      guard let given = values(of: data).child(key), let change = given.child(habitat) else
      {
         return
      }

      for list in ["add", "remove"] where change.has(list) && !change[list].is_truthy
      {
         change.remove(list)
      }

      if change["hidden"].flag == false
      {
         change.remove("hidden")
      }

      if change.count == 0
      {
         given.remove(habitat)
      }

      tidy(data, key)
   }

   public func override(_ key: String) throws -> Override
   {
      let given = values(key).child(try habitat_name()) ?? JsonObject()
      return Override(add: given.texts("add"), remove: given.texts("remove"), is_hidden: given["hidden"].is_truthy)
   }

   /// Changes an entry's habitat.
   /// - Parameters:
   ///   - add: areas it gets, whatever the tables say.
   ///   - remove: areas it loses.
   ///   - clear: areas the tables decide about again.
   ///   - is_hidden: whether the game shows it as unknown; nil: as before.
   /// - Returns: the override after it.
   @discardableResult
   public func set_override(_ key: String, add: [String] = [], remove: [String] = [], clear: [String] = [],
                            is_hidden: Bool? = nil) throws -> Override
   {
      let habitat = try habitat_name()
      _ = try entry(key)
      var next = try override(key)
      try (add + remove + clear).forEach { _ = try area($0) }

      for area in add
      {
         next.remove.removeAll { $0 == area }
         next.add = (next.add + [area]).distinct()
      }

      for area in remove
      {
         next.add.removeAll { $0 == area }
         next.remove = (next.remove + [area]).distinct()
      }

      next.add.removeAll(where: clear.contains)
      next.remove.removeAll(where: clear.contains)
      next.is_hidden = is_hidden ?? next.is_hidden

      try change("\(key) habitat") { data in
         Bestiary.values(of: data).child_or_new(key)[habitat] =
            ["add": .strings(next.add), "remove": .strings(next.remove), "hidden": .bool(next.is_hidden)]
         Bestiary.tidy_override(data, key, habitat)
      }
      return try override(key)
   }

   // -- tiers --------------------------------------------------------------------------------------------------------

   private static let TIERS = "tiers"

   /// The habitat's spawn-rarity tiers, the most common first.
   public var tiers: [JsonObject] { function(.habitat)?.objects(Bestiary.TIERS) ?? [] }
   public var tier_names: [String] { Bestiary.names(tiers) }

   private func tier_place(_ name: String) throws -> Int
   {
      let names = tier_names

      guard let place = names.firstIndex(of: name) else
      {
         let known = names.isEmpty ? "none" : names.joined(separator: ", ")
         throw DocumentError("no tier \(JsonText.repr(name)) (tiers: \(known))")
      }

      return place
   }

   /// Changes the tier list; one left empty goes.
   private func change_tiers(_ label: String, _ work: (JsonArray) throws -> Void) throws
   {
      try change(label) { _ in
         guard let habitat = function(.habitat) else
         {
            return
         }

         let tiers = habitat.array_or_new(Bestiary.TIERS)
         try work(tiers)

         if tiers.count == 0
         {
            habitat.remove(Bestiary.TIERS)
         }
      }
   }

   private func refuse_known_tier(_ name: String) throws
   {
      if tier_names.contains(name)
      {
         throw DocumentError("there is a tier \(JsonText.repr(name)) already")
      }
   }

   /// - Parameters:
   ///   - least: the least share of a table it needs; below that of the tier before.
   ///   - place: nil: the end, as the rarest.
   public func add_tier(_ name: String, _ least: Json, at place: Int? = nil) throws
   {
      _ = try habitat_name()
      let name = try Bestiary.clean(name, "tier")
      try refuse_known_tier(name)
      try change_tiers("Add tier \(name)") {
         Bestiary.insert(["name": .string(name), "min": least], $0, at: place)
      }
   }

   public func remove_tier(_ name: String) throws
   {
      _ = try habitat_name()
      let place = try tier_place(name)
      try change_tiers("Remove tier \(name)") { $0.items.remove(at: place) }
   }

   /// Renames a tier or changes its least share.
   public func set_tier(_ name: String, to new_name: String? = nil, _ least: Json = .null) throws
   {
      _ = try habitat_name()
      let place = try tier_place(name)
      let new_name = try new_name.map { try Bestiary.clean($0, "tier") }

      if let new_name, new_name != name
      {
         try refuse_known_tier(new_name)
      }

      try change_tiers("Tier \(name)") { tiers in
         let tier = tiers.objects[place]
         new_name.map { tier["name"] = .string($0) }

         if !least.is_null
         {
            tier["min"] = least
         }
      }
   }

   /// Moves a tier up (more common) or down.
   @discardableResult
   public func move_tier(_ name: String, by delta: Int) throws -> Int
   {
      _ = try habitat_name()
      let from = try tier_place(name)
      let to = max(0, min(from + delta, tiers.count - 1))

      if to != from
      {
         try change_tiers("Move tier \(name)") { $0.items.insert($0.items.remove(at: from), at: to) }
      }

      return to
   }

   /// Takes every tier away.
   /// - Returns: how many went.
   @discardableResult
   public func clear_tiers() throws -> Int
   {
      _ = try habitat_name()
      let count = tiers.count

      if count > 0
      {
         try change_tiers("Clear tiers") { $0.items = [] }
      }

      return count
   }
}
