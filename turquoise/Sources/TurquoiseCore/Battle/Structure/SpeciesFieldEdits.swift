/// The number fields the game gives its species (Structure > Species fields), and each species' values. Changes run
/// inside `BattleProject.edit`.
public enum SpeciesFieldEdits
{
   static let FIELDS_KEY = "species_fields"
   private static let SPECIES_KEY = "species"
   private static let OWN_KEY = "fields"
   private static let NAME_KEY = "name"
   private static let WIDTH_KEY = "width"
   private static let DEFAULT_KEY = "default"
   private static let VALUES_KEY = "values"
   private static let PROPERTIES = [WIDTH_KEY, DEFAULT_KEY]
   private static let LOGIC_LISTS = [FIELDS_KEY]
   private static let RENAME_LABEL = "Rename species field"

   public static let MAX_FIELDS = SpeciesFields.MAX_SPECIES_FIELDS
   public static let MAX_WIDTH = SpeciesFields.MAX_SPECIES_FIELD_BITS

   // -- reading ------------------------------------------------------------------------------------------------------

   /// A field as given, with the default filled in.
   struct Field
   {
      let name: String
      let width: Json
      let max: Int
      let `default`: Json
      let default_stated: Bool
      let values: [String]
      let entry: JsonObject
   }

   /// The highest value a field of a width holds.
   public static func top(of width: Json) -> Int
   {
      let bits = width.integer.flatMap { (1...MAX_WIDTH).contains($0) ? $0 : nil } ?? MAX_WIDTH
      return (1 << bits) - 1
   }

   /// Whether the structure states species fields.
   public static func is_stated(_ project: BattleProject) -> Bool { project.data_of(FIELDS_KEY).has(FIELDS_KEY) }

   static func fields(_ project: BattleProject) -> [Field]
   {
      return project.rows(FIELDS_KEY).compactMap { entry in
         entry.text(NAME_KEY).map {
            Field(name: $0, width: entry[WIDTH_KEY], max: top(of: entry[WIDTH_KEY]),
                  default: entry.get(DEFAULT_KEY, missing: .int(0)), default_stated: entry.has(DEFAULT_KEY),
                  values: entry.array(VALUES_KEY)?.texts ?? [], entry: entry)
         }
      }
   }

   public static func names(_ project: BattleProject) -> [String] { project.names_of(FIELDS_KEY) }

   private static func field(_ project: BattleProject, _ name: String) throws -> Field
   {
      guard let field = fields(project).first(where: { $0.name == name }) else
      {
         throw DocumentError("no species field \(JsonText.repr(name)) " +
                             "(fields: \(BattleEditing.listed(names(project))))")
      }

      return field
   }

   private static func species(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      guard let species = project.rows(SPECIES_KEY).first(where: { $0.text(NAME_KEY) == name }) else
      {
         throw DocumentError("no species \(JsonText.repr(name))")
      }

      return species
   }

   /// The species with a value of their own for a field.
   private static func owners(_ project: BattleProject, _ name: String) -> [(species: JsonObject, own: JsonObject)]
   {
      return project.rows(SPECIES_KEY).compactMap { species in
         species.child(OWN_KEY).flatMap { $0.has(name) ? (species, $0) : nil }
      }
   }

   /// The species with a value of their own for a field, in words.
   public static func users(_ project: BattleProject, _ name: String) -> [String]
   {
      return owners(project, name).map { "species \($0.species[NAME_KEY].words)" }
   }

   private static func logic_readers(_ project: BattleProject, _ name: String) throws -> [String]
   {
      return LogicReferences.per_owner(try LogicReferences.follow(project, LOGIC_LISTS, name, to: nil))
   }

   /// What reads a field: the derived values of new records, the effect logic and the combination methods.
   public static func readers(_ project: BattleProject, _ name: String) throws -> [String]
   {
      return ProgressionEdits.field_readers(project, name) + (try logic_readers(project, name)) +
             CombineReferences.follow_species_field(project.merged(), name, to: nil)
   }

   /// A field as the page shows it.
   public struct Row
   {
      public let index: Int
      public let name: String

      /// Its bits, its highest value, and the value of a species that gives none.
      public let width: Json
      public let max: Int
      public let `default`: Json
      public let default_stated: Bool

      /// How many species have a value of their own, and what reads the field.
      public let species: Int
      public let readers: [String]

      /// The names of its values, from 0 on.
      public let values: [String]
   }

   public static func rows(_ project: BattleProject) throws -> [Row]
   {
      return try fields(project).enumerated().map { index, field in
         Row(index: index, name: field.name, width: field.width, max: field.max, default: field.default,
             default_stated: field.default_stated, species: owners(project, field.name).count,
             readers: try readers(project, field.name), values: field.values)
      }
   }

   /// A species' value of a field.
   public struct Value
   {
      public let name: String
      public let value: Json

