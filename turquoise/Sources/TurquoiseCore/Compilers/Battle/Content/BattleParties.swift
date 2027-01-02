/// A battle's parties and their members (parts of the engine's tools/battlec/content.py).
public enum BattleParties
{
   public static let DEFAULT_RANK = 1
   public static let MAX_PARTY_ITEMS = 4

   private static let NO_ESCAPE_FLAG = 2
   private static let KEYS: Set = ["name", "presenters", "reward", "rank", "escape", "ai", "members", "items"]
   private static let MEMBER_KEYS: Set = ["species", "level", "moves", "item", "passive", "genes", "trait"]

   /// A creature of a party.
   public struct Member
   {
      public let species: Int
      public let item: Int
      public let moves: [Int]
      public let level: Int
      public let passive: Int
      public let genes: Int
      public let trait: Int
   }

   /// A party.
   public struct Party
   {
      public let name: [Int]
      public let members: [Member]
      public let presenters: [Int]
      public let reward: Int

      /// Its opponent profile, by name and number.
      public let ai: String
      public let ai_profile: Int

      public let rank: Int
      public let flags: Int
      public let items: [Int]
      public let item_names: [String]
   }

   /// What the parties' checks read.
   struct Context
   {
      let species: [BattleSpecies.Species]
      let moves: BattleNames
      let items: BattleNames
      let traits: BattleNames
      let presenters: BattleNames
      let rules: BattleRules
      let gene_max: Int
      let layout: RecordLayout
      let passive_slots: [SpeciesFields.PassiveSlot]
      let profiles: BattleAi.Profiles
      let texts: BattleTexts
   }

   /// Reads the parties.
   static func parties(_ entries: [Json], _ context: Context, _ where_: String) throws -> [Party]
   {
      return try entries.enumerated().map { index, value in
         let name = value.object.map { $0["name"].words } ?? ""
         return try party(value, context, "\(where_): parties[\(index)] (\(name))")
      }
   }

   private static func padded(_ values: [Int], _ count: Int, with none: Int) -> [Int]
   {
      return values + Array(repeating: none, count: count - values.count)
   }

   private static func party(_ value: Json, _ context: Context, _ where_: String) throws -> Party
   {
      let entry = try BattleChecks.keys(value, KEYS, where_)
      let members = try entry.sequence("members", where_).enumerated().map {
         try member($1, context, "\(where_).members[\($0)]")
      }

      guard members.count <= context.layout.party_size else
      {
         throw ManifestError("\(where_).members: at most \(context.layout.party_size) creatures (the layout's " +
                             "party_size)")
      }

      let profile = try BattleAi.party_profile(entry["ai"], context.profiles, where_)
      let most = BattlePresenters.MAX_PRESENTERS

      guard let shown = entry.get("presenters", missing: []).array, shown.count <= most else
      {
         throw ManifestError("\(where_).presenters: at most \(most) presenter names")
      }

      guard Set(shown.texts).count == shown.texts.count else
      {
         throw ManifestError("\(where_).presenters: a presenter is listed twice")
      }

      let presenters = try shown.items.map { try context.presenters.number($0, "\(where_).presenters") }
      let escape = try BattleChecks.flag(entry, "escape", true, where_)

      guard let items = entry.get("items", missing: []).array, items.count <= MAX_PARTY_ITEMS else
      {
         throw ManifestError("\(where_).items: at most \(MAX_PARTY_ITEMS) item names")
      }

      let item_ids = try items.items.map { try context.items.number($0, "\(where_).items") }

      return Party(name: try context.texts.text(entry["name"], "\(where_).name"), members: members,
                   presenters: padded(presenters, most, with: BattleChecks.NONE8),
                   reward: try BattleChecks.integer(entry.get("reward", missing: 0), 0, BattleChecks.U16_MAX,
                                                    "\(where_).reward"),
                   ai: context.profiles.names[profile], ai_profile: profile,
                   rank: try BattleChecks.integer(entry.get("rank", missing: .int(DEFAULT_RANK)), 0,
                                                  context.rules.rank_max, "\(where_).rank"),
                   flags: escape ? 0 : NO_ESCAPE_FLAG, items: padded(item_ids, MAX_PARTY_ITEMS, with: 0),
                   item_names: items.texts)
   }

   private static func member(_ value: Json, _ context: Context, _ where_: String) throws -> Member
   {
      let entry = try BattleChecks.keys(value, MEMBER_KEYS, where_)
      let most = context.layout.move_slots

      guard let moves = entry.get("moves", missing: []).array, moves.count <= most else
      {
         throw ManifestError("\(where_).moves: up to \(most) (the layout's move_slots)")
      }

      let move_ids = try moves.items.map { try context.moves.number($0, "\(where_).moves") }

      guard let species = context.species.firstIndex(where: { $0.name == entry.text("species") }) else
      {
         throw ManifestError("\(where_): unknown species \(JsonText.repr(entry["species"]))")
      }

      return Member(
         species: species,
         item: entry["item"].is_truthy ? try context.items.number(entry["item"], "\(where_).item")
                                       : BattleChecks.NONE16,
         moves: padded(move_ids, RecordRoleTable.MAX_MOVE_SLOTS, with: BattleChecks.NONE16),
         level: try BattleChecks.integer(entry["level"], 1, context.rules.level_max, "\(where_).level"),
         passive: try SpeciesFields.passive_slot(entry.get("passive", missing: 0), context.passive_slots,
                                                 "\(where_).passive"),
         genes: try BattleChecks.integer(entry.get("genes", missing: 0), 0, context.gene_max, "\(where_).genes"),
         trait: entry["trait"].is_truthy ? try context.traits.number(entry["trait"], "\(where_).trait") : 0)
   }
}
