/// The number fields a game gives its species, and their passive slots (parts of the engine's
/// tools/battlec/content.py).
public enum SpeciesFields
{
   public static let MAX_SPECIES_FIELDS = 16
   public static let MAX_SPECIES_FIELD_BITS = 31

   private static let FIELD_KEYS: Set = ["name", "width", "default", "values"]
   private static let SLOT_KEYS: Set = ["name", "rolled"]

   /// A field every species has.
   public struct Field
   {
      public let name: String

      /// Its bits, and its highest value.
      public let width: Int
      public let max: Int

      /// Names of its values, from 0 on.
      public let values: [String]

      public let `default`: Int
   }

   /// A place for a passive.
   public struct PassiveSlot
   {
      public let name: String

      /// Whether a new creature may get this slot's passive by chance.
      public let rolled: Bool
   }

   /// The slot of a game that names none.
   public static let DEFAULT_PASSIVE_SLOTS = [PassiveSlot(name: "passive", rolled: DEFAULT_ROLLED)]

   /// A slot's `rolled` when it says nothing.
   public static let DEFAULT_ROLLED = true

   /// The slots of a game that names none, as a manifest would list them.
   static var default_passive_slots: JsonArray
   {
      return JsonArray(DEFAULT_PASSIVE_SLOTS.map { ["name": .string($0.name), "rolled": .bool($0.rolled)] })
   }

   /// Reads the species' fields.
   static func fields(_ value: Json, _ where_: String) throws -> [Field]
   {
      let place = "\(where_): species_fields"

      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_SPECIES_FIELDS else
      {
         throw ManifestError("\(place): a list of at most \(MAX_SPECIES_FIELDS) fields")
      }

      var found: [Field] = []

      for (index, value) in entries.items.enumerated()
      {
         found.append(try field(value, found, "\(place)[\(index)]"))
      }

      return found
   }

   private static func field(_ value: Json, _ before: [Field], _ where_: String) throws -> Field
   {
      let entry = try BattleChecks.keys(value, FIELD_KEYS, where_)

      guard let name = entry.text("name"), BattleChecks.is_lower_name(name) else
      {
         throw ManifestError("\(where_).name: a lower-case identifier, got \(JsonText.repr(entry["name"]))")
      }

      guard !before.contains(where: { $0.name == name }) else
      {
         throw ManifestError("\(where_).name: \(JsonText.repr(name)) declared twice")
      }

      let width = try BattleChecks.integer(entry["width"], 1, MAX_SPECIES_FIELD_BITS, "\(where_).width")
      let top = (1 << width) - 1

      guard let values = entry.get("values", missing: []).array, values.texts.count == values.count,
            values.texts.allSatisfy(BattleChecks.is_lower_name) else
      {
         throw ManifestError("\(where_).values: a list of lower-case identifiers (value 0 first)")
      }

      guard Set(values.texts).count == values.count else
      {
         throw ManifestError("\(where_).values: a name is given twice")
      }

      guard values.count <= top + 1 else
      {
         throw ManifestError("\(where_).values: \(values.count) names do not fit \(width) bits")
      }

      let given = try field_value(entry.get("default", missing: 0), name, values.texts, "\(where_).default")
      return Field(name: name, width: width, max: top, values: values.texts,
                   default: try BattleChecks.integer(given, 0, top, "\(where_).default"))
   }

   /// A field's value as a number: one of its values' names stands for its place.
   static func field_value(_ value: Json, _ field: String, _ names: [String], _ where_: String) throws -> Json
   {
      guard let name = value.text else
      {
         return value
      }

      guard let index = names.firstIndex(of: name) else
      {
         let known = names.isEmpty ? "it names no values" : BattleChecks.listed(names)
         throw ManifestError("\(where_): \(JsonText.repr(name)) is not a value of \(JsonText.repr(field)) (\(known))")
      }

      return .int(index)
   }

   /// Reads the passive slots.
   static func passive_slots(_ value: Json, limit: Int, _ where_: String) throws -> [PassiveSlot]
   {
      let place = "\(where_): passive_slots"

      guard !value.is_null else
      {
         return DEFAULT_PASSIVE_SLOTS
      }

      guard let entries = value.array, (1...limit).contains(entries.count) else
      {
         throw ManifestError("\(place): a list of 1 to \(limit) passive slots (this platform's engine holds \(limit))")
      }

      var found: [PassiveSlot] = []

      for (index, value) in entries.items.enumerated()
      {
         let entry_place = "\(place)[\(index)]"
         let entry = try BattleChecks.keys(value, SLOT_KEYS, entry_place)

         guard let name = entry.text("name"), BattleChecks.is_lower_name(name) else
         {
            throw ManifestError("\(entry_place).name: a lower-case identifier, got \(JsonText.repr(entry["name"]))")
         }

         guard !found.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(entry_place): passive slot \(JsonText.repr(name)) is declared twice")
         }

         found.append(PassiveSlot(name: name,
                                  rolled: try BattleChecks.flag(entry, "rolled", DEFAULT_ROLLED, entry_place)))
      }

      return found
   }

   /// The number of a creature's passive slot, given by number or name.
   static func passive_slot(_ value: Json, _ slots: [PassiveSlot], _ where_: String) throws -> Int
   {
      let names = slots.map(\.name)

      guard let name = value.text else
      {
         return try BattleChecks.integer(value, 0, names.count - 1, where_)
      }

      guard let index = names.firstIndex(of: name) else
      {
         throw ManifestError("\(where_): one of the passive slots \(BattleChecks.listed(names)), got " +
                             JsonText.repr(name))
      }

      return index
   }
}
