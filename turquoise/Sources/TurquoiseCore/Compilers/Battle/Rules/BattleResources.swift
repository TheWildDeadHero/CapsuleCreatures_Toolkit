/// The pools a battle keeps, such as hit points and move points, and what moves cost (the engine's
/// tools/battlec/resources.py).
public enum BattleResources
{
   public static let SCOPES = ["battler", "move"]
   static let RESOURCES_KEY = "resources"
   public static let EMPTY_RULES = ["none", "faint"]

   private static let NO_ROLE = 0xFF
   public static let MAX_FORMULAS = BattleChecks.NONE8

   /// The highest value a pool holds.
   public static let STORAGE_MAX = ["battler": BattleChecks.U16_MAX, "move": BattleChecks.U8_MAX]

   /// The widest role a pool is kept in.
   static let STORAGE_ROLE_BITS = ["battler": 16, "move": 8]

   /// Engine roles a pool may be kept in, by scope.
   public static let ENGINE_STORAGE_ROLES: OrderedMap<String, String> =
      OrderedMap([("current_hp", "battler"), ("pp", "move"), ("pp_ups", "move")])

   /// Inputs of a resource's formulas, by use.
   public static let FORMULA_ARGS = ["max": ["base", "raises"], "regen": ["value", "max"], "cost": ["value", "max"]]

   /// What a move costs of every move resource when it does not say.
   public static let DEFAULT_COST = 1

   private static let REGEN_PHASE = "regen"

   /// Move fields that cannot hold a resource's base.
   public static let MOVE_FIELDS: Set = ["name", "type", "category", "power", "accuracy", "priority", "target", "flags",
                                         "crit_stage", "cost", "editor"]

   private static let KEYS: Set = ["name", "label", "scope", "stat", "base", "max", "raises", "persist", "empty",
                                   "regen"]

   /// A resource.
   public struct Resource
   {
      public let name: String
      public var label: [Int] = []
      public var scope = 0
      public let scope_name: String
      public var empty = 0

      /// The number of the stat that is a battler resource's highest value.
      public var stat = BattleChecks.NONE8

      /// The move field with a move resource's base.
      public var base: String?

      /// The formula of its highest value.
      public var max: String?

      public var raises = NO_ROLE
      public var raises_name: String?
      public var persist = NO_ROLE
      public var persist_name: String?
      public var regen = 0
      public var regen_formula: String?
      public var slot = BattleChecks.NONE8

      /// Whether an empty pool makes the battler faint.
      public var is_faint: Bool { EMPTY_RULES[empty] == "faint" }

      /// Whether each move has its own pool.
      public var is_move: Bool { scope_name == SCOPES[1] }
   }

   /// What a move takes from a pool.
   public struct Cost
   {
      public let resource: Int
      public let amount: Int
      public let formula: String?
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   /// What the resources' checks read.
   struct Context
   {
      let ruleset: Ruleset
      let ruleset_name: String
      let layout: RecordLayout
   }

   private static func named_formula(_ value: Json, _ use: String, _ context: Context,
                                     _ where_: String) throws -> String
   {
      let formulas = context.ruleset.named_formulas
      let arguments = FORMULA_ARGS[use]!
      let shown = BattleChecks.listed(arguments)

      guard let name = value.text, let formula = formulas[name] else
      {
         throw ManifestError("\(where_): names a formula of \(context.ruleset_name) with \"args\" (\(shown)); its " +
                             "named formulas: \(formulas.is_empty ? "none" : BattleChecks.listed(formulas.keys))")
      }

      guard formula.inputs.count == arguments.count else
      {
         throw ManifestError("\(where_): \(context.ruleset_name)'s \(name) takes \(formula.inputs.count) args; a " +
                             "\(use) formula takes (\(shown))")
      }

      return name
   }

   private static func role(_ value: Json, _ scope: String, _ key: String, _ context: Context,
                            _ where_: String) throws -> Int
   {
      let place = "\(where_).\(key)"

      guard let name = value.text else
      {
         throw ManifestError("\(place): names a record role")
      }

      let shown = JsonText.repr(name)

      guard let shape = context.layout.role_info(name) else
      {
         throw ManifestError("\(place): the layout holds no role \(shown)")
      }

      guard shape.id >= RecordRoleTable.CUSTOM_ROLE_BASE || ENGINE_STORAGE_ROLES[name] == scope else
      {
         let fits = ENGINE_STORAGE_ROLES.entries.filter { $0.1 == scope }.map(\.0)
         throw ManifestError("\(place): \(shown) is an engine role the engine fills itself; a \(scope) resource " +
                             "names \(BattleChecks.listed(fits)) or a custom role")
      }

      let is_move = scope == SCOPES[1]
      let wanted = is_move ? context.layout.move_slots : 1

      guard shape.count == wanted else
      {
         throw ManifestError("\(place): \(shown) holds \(shape.count) element(s); a \(scope) resource needs " +
                             "\(wanted) (\(is_move ? "one per move slot" : "one"))")
      }

      guard shape.width <= STORAGE_ROLE_BITS[scope]! else
      {
         throw ManifestError("\(place): \(shown) is \(shape.width) bits wide; a \(scope) pool is stored in " +
                             "\(STORAGE_ROLE_BITS[scope]!)")
      }

      return shape.id
   }

