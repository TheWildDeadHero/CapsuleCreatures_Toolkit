/// Changes of the entries and of the dexes that number them.
extension Bestiary
{
   private static let NEW_ENTRY = "entry"
   private static let FIRST_SUFFIX = 2
   private static let KEY_SEPARATOR: Character = "_"

   // -- shared by every kind of change -------------------------------------------------------------------------------

   /// A name without spaces around it; an empty one is refused.
   static func clean(_ name: String, _ what: String) throws -> String
   {
      guard !name.trimmed.isEmpty else
      {
         throw DocumentError("a \(what) needs a name")
      }

      return name.trimmed
   }

   /// Inserts into a list, at its end without a place.
   /// - Returns: where it is.
   @discardableResult
   static func insert(_ value: Json, _ list: JsonArray, at place: Int?) -> Int
   {
      let at = place.map { max(0, min($0, list.count)) } ?? list.count
      list.items.insert(value, at: at)
      return at
   }

   /// Moves a named object of a list up or down; at an end it stays.
   /// - Returns: where it is.
   func move(_ name: String, in list: String, by delta: Int, key: String = "name", _ label: String) throws -> Int
   {
      let listed = data.objects(list)
      let from = listed.firstIndex { $0.text(key) == name } ?? 0
      let to = from + delta

      guard listed.indices.contains(to) else
      {
         return from
      }

      try change(label) { $0.array(list)?.items.swapAt(from, to) }
      return to
   }

   /// Removes an object from a list by its name.
   static func remove(_ name: String, from list: String, _ data: JsonObject, key: String = "name")
   {
      data.array(list)?.items.removeAll { $0.object?.text(key) == name }
   }

   /// The manifest's values; made when missing.
   static func values(of data: JsonObject) -> JsonObject { data.child_or_new("values") }

   /// Drops an entry's values when none is left.
   static func tidy(_ data: JsonObject, _ key: String)
   {
      let values = values(of: data)

      if values.has(key), !values[key].is_truthy
      {
         values.remove(key)
      }
   }

   /// Takes a name out of every entry's values.
   /// - Returns: how many had it.
   static func drop_values(_ data: JsonObject, _ name: String) -> Int
   {
      let values = values(of: data)
      var dropped = 0

      for key in values.keys
      {
         if let given = values.child(key), given.has(name)
         {
            given.remove(name)
            dropped += 1
         }

         tidy(data, key)
      }

      return dropped
   }

   /// Renames a parameter or a function in every entry's values.
   /// - Returns: how many had it.
   static func rename_values(_ data: JsonObject, _ old: String, to new: String) -> Int
   {
      let given = values(of: data).entries.compactMap { $1.object }.filter { $0.has(old) }

      for own in given
      {
         // A value that already has the new name counts, at the place of the first of the two.
         let before = own.entries.map { $0 }
         own.keys.forEach(own.remove)
         before.forEach { own[$0 == old ? new : $0] = $1 }
      }

      return given.count
   }

   static func is_all(_ entries: Json) -> Bool { entries.is_null || entries.text == BestiaryFormat.ALL_ENTRIES }

   // -- entries ------------------------------------------------------------------------------------------------------

   /// An entry key made from a species' name: lower case, "_" for other characters, and none of those taken.
   public static func key(for species: String, taken: [String]) -> String
   {
      let letters = species.lowercased().unicodeScalars.map { scalar -> Character in
         let is_plain = ("a"..."z").contains(scalar) || ("0"..."9").contains(scalar)
         return is_plain ? Character(scalar) : KEY_SEPARATOR
      }
      let words = String(letters).split(separator: KEY_SEPARATOR).joined(separator: String(KEY_SEPARATOR))
      var base = words.isEmpty ? NEW_ENTRY : words

      if base.first?.isNumber == true
      {
         base = "\(NEW_ENTRY)_\(base)"
      }

      guard taken.contains(base) else
      {
         return base
      }

      var suffix = FIRST_SUFFIX

      while taken.contains("\(base)_\(suffix)")
      {
         suffix += 1
      }

      return "\(base)_\(suffix)"
   }