      /// Whether the species gives it, else the field's default counts.
      public let own: Bool

      public let max: Int
      public let `default`: Json
      public let values: [String]
   }

   /// A species' value of every field.
   public static func values(_ project: BattleProject, of name: String) throws -> [Value]
   {
      let own = try species(project, name).child(OWN_KEY) ?? JsonObject()

      return fields(project).map {
         Value(name: $0.name, value: own.get($0.name, missing: $0.default), own: own.has($0.name), max: $0.max,
               default: $0.default, values: $0.values)
      }
   }

   /// What is wrong with the fields, or nil.
   public static func problem(_ project: BattleProject) -> String?
   {
      do
      {
         _ = try compiled(project)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   private static func compiled(_ project: BattleProject) throws -> [SpeciesFields.Field]
   {
      return try project.compiled_species_fields(BattleProject.STRUCTURE_PLACE)
   }

   // -- checking -----------------------------------------------------------------------------------------------------

   private static func keeping<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      return try project.guarded(by: { try compiled(project) }, change)
   }

   private static func check_name(_ project: BattleProject, _ given: String, current: String? = nil) throws -> String
   {
      let name = given.trimmed

      guard BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a species field's name is a lower-case identifier (got \(JsonText.repr(name)))")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a species field \(JsonText.repr(name))")
      }

      return name
   }

   private static func check_width(_ value: Json) throws
   {
      guard let width = value.integer, (1...MAX_WIDTH).contains(width) else
      {
         throw DocumentError("a species field is 1 to \(MAX_WIDTH) bits wide, got \(JsonText.repr(value))")
      }
   }

   /// Refuses a number a field does not hold; the engine checks a value's name.
   private static func check_value(_ value: Json, _ width: Json, _ what: String) throws
   {
      let top = top(of: width)

      guard value.text != nil || value.integer.map((0...top).contains) == true else
      {
         throw DocumentError("\(what): 0 to \(top) (\(width.words) bits), got \(JsonText.repr(value))")
      }
   }

   private static func check_value_name(_ value: String, _ values: [String], _ name: String) throws
   {
      guard values.contains(value) else
      {
         throw DocumentError("\(JsonText.repr(value)) is not a value of \(JsonText.repr(name)) " +
                             "(\(BattleEditing.listed(values, none: "none named")))")
      }
   }

   // -- the fields ---------------------------------------------------------------------------------------------------