   private static func amount(_ value: Json, _ use: String, _ range: ValueRange, _ context: Context,
                              _ where_: String) throws -> (Int, String?)
   {
      guard value.text == nil else
      {
         return (0, try named_formula(value, use, context, where_))
      }

      return (try BattleChecks.integer(value, range.lo, range.hi, where_), nil)
   }

   /// Reads the resources, in the order costs are paid.
   static func resources(_ value: Json, _ stats: [BattleStats.Stat], _ context: Context, _ turn: BattleTurn.Turn,
                         _ platform: BattlePlatform, _ where_: String, _ texts: BattleTexts) throws -> [Resource]
   {
      let place = "\(where_): resources"

      guard let entries = value.array, entries.count > 0 else
      {
         throw ManifestError("\(place): a list of resources; a battle needs at least the battler resource with " +
                             "\"empty\": \"faint\" on the pool stat (hit points)")
      }

      var found: [Resource] = []
      var used: [Int: String] = [:]
      var slots = ["battler": 0, "move": 0]

      for (index, value) in entries.items.enumerated()
      {
         let shown = (value.object.map { $0["name"] } ?? value).words
         let entry_place = "\(place)[\(index)] (\(shown))"
         var resource = try self.resource(value, stats, found, context, entry_place, texts)

         for (id, key) in [(resource.persist, "persist"), (resource.raises, "raises")] where id != NO_ROLE
         {
            if let other = used[id]
            {
               throw ManifestError("\(entry_place).\(key): the role is also \(other)")
            }

            used[id] = "\(resource.name)'s \(key)"
         }

         let entry = value.object!

         if entry.has("regen")
         {
            (resource.regen, resource.regen_formula) =
               try amount(entry["regen"], "regen", ValueRange(-BattleChecks.I16_MAX - 1, BattleChecks.I16_MAX), context,
                          "\(entry_place).regen")
         }

         if !resource.is_faint
         {
            resource.slot = slots[resource.scope_name]!
            slots[resource.scope_name]! += 1
         }

         found.append(resource)
      }

      try check_counts(found, stats, turn, platform, place)
      return found
   }

   private static func resource(_ value: Json, _ stats: [BattleStats.Stat], _ before: [Resource], _ context: Context,
                                _ where_: String, _ texts: BattleTexts) throws -> Resource
   {
      let entry = try BattleChecks.keys(value, KEYS, where_)

      guard let name = entry.text("name"), BattleChecks.is_lower_name(name) else
      {
         throw ManifestError("\(where_).name: a lower-case identifier, got \(JsonText.repr(entry["name"]))")
      }

      guard !before.contains(where: { $0.name == name }) else
      {
         throw ManifestError("\(where_): resource \(JsonText.repr(name)) is declared twice")
      }

      let scope = try BattleTurn.choice(entry["scope"], SCOPES, "\(where_).scope")
      let empty = try BattleTurn.choice(entry.get("empty", missing: .string(EMPTY_RULES[0])), EMPTY_RULES,
                                        "\(where_).empty")
      var made = Resource(name: name, scope_name: SCOPES[scope])
      made.label = try texts.text(entry.get("label", missing: .string(name)), "\(where_).label")
      made.scope = scope
      made.empty = empty

      if made.is_move
      {
         try read_move_resource(entry, &made, before, context, where_)
      }
      else
      {
         try read_battler_resource(entry, &made, stats, where_)
      }

      if !entry["persist"].is_null
      {
         made.persist = try role(entry["persist"], made.scope_name, "persist", context, where_)
         made.persist_name = entry.text("persist")
      }

      return made
   }

   private static func read_battler_resource(_ entry: JsonObject, _ made: inout Resource, _ stats: [BattleStats.Stat],
                                             _ where_: String) throws
   {
      if let key = ["base", "max", "raises"].first(where: entry.has)
      {
         throw ManifestError("\(where_).\(key): only a move resource has a \(key)")
      }

      guard let name = entry.text("stat"), let index = BattleStats.index(of: name, in: stats) else
      {
         throw ManifestError("\(where_).stat: the stat that is its maximum, one of " +
                             "\(BattleChecks.listed(stats.map(\.name)))")
      }

      made.stat = index

      guard !made.is_faint || stats[index].pool else
      {
         throw ManifestError("\(where_): the faint resource is the pool stat's (\(pool_name(stats))): hit points")
      }
   }

   /// The hit points' name, quoted.
   private static func pool_name(_ stats: [BattleStats.Stat]) -> String
   {
      return JsonText.repr(stats.first(where: \.pool)?.name ?? "")
   }