   /// The objects that may list entries by key: the dexes and the research tasks.
   private static func listing_entries(_ data: JsonObject) -> [JsonObject]
   {
      return (data.objects("dexes") + tasks(of: data)).filter { $0.array("entries") != nil }
   }

   /// Adds an entry. A dex of every entry numbers it at once, one with its own list does not.
   /// - Returns: its place.
   @discardableResult
   public func add_entry(_ key: String, species: String? = nil, at place: Int? = nil) throws -> Int
   {
      let key = try Bestiary.clean(key, "entry")

      guard !entry_keys.contains(key) else
      {
         throw DocumentError("there is an entry \(JsonText.repr(key)) already")
      }

      return try change("Add entry \(key)") { data in
         let entry = JsonObject([("key", .string(key))])

         if let species, !species.isEmpty
         {
            entry["species"] = .string(species)
         }

         return Bestiary.insert(.object(entry), data.array_or_new("entries"), at: place)
      }
   }

   /// Removes an entry with its values and its place in the dexes and research tasks.
   public func remove_entry(_ key: String) throws
   {
      _ = try entry(key)
      try change("Remove entry \(key)") { data in
         Bestiary.remove(key, from: "entries", data, key: "key")
         Bestiary.listing_entries(data).forEach { owner in
            owner.array("entries")?.items.removeAll { $0.text == key }
         }
         Bestiary.values(of: data).remove(key)
      }
   }

   /// Moves an entry up or down: its number, also in every dex of all entries.
   @discardableResult
   public func move_entry(_ key: String, by delta: Int) throws -> Int
   {
      _ = try entry(key)
      return try move(key, in: "entries", by: delta, key: "key", "Move entry \(key)")
   }

   /// Renames an entry; its dexes, research tasks and values follow.
   public func rename_entry(_ key: String, to new_key: String) throws
   {
      _ = try entry(key)
      let new_key = try Bestiary.clean(new_key, "entry")

      guard new_key == key || !entry_keys.contains(new_key) else
      {
         throw DocumentError("there is an entry \(JsonText.repr(new_key)) already")
      }

      try change("Entry \(key)") { data in
         guard new_key != key else
         {
            return
         }

         try entry(key)["key"] = .string(new_key)

         for listed in Bestiary.listing_entries(data).compactMap({ $0.array("entries") })
         {
            listed.items = listed.items.map { $0.text == key ? .string(new_key) : $0 }
         }

         Bestiary.values(of: data).rename(key, to: new_key)
      }
   }

   /// Sets an entry's species; nil: none.
   public func set_species(_ key: String, _ species: String?) throws
   {
      _ = try entry(key)
      try change("Entry \(key)") { _ in
         let entry = try entry(key)

         if let species
         {
            entry["species"] = .string(species)
         }
         else
         {
            entry.remove("species")
         }
      }
   }

   /// Adds an entry for every species of the battle data that has none, in its order.
   /// - Returns: their keys.
   @discardableResult
   public func fill_entries() throws -> [String]
   {
      let used = Set(entries.compactMap { $0.text("species") })
      let missing = try species_names().filter { !used.contains($0) }

      guard !missing.isEmpty else
      {
         return []
      }

      return try change("Fill entries from the species") { data in
         var taken = entry_keys
         let known = taken.count

         for species in missing
         {
            taken.append(Bestiary.key(for: species, taken: taken))
            data.array_or_new("entries").append(["key": .string(taken[taken.count - 1]), "species": .string(species)])
         }

         return Array(taken.dropFirst(known))
      }
   }

   // -- dexes --------------------------------------------------------------------------------------------------------

   private func refuse_known_dex(_ name: String, _ known: [JsonObject]) throws
   {
      if known.contains(where: { $0.text("name") == name })
      {
         throw DocumentError("there is a dex \(JsonText.repr(name)) already")
      }
   }

