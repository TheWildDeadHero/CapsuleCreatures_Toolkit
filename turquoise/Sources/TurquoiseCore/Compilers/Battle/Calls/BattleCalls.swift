/// The contact lists and the ways to call a contact of a battle (the engine's tools/battlec/call.py).
public struct BattleCalls
{
   private static let LIST_KEY_PREFIX = "call_list:"
   private static let METHOD_KEY_PREFIX = "call_method:"

   /// Most contacts of one list.
   public static let MAX_CAPACITY = 254

   /// The creature that is called and the party member that calls (or the other way round).
   public static let RECORDS = ["callee", "caller"]

   /// What an expression reads of the call besides the creatures.
   public static let CALL_PARTS = ["calls", "contacts", "alike", "coming"]

   /// Odds are out of this by default.
   public static let DEFAULT_OUT_OF = BattleChecks.PERCENT

   /// No expression, and no step effect.
   public static let NO_EXPR = BattleChecks.NONE16
   static let NO_CHECK = BattleChecks.NONE8

   /// The flag of a method whose contact sets out.
   static let FLAG_ARRIVES = 1

   /// A contact list.
   public struct List
   {
      public let name: String
      public let label: String
      public let label_text: [Int]

      /// The number the save finds it by.
      public let key: Int

      /// Its first place among all contacts.
      public let first: Int
      public let capacity: Int
      public let accepts: Int
   }

   /// A value a call writes into a contact.
   public struct Change
   {
      public let role: Int
      public let role_name: String
      public let top: Int
      public let value: Int
   }

   /// A way to call.
   public struct Method
   {
      public let name: String
      public let label: String
      public let label_text: [Int]
      public let key: Int
      public let list: Int
      public let direction: String
      public let check: Int
      public let check_name: String?
      public let requires: Int
      public let odds: Int
      public let out_of: Int
      public let fee: Int
      public let after: Int
      public let arrive_odds: Int
      public let arrive_out_of: Int
      public let rest: Int

      /// The changes of each moment.
      public let changes: [[Change]]
      public let flags: Int
   }

   public private(set) var lists: [List] = []
   public private(set) var methods: [Method] = []
   public let scripts: JsonObject
   public private(set) var contacts = 0
   public let record_bytes: Int

   /// What the section's checks read.
   struct Context
   {
      let content: CombineScope.Content
      let layout: RecordLayout
      let steps: [FieldRules.StepEffect]
      let platform: BattlePlatform
      let refs: [FieldActions.GameReference]
      let texts: BattleTexts
   }

   /// Reads the section; nil when the structure has none. Its expressions join the methods' and the nurseries'.
   init?(_ battle: JsonObject, _ combine: inout BattleCombine, _ growth: BattleGrowth, _ context: Context,
         _ where_: String) throws
   {
      let known = try CallNames(battle, where_)

      guard !known.lists.isEmpty else
      {
         return nil
      }

      let place = "\(where_): \(CallNames.CALLS_KEY)"
      let platform = context.platform

      for (key, count, most) in [(CallNames.LISTS_KEY, known.lists.count, platform.max_call_lists),
                                 (CallNames.METHODS_KEY, known.methods.count, platform.max_call_methods)]
      {
         guard count <= most else
         {
            throw ManifestError("\(place).\(key): \(count) (at most \(most) on this platform)")
         }
      }

      if combine.scope == nil
      {
         combine.scope = CombineScope.requirement(growth.scope, context.content, context.refs)
         combine.base = BattleCombine.base_stages(growth)
      }

      scripts = known.scripts
      record_bytes = context.layout.bytes
      let scope = try BattleCalls.scope(combine, growth, context, place)
      var reader = CallReader(scope: scope, layout: context.layout, steps: context.steps, texts: context.texts,
                              expressions: combine.exprs)

      for (index, entry) in known.list_entries.enumerated()
      {
         lists.append(try reader.list(entry, first: contacts, "\(place).\(CallNames.LISTS_KEY)[\(index)]"))
         contacts += lists.last!.capacity
      }

      guard contacts <= platform.max_contacts else
      {
         throw ManifestError("\(place).\(CallNames.LISTS_KEY): \(contacts) contacts in all (at most " +
                             "\(platform.max_contacts) on this platform)")
      }

      methods = try known.method_entries.enumerated().map {
         try reader.method($1, list: known.methods[$0].list, "\(place).\(CallNames.METHODS_KEY)[\($0)]")
      }
      combine.exprs = reader.expressions

      for (key, keys) in [(CallNames.LISTS_KEY, lists.map(\.key)), (CallNames.METHODS_KEY, methods.map(\.key))]
      {
         guard Set(keys).count == keys.count else
         {
            throw ManifestError("\(place).\(key): two names have the same save key; rename one")
         }
      }
   }

   static func list_key(_ name: String) -> Int { RecordRoleTable.name_hash(LIST_KEY_PREFIX + name) }
   static func method_key(_ name: String) -> Int { RecordRoleTable.name_hash(METHOD_KEY_PREFIX + name) }

   /// What the calls' expressions read: the two creatures as a method over them has them, and the call.
   private static func scope(_ combine: BattleCombine, _ growth: BattleGrowth, _ context: Context,
                             _ where_: String) throws -> CombineScope
   {
      var made = try CombineScope(roles: RECORDS, records: Array(RECORDS.indices), fewest: 1, growth.scope,
                                  record: combine.scope!, context.content, where_)

      for (part, top) in zip(CALL_PARTS, [BattleChecks.U16_MAX, MAX_CAPACITY, MAX_CAPACITY, MAX_CAPACITY])
      {
         try made.add(part, ValueRange(0, top))
      }

      return made
   }
}