   /// Adds a field; every species then has its default. Answers its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ given: String, width: Int, default: Int? = nil,
                          at index: Int? = nil) throws -> Int
   {
      let name = try check_name(project, given)
      try check_width(.int(width))
      let count = names(project).count

      guard count < MAX_FIELDS else
      {
         throw DocumentError("at most \(MAX_FIELDS) species fields (the engine's limit)")
      }

      let entry = JsonObject([(NAME_KEY, .string(name)), (WIDTH_KEY, .int(width))])

      if let `default`
      {
         try check_value(.int(`default`), .int(width), "\(name) default")
         entry[DEFAULT_KEY] = .int(`default`)
      }

      let place = BattleEditing.place(index, in: count)

      try keeping(project) {
         project.data_of(FIELDS_KEY).array_or_new(FIELDS_KEY).items.insert(.object(entry), at: place)
      }

      return place
   }

   private static func check_unread(_ project: BattleProject, _ name: String) throws
   {
      let shown = "species field \(JsonText.repr(name))"
      let data = project.merged()

      let uses = [
         ("is read by the derived expression of ", ProgressionEdits.field_readers(project, name)),
         ("is read by effect logic: ", try logic_readers(project, name)),
         ("is read by the field rules: ", FieldReferences.follow_species_field(data, name, to: nil)),
         ("is read by the combination methods: ", CombineReferences.follow_species_field(data, name, to: nil)),
         ("is named by ", EggReferences.follow_species_field(data, name, to: nil))]

      if let (how, readers) = uses.first(where: { !$0.1.isEmpty })
      {
         throw DocumentError("\(shown) \(how)\(BattleChecks.listed(readers))")
      }
   }

   /// Removes a field nothing reads, and every species' value of it. Answers the species that had one.
   @discardableResult
   public static func remove(_ project: BattleProject, _ name: String) throws -> [String]
   {
      let entry = try field(project, name).entry
      try check_unread(project, name)
      let lost = users(project, name)

      try keeping(project) {
         for (species, own) in owners(project, name)
         {
            own.remove(name)

            if own.count == 0
            {
               species.remove(OWN_KEY)
            }
         }

         project.data_of(FIELDS_KEY).array(FIELDS_KEY)?.items.removeAll { $0.object === entry }
      }

      return lost
   }

   /// Renames a field; everything that reads it follows.
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws
   {
      let entry = try field(project, old).entry
      let new = try check_name(project, given, current: old)

      guard new != old else
      {
         return
      }

      try keeping(project) {
         owners(project, old).forEach { $0.own.rename_in_place(old, to: new) }
         entry[NAME_KEY] = .string(new)
         _ = try LogicReferences.follow(project, LOGIC_LISTS, old, to: new, RENAME_LABEL)

         let data = project.merged()
         _ = FieldReferences.follow_species_field(data, old, to: new)
         _ = CombineReferences.follow_species_field(data, old, to: new)
         _ = EggReferences.follow_species_field(data, old, to: new)
         ProgressionEdits.rename_field(project, old, to: new)
         RecruitEdits.follow_field(data, old, to: new)
         TrainingEdits.follow_field(data, old, to: new)
      }
   }

   /// Moves a field up or down the list. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      let entry = try field(project, name).entry

      guard let list = project.data_of(FIELDS_KEY).array(FIELDS_KEY),
            let from = list.items.firstIndex(where: { $0.object === entry }),
            list.items.indices.contains(from + delta) else
      {
         return false
      }

      try keeping(project) { list.items.insert(list.items.remove(at: from), at: from + delta) }
      return true
   }

   /// Changes a field's entry; says whether it is another one now.
   private static func change(_ project: BattleProject, _ entry: JsonObject, _ key: String,
                              _ value: Json?) throws -> Bool
   {
      let before = Json.object(entry.copy())
      try keeping(project) { entry.set(key, value) }
      return .object(entry) != before
   }

   /// Sets a field's width or default (null: 0 again). A width some value no longer fits in is refused.
   @discardableResult
   public static func set(_ project: BattleProject, _ name: String, _ key: String, _ value: Json) throws -> Bool
   {
      guard PROPERTIES.contains(key) else
      {
         throw DocumentError("unknown species field property \(JsonText.repr(key)) " +
                             "(properties: \(BattleChecks.listed(PROPERTIES)); the name: rename)")
      }

      let field = try field(project, name)

      if key == WIDTH_KEY
      {
         guard !value.is_null else
         {
            throw DocumentError("a species field needs a width (1-\(MAX_WIDTH) bits)")
         }

         try check_width(value)
         try check_value(field.default, value, "\(name) default")

         for (species, own) in owners(project, name)
         {
            try check_value(own[name], value, "species \(species[NAME_KEY].words) \(name)")
         }
      }
      else if let word = value.text
      {
         try check_value_name(word, field.values, name)
      }
      else if !value.is_null
      {
         try check_value(value, field.width, "\(name) default")
      }

      let is_unstated = value.is_null || key == DEFAULT_KEY && value == .int(0)
      return try change(project, field.entry, key, is_unstated ? .none : .some(value))
   }

   // -- the values ---------------------------------------------------------------------------------------------------

   /// Sets a species' value of a field. Null, or the field's default, leaves the species without its own.
   @discardableResult
   public static func set_value(_ project: BattleProject, _ species_name: String, _ name: String,
                                _ value: Json) throws -> Bool
   {
      let field = try field(project, name)

      if let word = value.text
      {
         try check_value_name(word, field.values, name)
      }
      else if !value.is_null
      {
         try check_value(value, field.width, "species \(species_name) \(name)")
      }

      let species = try species(project, species_name)
      let before = species[OWN_KEY].copy()

      try keeping(project) {
         let own = species.child(OWN_KEY) ?? JsonObject()
         own.set(name, value.is_null || value == field.default ? .none : .some(value))
         species.set(OWN_KEY, own.count == 0 ? .none : .some(.object(own)))
      }

      return species[OWN_KEY] != before
   }

   /// Names a field's values, from 0 on; an empty list for none.
   @discardableResult
   public static func set_values(_ project: BattleProject, _ name: String, _ values: [String]) throws -> Bool
   {
      return try change(project, try field(project, name).entry, VALUES_KEY,
                        values.isEmpty ? .none : .some(.strings(values)))
   }

   /// Renames one of a field's values; the species, the default and the combination methods with it follow.
   public static func rename_value(_ project: BattleProject, _ name: String, _ old: String, to given: String) throws
   {
      let field = try field(project, name)
      let new = given.trimmed
      try check_value_name(old, field.values, name)

      guard !new.isEmpty, new == old || !field.values.contains(new) else
      {
         throw DocumentError("a value name of its own, got \(JsonText.repr(new))")
      }

      try keeping(project) {
         field.entry[VALUES_KEY] = .strings(field.values.map { $0 == old ? new : $0 })

         if field.entry.text(DEFAULT_KEY) == old
         {
            field.entry[DEFAULT_KEY] = .string(new)
         }

         for (_, own) in owners(project, name) where own.text(name) == old
         {
            own[name] = .string(new)
         }

         _ = CombineReferences.follow_field_value(project.merged(), field: name, old, to: new)
      }
   }
}
