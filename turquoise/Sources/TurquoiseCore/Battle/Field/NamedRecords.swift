/// A list of named records of the structure (delayed hits, field and step effects, field actions): what adding,
/// removing, renaming and moving them have in common. Every change is refused with the engine's words when the records,
/// or the whole battle data, were right before and are not after.
struct NamedRecords
{
   static let NAME_KEY = "name"

   let key: String

   /// One of them, for messages; several are "\(singular)s".
   let singular: String

   /// What the message about a missing one calls the known ones; without it "\(singular)s".
   var known_as: String?

   /// The most the engine takes, or nil where only the compiler counts them.
   var most: Int?

   /// Compiles the records alone.
   let compile: (BattleProject) throws -> Void

   // -- reading ------------------------------------------------------------------------------------------------------

   /// The records in order; what is no record with a name is left out.
   func records(_ project: BattleProject) -> [JsonObject]
   {
      return project.rows(key).filter { $0.text(NamedRecords.NAME_KEY) != nil }
   }

   func names(_ project: BattleProject) -> [String]
   {
      return records(project).compactMap { $0.text(NamedRecords.NAME_KEY) }
   }

   func record(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let found = records(project).first(where: { $0.text(NamedRecords.NAME_KEY) == name }) else
      {
         let known = BattleEditing.listed(names(project))
         throw DocumentError("no \(singular) \(JsonText.repr(name)) (\(known_as ?? singular + "s"): \(known))")
      }

      return found
   }

   /// What is wrong with the records alone, or nil.
   func problem(_ project: BattleProject) -> String?
   {
      do
      {
         try compile(project)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   /// The effect code that names a record.
   func users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      return LogicReferences.per_owner(try LogicReferences.follow(project, [key], name, to: nil))
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard !name.isEmpty else
      {
         throw DocumentError("a \(singular) needs a name")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a \(singular) \(JsonText.repr(name))")
      }

      return name
   }

   func check_room(_ project: BattleProject) throws
   {
      if let most, records(project).count >= most
      {
         throw DocumentError("at most \(most) \(singular)s")
      }
   }

   func guarded<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      return try project.guarded(by: { try compile(project) }, change)
   }

   func insert(_ project: BattleProject, _ record: JsonObject, at index: Int?) throws
   {
      try guarded(project) {
         let list = project.data_of(key).array_or_new(key)
         list.items.insert(.object(record), at: BattleEditing.place(index, in: list.count))
      }
   }

   /// Removes a record nothing names.
   func remove(_ project: BattleProject, _ name: String, users: [String]) throws
   {
      let removed = try record(project, name)

      guard users.isEmpty else
      {
         throw DocumentError("\(singular) \(JsonText.repr(name)) is used by \(BattleChecks.listed(users))")
      }

      try guarded(project) { project.data_of(key).array_or_new(key).items.removeAll { $0.object === removed } }
   }

   /// Moves a record up or down; the engine's numbers follow the order.
   func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      let records = records(project)

      guard let index = records.firstIndex(where: { $0.text(NamedRecords.NAME_KEY) == name }) else
      {
         throw DocumentError("no \(singular) \(JsonText.repr(name))")
      }

      guard records.indices.contains(index + delta) else
      {
         return
      }

      let other = records[index + delta]

      try guarded(project) { project.data_of(key).array_or_new(key).swap(records[index], other) }
   }

   /// Writes one key of a record; without a value the engine's own counts and the key goes.
   func set(_ project: BattleProject, _ name: String, _ field: String, _ value: Json?) throws
   {
      let changed = try record(project, name)
      try guarded(project) { changed.set(field, value) }
   }

   /// Writes what menus show; the name, or nothing, is the engine's own.
   func set_label(_ project: BattleProject, _ name: String, _ given: String) throws
   {
      let label = given.trimmed

      guard label.unicodeScalars.count <= FieldRules.MAX_LABEL_CHARS else
      {
         throw DocumentError("a label is at most \(FieldRules.MAX_LABEL_CHARS) letters")
      }

      try set(project, name, "label", label.isEmpty || label == name ? .none : .some(.string(label)))
   }

   /// Writes a flag; its own value goes.
   func set_flag(_ project: BattleProject, _ name: String, _ field: String, _ value: Bool, own: Bool) throws
   {
      try set(project, name, field, value == own ? .none : .some(.bool(value)))
   }
}
