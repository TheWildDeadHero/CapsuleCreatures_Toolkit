/// Changes of the areas: named groups of the world's maps.
extension Bestiary
{
   private static let OVERRIDE_LISTS = ["add", "remove"]

   /// The parameters whose values name areas.
   private var area_parameters: [JsonObject]
   {
      let area = BestiaryFormat.ValueKind.area.rawValue
      return parameters.filter {
         $0.text("kind") == area || ($0.text("kind") == BestiaryFormat.LIST && $0.text("of") == area)
      }
   }

   private static func names(_ value: Json, _ name: String) -> Bool
   {
      return value.text == name || value.array?.items.contains { $0.text == name } == true
   }

   public func add_area(_ name: String, _ maps: [String] = []) throws
   {
      let name = try Bestiary.clean(name, "area")

      guard !area_names.contains(name) else
      {
         throw DocumentError("there is an area \(JsonText.repr(name)) already")
      }

      try change("Add area \(name)") {
         $0.array_or_new("areas").append(["name": .string(name), "maps": .strings(maps)])
      }
   }

   /// The values and defaults that name an area.
   private func users(of area: String) -> [String]
   {
      let named = area_parameters
      let values = data.child("values")?.entries.map { $0 } ?? []
      let used = values.flatMap { key, given in
         Bestiary.names(named).filter { Bestiary.names(given.object?[$0] ?? .null, area) }.map { "\(key) \($0)" }
      }
      return used + named.filter { Bestiary.names($0["default"], area) }.map { "parameter \($0["name"].words) default" }
   }

   /// Removes an area. The habitat overrides drop it; a value that names it refuses.
   public func remove_area(_ name: String) throws
   {
      _ = try area(name)
      let users = users(of: name)

      guard users.isEmpty else
      {
         throw DocumentError("area \(JsonText.repr(name)) is still used by: \(users.joined(separator: ", "))")
      }

      let habitat = function_name(.habitat)
      try change("Remove area \(name)") { data in
         Bestiary.remove(name, from: "areas", data)
         let values = Bestiary.values(of: data)

         for key in values.keys
         {
            if let habitat, let given = values.child(key)?.child(habitat)
            {
               for list in Bestiary.OVERRIDE_LISTS
               {
                  given.array(list)?.items.removeAll { $0.text == name }
               }

               Bestiary.tidy_override(data, key, habitat)
            }
         }
      }
   }

   /// Renames an area; the values of area parameters, their defaults and the habitat overrides follow.
   /// - Returns: how many places did.
   @discardableResult
   public func rename_area(_ old: String, to new: String) throws -> Int
   {
      let new = try Bestiary.clean(new, "area")
      _ = try area(old)

      guard new != old else
      {
         return 0
      }

      guard !area_names.contains(new) else
      {
         throw DocumentError("there is an area \(JsonText.repr(new)) already")
      }

      let habitat = function_name(.habitat)
      return try change("Rename area \(old)") { data in
         var followed = 0

         func swap(_ owner: JsonObject, _ key: String)
         {
            guard Bestiary.names(owner[key], old) else
            {
               return
            }

            followed += 1
            owner[key] = owner.array(key).map { list in
               .array(JsonArray(list.items.map { $0.text == old ? .string(new) : $0 }))
            } ?? .string(new)
         }

         try area(old)["name"] = .string(new)
         let named = area_parameters
         named.forEach { swap($0, "default") }

         for given in Bestiary.values(of: data).entries.compactMap({ $1.object })
         {
            Bestiary.names(named).forEach { swap(given, $0) }

            if let change = habitat.flatMap({ given.child($0) })
            {
               Bestiary.OVERRIDE_LISTS.forEach { swap(change, $0) }
            }
         }

         return followed
      }
   }

   /// Moves an area up or down: its id follows the order.
   @discardableResult
   public func move_area(_ name: String, by delta: Int) throws -> Int
   {
      _ = try area(name)
      return try move(name, in: "areas", by: delta, "Move area \(name)")
   }

   public func set_area_maps(_ name: String, _ maps: [String]) throws
   {
      _ = try area(name)
      try change("Area \(name) maps") { _ in try area(name)["maps"] = .strings(maps.distinct()) }
   }

   /// Puts a map in an area or takes it out.
   public func set_area_map(_ name: String, _ map: String, _ is_in: Bool) throws
   {
      let maps = try area(name).texts("maps")
      try set_area_maps(name, is_in ? maps + [map] : maps.filter { $0 != map })
   }
}
