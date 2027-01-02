/// A list of values a combination's result inherits by choice, such as the best genes.
public struct CombineList
{
   public static let MAX_LISTS = 4
   public static let MIN_LIST_ELEMENTS = 2
   public static let MAX_LIST_ELEMENTS = 16
   public static let LIST_ENTRIES = ["values", "places"]
   public static let LIST_NAMES = ["numbers", "texts", "moves", "passives", "items", "species", "types"]
   public static let OWN_NAMES = "texts"
   public static let MAX_LIST_NAMES = 64
   public static let MAX_LIST_BITS = 16
   private static let NO_ROLE = 0xFF
   private static let KEYS: Set = ["role", "entries", "amounts", "from", "limit", "chooser", "fill", "amount", "names"]

   public let role: String
   public let rid: Int
   public let count: Int

   /// Whether the role holds values or a number per place.
   public let entries: String
   public let amounts: String?
   public let amounts_rid: Int

   /// The highest amount.
   public let top: Int
   public let from: String?
   public let from_slot: Int
   public let limit: Int
   public let chooser: String
   public let fill: Bool

   /// The expression of an entry's amount.
   public let amount: Int
   public let name_kind: String
   public let names: [String]
   public let codes: [[Int]]

   /// Whether its entries are places.
   var is_by_place: Bool { entries == CombineList.LIST_ENTRIES[1] }

   /// The roles that can be inherited as lists, with their elements.
   static func counts(_ layout: RecordLayout) -> OrderedMap<String, Int>
   {
      return OrderedMap((RecordRoleTable.PER_STAT_ROLES + layout.custom.map(\.name)).compactMap { name in
         guard let shape = layout.role_info(name), (MIN_LIST_ELEMENTS...MAX_LIST_ELEMENTS).contains(shape.count),
               shape.width <= MAX_LIST_BITS else
         {
            return nil
         }

         return (name, shape.count)
      })
   }

   /// Reads a method's lists.
   static func lists(_ value: Json, _ record: CombineRecord, _ scope: inout CombineScope,
                     _ reader: inout CombineMethod.Reader, _ where_: String) throws -> [CombineList]
   {
      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_LISTS else
      {
         throw ManifestError("\(where_): a list of at most \(MAX_LISTS) lists")
      }

      var used: Set<String> = []

      return try entries.items.enumerated().map {
         try CombineList($1, record, &used, &scope, &reader, "\(where_)[\($0)]")
      }
   }

   private init(_ value: Json, _ record: CombineRecord, _ used: inout Set<String>, _ scope: inout CombineScope,
                _ reader: inout CombineMethod.Reader, _ where_: String) throws
   {
      let entry = try BattleChecks.keys(value, CombineList.KEYS, where_)
      let layout = reader.layout
      let entries = try CombineList.roles(entry, layout, where_)
      let role = entry.text("role")!
      let amounts = entry.text("amounts")
      let own = Set([role, amounts].compactMap { $0 })

      guard own.isDisjoint(with: used) else
      {
         throw ManifestError("\(where_): \(BattleChecks.listed(own.intersection(used).sorted())) is in another list " +
                             "of the method already")
      }

      used.formUnion(own)
      let is_by_place = entries == CombineList.LIST_ENTRIES[1]
      let shape = layout.role_info(role)!
      let role_top = layout.role_max_value(role)
      let top = is_by_place ? role_top : amounts.map(layout.role_max_value) ?? 1
      let places = record.places
      let from = entry.text("from")

      guard entry["from"].is_null || from.map(places.contains) ?? false else
      {
         let known = places.is_empty ? "none" : BattleChecks.listed(places.keys)
         throw ManifestError("\(where_).from: a slot role of the method that takes a record (\(known))")
      }

      let choosers = CombineMoves.CHOOSERS

      guard let chooser = entry.get("chooser", missing: .string(choosers[0])).text, choosers.contains(chooser) else
      {
         throw ManifestError("\(where_).chooser: one of \(BattleChecks.listed(choosers))")
      }

      fill = try BattleChecks.flag(entry, "fill", true, where_)

      if entry["amount"].is_null
      {
         amount = CombineExpressions.NO_EXPR
      }
      else
      {
         try scope.set_entry(values: is_by_place ? ValueRange(0, shape.count - 1) : ValueRange(1, role_top), top: top)
         amount = try reader.expressions.add(entry["amount"], scope, .entry, owner: "\(record.name) \(role) amount",
                                             "\(where_).amount")
      }

      let is_per_stat = RecordRoleTable.PER_STAT_ROLES.contains(role)
      (name_kind, names, codes) = try CombineList.names(entry["names"], is_per_stat ? reader.stats : [],
                                                        places: is_by_place ? shape.count : nil, reader.texts,
                                                        "\(where_).names")
      limit = try BattleChecks.integer(entry.get("limit", missing: .int(shape.count)), 1, shape.count,
                                       "\(where_).limit")
      (self.role, rid, count, self.entries) = (role, shape.id, shape.count, entries)
      (self.amounts, self.top, self.from, self.chooser) = (amounts, top, from, chooser)
      amounts_rid = amounts.flatMap { layout.role_info($0)?.id } ?? CombineList.NO_ROLE
      from_slot = from.flatMap { places[$0] } ?? CombineMoves.ANY_INPUT
   }