   private static func listed(_ entries: [String]?) -> Json
   {
      return entries.map(Json.strings) ?? .string(BestiaryFormat.ALL_ENTRIES)
   }

   /// - Parameter entries: the entries it numbers, in its order; nil: every entry.
   public func add_dex(_ name: String, _ entries: [String]? = nil) throws
   {
      let name = try Bestiary.clean(name, "dex")
      try change("Add dex \(name)") { data in
         if !data.has("dexes")
         {
            // The compiler's default one, written out.
            data["dexes"] = [["name": .string(BestiaryCreation.DEX), "entries": Bestiary.listed(nil)]]
         }

         try refuse_known_dex(name, data.objects("dexes"))
         data.array("dexes")?.append(["name": .string(name), "entries": Bestiary.listed(entries)])
      }
   }

   public func remove_dex(_ name: String) throws
   {
      _ = try dex(name)
      try change("Remove dex \(name)") { Bestiary.remove(name, from: "dexes", $0) }
   }

   public func rename_dex(_ old: String, to new: String) throws
   {
      let new = try Bestiary.clean(new, "dex")
      _ = try dex(old)

      if new != old
      {
         try refuse_known_dex(new, dexes)
      }

      try change("Rename dex \(old)") { _ in try dex(old)["name"] = .string(new) }
   }

   /// Moves a dex up or down: dex numbers follow the order.
   @discardableResult
   public func move_dex(_ name: String, by delta: Int) throws -> Int
   {
      _ = try dex(name)
      return try move(name, in: "dexes", by: delta, "Move dex \(name)")
   }

   /// Sets the entries a dex numbers, in its order; nil: every entry.
   public func set_dex(_ name: String, _ entries: [String]?) throws
   {
      try set_dex(name, to: Bestiary.listed(entries))
   }

   private func set_dex(_ name: String, to entries: Json) throws
   {
      _ = try dex(name)
      try change("Dex \(name)") { _ in try dex(name)["entries"] = entries }
   }

   /// What a dex's list holds: also what is no entry, so that an edit leaves it in place.
   private func dex_list(_ name: String) throws -> [Json]
   {
      return try dex(name).array("entries")?.items ?? dex_entries(name).map(Json.string)
   }

   /// Adds an entry to a dex. A dex of every entry gets its own list first, where the entry moves.
   public func add_to_dex(_ name: String, _ key: String, at place: Int? = nil) throws
   {
      _ = try entry(key)
      var listed = try dex_list(name)

      if try !Bestiary.is_all(dex(name)["entries"]), listed.contains(where: { $0.text == key })
      {
         throw DocumentError("dex \(name) numbers \(key) already")
      }

      listed.removeAll { $0.text == key }
      listed.insert(.string(key), at: place.map { max(0, min($0, listed.count)) } ?? listed.count)
      try set_dex(name, to: .array(JsonArray(listed)))
   }

   private func place(_ key: String, _ listed: [Json], in dex: String) throws -> Int
   {
      guard let place = listed.firstIndex(where: { $0.text == key }) else
      {
         throw DocumentError("dex \(dex) does not number \(key)")
      }

      return place
   }

   public func remove_from_dex(_ name: String, _ key: String) throws
   {
      let listed = try dex_list(name)
      _ = try place(key, listed, in: name)
      try set_dex(name, to: .array(JsonArray(listed.filter { $0.text != key })))
   }

   /// Moves an entry up or down a dex's order.
   @discardableResult
   public func move_in_dex(_ name: String, _ key: String, by delta: Int) throws -> Int
   {
      var listed = try dex_list(name)
      let from = try place(key, listed, in: name)

      guard listed.indices.contains(from + delta) else
      {
         return from
      }

      listed.swapAt(from, from + delta)
      try set_dex(name, to: .array(JsonArray(listed)))
      return from + delta
   }
}