   private static func read_move_resource(_ entry: JsonObject, _ made: inout Resource, _ before: [Resource],
                                          _ context: Context, _ where_: String) throws
   {
      guard !entry.has("stat") else
      {
         throw ManifestError("\(where_).stat: a move resource's maximum is its \"max\" formula of the move's base")
      }

      guard !made.is_faint else
      {
         throw ManifestError("\(where_).empty: only a battler resource faints its battler")
      }

      let shown = JsonText.repr(entry["base"])

      guard let base = entry.text("base"), BattleChecks.is_lower_name(base), !MOVE_FIELDS.contains(base) else
      {
         let known = MOVE_FIELDS.filter { $0 != "editor" }.sorted()
         throw ManifestError("\(where_).base: the move field holding its base (a lower-case identifier that is not " +
                             "one of \(BattleChecks.listed(known))), got \(shown)")
      }

      guard !before.contains(where: { $0.base == base }) else
      {
         throw ManifestError("\(where_).base: another resource reads the move field \(shown)")
      }

      made.base = base

      if entry.has("max")
      {
         made.max = try named_formula(entry["max"], "max", context, "\(where_).max")
      }

      if entry.has("raises")
      {
         guard made.max != nil else
         {
            throw ManifestError("\(where_).raises: raises only change a \"max\" formula of (base, raises)")
         }

         made.raises = try role(entry["raises"], made.scope_name, "raises", context, where_)
         made.raises_name = entry.text("raises")
      }
   }

   private static func check_counts(_ resources: [Resource], _ stats: [BattleStats.Stat], _ turn: BattleTurn.Turn,
                                    _ platform: BattlePlatform, _ where_: String) throws
   {
      let faint = resources.count(where: \.is_faint)

      guard faint == 1 else
      {
         throw ManifestError("\(where_): exactly one battler resource has \"empty\": \"faint\" (the pool stat's " +
                             "\(pool_name(stats)): hit points); found \(faint)")
      }

      let moves = resources.count(where: \.is_move)
      let battlers = resources.count - moves

      guard battlers <= platform.max_battler_resources else
      {
         throw ManifestError("\(where_): \(battlers) battler resources; this platform's engine holds " +
                             "\(platform.max_battler_resources) (hit points included)")
      }

      guard moves <= platform.max_move_resources else
      {
         throw ManifestError("\(where_): \(moves) move resources; this platform's engine holds " +
                             "\(platform.max_move_resources)")
      }

      let regenerating = resources.filter { $0.regen != 0 || $0.regen_formula != nil }.map(\.name)

      guard regenerating.isEmpty || turn.end.contains(where: { BattleTurn.END_PHASES[$0.phase] == REGEN_PHASE }) else
      {
         throw ManifestError("\(where_): \(BattleChecks.listed(regenerating)) regenerate(s) at the end of the turn: " +
                             "the turn's end_of_turn needs a {\"run\": \"regen\"} phase")
      }
   }

   // -- moves --------------------------------------------------------------------------------------------------------

   /// A move's cost, in the resources' order.
   static func cost(_ move: JsonObject, _ resources: [Resource], _ context: Context, _ where_: String) throws -> [Cost]
   {
      guard move.has("cost") else
      {
         return resources.enumerated().filter { $1.is_move }.map { index, _ in
            Cost(resource: index, amount: DEFAULT_COST, formula: nil)
         }
      }

      guard let given = move.child("cost") else
      {
         throw ManifestError("\(where_).cost: an object {resource: amount or formula}")
      }

      if let unknown = given.keys.first(where: { name in !resources.contains { $0.name == name } })
      {
         throw ManifestError("\(where_).cost: unknown resource \(JsonText.repr(unknown)) (resources: " +
                             "\(BattleChecks.listed(resources.map(\.name))))")
      }

      return try resources.enumerated().compactMap { index, resource in
         guard given.has(resource.name) else
         {
            return nil
         }

         let (amount, formula) = try self.amount(given[resource.name], "cost",
                                                 ValueRange(0, STORAGE_MAX[resource.scope_name]!), context,
                                                 "\(where_).cost.\(resource.name)")
         return amount != 0 || formula != nil ? Cost(resource: index, amount: amount, formula: formula) : nil
      }
   }

   /// A move's base of each move resource.
   static func move_bases(_ move: JsonObject, _ resources: [Resource], _ where_: String) throws -> [Int]
   {
      return try resources.filter(\.is_move).map { resource in
         let base = resource.base!

         guard move.has(base) else
         {
            throw ManifestError("\(where_): needs \(JsonText.repr(base)) (the base of the move resource " +
                                "\(JsonText.repr(resource.name)); no default)")
         }

         return try BattleChecks.integer(move[base], 0, BattleChecks.U8_MAX, "\(where_).\(base)")
      }
   }

   /// The move fields the resources read.
   static func base_fields(_ resources: [Resource]) -> Set<String> { Set(resources.compactMap(\.base)) }
}