   /// Checks a list's roles; the result says what its entries are.
   private static func roles(_ entry: JsonObject, _ layout: RecordLayout, _ where_: String) throws -> String
   {
      let counts = self.counts(layout)
      let own = layout.custom.map(\.name)

      guard let role = entry.text("role"), let count = counts[role] else
      {
         let known = counts.is_empty ? "the layout has none" : BattleChecks.listed(counts.keys)
         throw ManifestError("\(where_).role: a stored per-stat or custom role of \(MIN_LIST_ELEMENTS) to " +
                             "\(MAX_LIST_ELEMENTS) elements of at most \(MAX_LIST_BITS) bits (\(known))")
      }

      let is_own = own.contains(role)

      guard let entries = entry.get("entries", missing: .string(LIST_ENTRIES[is_own ? 0 : 1])).text,
            LIST_ENTRIES.contains(entries), is_own || entries == LIST_ENTRIES[1] else
      {
         throw ManifestError("\(where_).entries: one of \(BattleChecks.listed(LIST_ENTRIES)) (a per-stat role: " +
                             "\(LIST_ENTRIES[1]))")
      }

      guard !entry["amounts"].is_null else
      {
         return entries
      }

      guard entries == LIST_ENTRIES[0] else
      {
         throw ManifestError("\(where_).amounts: the places are amounts themselves; only a list of values has " +
                             "amounts beside it")
      }

      guard let amounts = entry.text("amounts"), amounts != role, own.contains(amounts), counts[amounts] == count else
      {
         throw ManifestError("\(where_).amounts: another custom role of \(count) elements")
      }

      return entries
   }

   /// What a list's entries are called.
   private static func names(_ value: Json, _ stats: [BattleStats.Stat], places: Int?, _ texts: BattleTexts,
                             _ where_: String) throws -> (String, [String], [[Int]])
   {
      guard !value.is_null else
      {
         return stats.isEmpty ? (LIST_NAMES[0], [], []) : (OWN_NAMES, stats.map(\.name), stats.map(\.label))
      }

      let words = LIST_NAMES.filter { $0 != OWN_NAMES }

      if let word = value.text, words.contains(word)
      {
         return (word, [], [])
      }

      guard let given = value.array, (1...MAX_LIST_NAMES).contains(given.count), given.texts.count == given.count,
            given.texts.allSatisfy({ (1...CombineRecord.MAX_LABEL_CHARS).contains($0.unicodeScalars.count) }) else
      {
         throw ManifestError("\(where_): one of \(BattleChecks.listed(words)), or a list of 1 to \(MAX_LIST_NAMES) " +
                             "texts of at most \(CombineRecord.MAX_LABEL_CHARS) characters")
      }

      guard places == nil || given.count == places else
      {
         throw ManifestError("\(where_): a name for each of the \(places!) places")
      }

      return (OWN_NAMES, given.texts, try given.items.enumerated().map { try texts.text($1, "\(where_)[\($0)]") })
   }
}
