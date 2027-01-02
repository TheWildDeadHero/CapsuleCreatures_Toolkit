/// Changes of the parameters and of the entries' values.
extension Bestiary
{
   // -- parameters ---------------------------------------------------------------------------------------------------

   /// The settings a parameter of a kind may give, by name.
   public static func settings(of kind: String) throws -> [String] { try settings(of: .string(kind)) }

   /// The settings of a kind as a manifest gives it, which may be no text.
   private static func settings(of given: Json) throws -> [String]
   {
      guard let kind = given.text, BestiaryFormat.KINDS.contains(kind) else
      {
         throw DocumentError("unknown parameter kind \(JsonText.repr(given)) (kinds: " +
                             "\(BestiaryFormat.KINDS.joined(separator: ", ")))")
      }

      let own = BestiaryFormat.ValueKind(rawValue: kind)?.settings ?? BestiaryFormat.LIST_SETTINGS
      return (own + ["storage", "default"]).sorted()
   }

   private static func check(_ settings: [String], of kind: Json) throws
   {
      let allowed = try Bestiary.settings(of: kind)
      let unknown = settings.filter { !allowed.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("a \(kind.words) parameter has no \(unknown.joined(separator: ", ")) (it takes: " +
                             "\(allowed.joined(separator: ", ")))")
      }
   }

   /// Adds a field every entry has.
   public func add_parameter(_ name: String, _ kind: String, _ settings: [(String, Json)] = [],
                             at place: Int? = nil) throws
   {
      let name = try Bestiary.clean(name, "parameter")

      guard !parameter_names.contains(name) else
      {
         throw DocumentError("there is a parameter \(JsonText.repr(name)) already")
      }

      try Bestiary.check(settings.map(\.0), of: .string(kind))
      let made = JsonObject([("name", .string(name)), ("kind", .string(kind))] + settings)
      try change("Add parameter \(name)") { data in
         _ = Bestiary.insert(.object(made), data.array_or_new("parameters"), at: place)
      }
   }

   /// Removes a parameter with every entry's value of it.
   /// - Returns: how many values went.
   @discardableResult
   public func remove_parameter(_ name: String) throws -> Int
   {
      _ = try parameter(name)
      return try change("Remove parameter \(name)") { data in
         Bestiary.remove(name, from: "parameters", data)
         Bestiary.drop_subject(data, name)
         return Bestiary.drop_values(data, name)
      }
   }

   /// Renames a parameter; the entries' values, the reveal rules and the research tasks follow.
   /// - Returns: how many values did.
   @discardableResult
   public func rename_parameter(_ old: String, to new: String) throws -> Int
   {
      let new = try Bestiary.clean(new, "parameter")
      _ = try parameter(old)

      guard new != old else
      {
         return 0
      }

      guard !parameter_names.contains(new) else
      {
         throw DocumentError("there is a parameter \(JsonText.repr(new)) already")
      }

      return try change("Rename parameter \(old)") { data in
         try parameter(old)["name"] = .string(new)
         let followed = Bestiary.rename_values(data, old, to: new)
         Bestiary.rename_subject(data, old, to: new)
         return followed
      }
   }

   /// Moves a parameter up or down: its id follows the order.
   @discardableResult
   public func move_parameter(_ name: String, by delta: Int) throws -> Int
   {
      _ = try parameter(name)
      return try move(name, in: "parameters", by: delta, "Move parameter \(name)")
   }

   /// Changes a parameter's kind or settings. Another kind starts from its own defaults; only the storage stays.
   /// - Parameters:
   ///   - kind: its new kind, or nil.
   ///   - settings: new values; one of null goes.
   ///   - clears_values: whether every entry's value goes: those that don't fit any more refuse the change.
   /// - Returns: how many values went.
   @discardableResult
   public func set_parameter(_ name: String, kind: String? = nil, _ settings: [(String, Json)] = [],
                             clears_values: Bool = false) throws -> Int
   {
      let old_kind = try parameter(name)["kind"]
      let new_kind = kind.flatMap { $0.isEmpty ? nil : .string($0) } ?? old_kind
      try Bestiary.check(settings.filter { !$0.1.is_null }.map(\.0), of: new_kind)
      return try change("Parameter \(name)") { data in
         let parameter = try parameter(name)

         if new_kind != old_kind
         {
            parameter.keys.filter { !["name", "kind", "storage"].contains($0) }.forEach(parameter.remove)
            parameter["kind"] = new_kind
         }

         for (key, value) in settings
         {
            if value.is_null
            {
               parameter.remove(key)
            }
            else
            {
               parameter[key] = value
            }
         }

         return clears_values ? Bestiary.drop_values(data, name) : 0
      }
   }

   // -- values -------------------------------------------------------------------------------------------------------

   /// Sets an entry's value of a parameter; null: it takes the default.
   public func set_value(_ key: String, _ name: String, _ value: Json) throws
   {
      _ = try entry(key)
      _ = try parameter(name)
      try change("\(key) \(name)") { data in
         let values = Bestiary.values(of: data)

         guard !value.is_null else
         {
            values.child(key)?.remove(name)
            Bestiary.tidy(data, key)
            return
         }

         values.child_or_new(key)[name] = value
      }
   }

   /// An entry's value as a table shows it: its own, else the default in parentheses.
   public func shown_value(_ key: String, _ name: String) throws -> String
   {
      let parameter = try parameter(name)
      let given = values(key)[name]

      guard given.is_null else
      {
         return BestiaryText.format(parameter, given)
      }

      let normal = parameter["default"]
      return normal.is_null ? "" : "(\(BestiaryText.format(parameter, normal)))"
   }
}
