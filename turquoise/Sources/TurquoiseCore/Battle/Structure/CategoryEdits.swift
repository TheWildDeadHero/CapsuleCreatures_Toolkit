/// The move categories of the structure, and where a damaging move's category comes from: the move or its type.
/// Changes run inside `BattleProject.edit`.
public enum CategoryEdits
{
   static let CATEGORIES_KEY = "categories"
   private static let BY_TYPE_KEY = BattleStats.CATEGORY_BY_TYPE_KEY
   private static let HIT_KEY = BattleStats.HIT_CATEGORY_KEY

   /// Where a damaging move's category comes from.
   public enum Source: String, CaseIterable
   {
      case move, type
   }

   /// A category with what uses it.
   public struct Row
   {
      public let index: Int
      public let name: String?
      public let offense: String?
      public let defense: String?
      public let damaging: Bool

      /// How many moves have it.
      public let moves: Int

      /// Whether the damage a creature does to itself has it.
      public let self_hit: Bool

      /// The types that give it, when types give the category.
      public let types: [String]
   }

   /// A type with the category it gives.
   public struct TypeRow
   {
      public let type: String
      public let category: String?

      /// How many damaging moves of the type there are.
      public let moves: Int
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func listed(_ project: BattleProject) -> [JsonObject] { project.rows(CATEGORIES_KEY) }
   private static func moves(_ project: BattleProject) -> [JsonObject] { project.rows("moves") }
   private static func types(_ project: BattleProject) -> [String] { project.names_of("types") }

   private static func table(_ project: BattleProject) -> JsonObject? { project.section(BY_TYPE_KEY) }
   private static func hit_table(_ project: BattleProject) -> JsonObject? { project.section(HIT_KEY) }

   /// The stats a category may name: every one but the pool stat.
   public static func damage_stats(_ project: BattleProject) -> [String]
   {
      return project.rows("stats").filter { $0["pool"].flag != true }.compactMap { $0.text("name") }
   }

   /// Where the data's damaging moves take their category from.
   public static func source(_ project: BattleProject) -> Source { table(project) == nil ? .move : .type }

   private static func compiled(_ project: BattleProject) throws -> [BattleStats.Category]
   {
      let stats = project.rows("stats").map {
         BattleStats.Stat(name: $0["name"].words, label: [], formula: "", pool: $0["pool"].flag == true, order: false,
                          odds: false, trait: false, transfer: "")
      }
      let entries = listed(project).map(Json.object)
      return try refused { try BattleStats.categories(entries, stats, BattleProject.STRUCTURE_FILE) }
   }

   private static func refused<Value>(_ check: () throws -> Value) throws -> Value
   {
      do
      {
         return try check()
      }
      catch let error as ManifestError
      {
         throw DocumentError(error.message)
      }
   }

   /// The categories that do damage by the formula, the ones a type may give.
   public static func damaging_categories(_ project: BattleProject) throws -> [String]
   {
      return zip(listed(project), try compiled(project)).filter { $0.1.is_damaging }.map { $0.0["name"].words }
   }

   /// A move's category: the one it names, else its type's, else the first.
   public static func category(_ project: BattleProject, of move: JsonObject) -> String?
   {
      if move.has("category")
      {
         return move.text("category")
      }

      if let type = move.text("type"), let table = table(project), table.has(type)
      {
         return table.text(type)
      }

      return listed(project).first?.text("name")
   }

   public static func rows(_ project: BattleProject) -> [Row]
   {
      let given = moves(project).map { category(project, of: $0) }
      let self_hit = project.section("rules")?.child("self_hit")?.text("category")
      let types = (table(project)?.entries).map(Array.init) ?? []

      return listed(project).enumerated().map { index, entry in
         let name = entry.text("name")

         return Row(index: index, name: name, offense: entry.text("offense"), defense: entry.text("defense"),
                    damaging: entry.has("offense"), moves: given.filter { $0 == name }.count,
                    self_hit: self_hit != nil && self_hit == name,
                    types: types.filter { $0.1.text == name }.map(\.0))
      }
   }

   /// The category each type gives its damaging moves; none when moves name their own.
   public static func type_rows(_ project: BattleProject) throws -> [TypeRow]
   {
      guard let table = table(project) else
      {
         return []
      }

      let damaging = try damaging_categories(project)

      return types(project).map { type in
         let count = moves(project).filter {
            $0.text("type") == type && category(project, of: $0).map(damaging.contains) == true
         }.count
         return TypeRow(type: type, category: table.text(type), moves: count)
      }
   }

   /// Checks the types' categories as the engine does it.
   public static func check_types(_ project: BattleProject) throws
   {
      guard let given = table(project) else
      {
         return
      }

      let categories = try compiled(project)

      _ = try refused
      {
         try BattleStats.category_by_type(.object(given), types(project),
                                          listed(project).map { $0["name"].words }, categories,
                                          BattleProject.STRUCTURE_FILE)
      }
   }

   // -- the category by type -----------------------------------------------------------------------------------------

   /// Each type's most common damaging category among its moves; without one the default, else the first.
   private static func most_common(_ project: BattleProject, _ damaging: [String], _ given: String?) -> JsonObject
   {
      return JsonObject(types(project).map { type in
         let own = moves(project).filter { $0.text("type") == type }.map { category(project, of: $0) }
         let counts = damaging.map { name in own.filter { $0 == name }.count }
         let most = counts.max() ?? 0
         let best = most > 0 ? damaging[counts.firstIndex(of: most) ?? 0] : given ?? damaging[0]
         return (type, .string(best))
      })
   }

   private static func check_damaging(_ project: BattleProject, default given: String?) throws -> [String]
   {
      let damaging = try damaging_categories(project)

      guard !damaging.isEmpty else
      {
         throw DocumentError("no damaging category (one with offense and defense) for the types to name")
      }

      if let given
      {
         try check_is_damaging(given, damaging)
      }

      return damaging
   }

   private static func check_is_damaging(_ name: String, _ damaging: [String]) throws
   {
      guard damaging.contains(name) else
      {
         throw DocumentError("\(JsonText.repr(name)) is not a damaging category (\(BattleChecks.listed(damaging)))")
      }
   }

   /// Changes where damaging moves take their category from. Switching to the types gives each its moves' most common
   /// category; switching back writes each move's own.
   /// - Parameter given: the category of a type without damaging moves.
   /// - Returns: how many moves have another category than before.
   @discardableResult
   public static func set_source(_ project: BattleProject, _ wanted: Source,
                                 default given: String? = nil) throws -> Int
   {
      guard wanted != source(project) else
      {
         return 0
      }

      if wanted == .move
      {
         let first = listed(project).first?.text("name")

         for move in moves(project) where !move.has("category")
         {
            let taken = category(project, of: move)

            if taken != first
            {
               move["category"] = .optional(taken)
            }
         }

         project.structure.data.remove(BY_TYPE_KEY)
         return 0
      }

      let damaging = try check_damaging(project, default: given)
      let rule = most_common(project, damaging, given)
      var changed = 0

      // This table gives the hit types' categories too; the engine refuses both.
      project.structure.data.remove(HIT_KEY)

      for move in moves(project)
      {
         let taken = category(project, of: move)

         if let taken, damaging.contains(taken)
         {
            changed += move.text("type").flatMap(rule.text) == taken ? 0 : 1
            move.remove("category")
         }
         else
         {
            // A move without damage names its category: else it would take its type's.
            move["category"] = .optional(taken)
         }
      }

      project.structure.data.place(BY_TYPE_KEY, .object(rule), after: CATEGORIES_KEY)
      return changed
   }

   private static func check_type(_ project: BattleProject, _ type: String) throws
   {
      guard types(project).contains(type) else
      {
         throw DocumentError("no type \(JsonText.repr(type))")
      }
   }

   /// Sets the category a type gives its damaging moves, which stop naming another, and says how many changed.
   @discardableResult
   public static func set_type_category(_ project: BattleProject, _ type: String, _ name: String) throws -> Int
   {
      guard let table = table(project) else
      {
         throw DocumentError("moves name their category: switch to the \(Source.type.rawValue) mode first")
      }

      try check_type(project, type)
      let damaging = try damaging_categories(project)
      try check_is_damaging(name, damaging)
      table[type] = .string(name)
      let own = moves(project).filter {
         $0.text("type") == type && $0.text("category").map(damaging.contains) == true
      }
      let changed = own.filter { $0.text("category") != name }.count
      own.forEach { $0.remove("category") }
      return changed
   }

   /// Gives a new type the first damaging category in the tables that name every type.
   static func type_added(_ project: BattleProject, _ type: String) throws
   {
      for table in [table(project), hit_table(project)].compactMap({ $0 }) where !table.has(type)
      {
         if let first = try damaging_categories(project).first
         {
            table[type] = .string(first)
         }
      }
   }

   // -- the hit types' categories ------------------------------------------------------------------------------------

   /// The category of a hit whose type is not its move's own, by type; none when the structure states none.
   public static func hit_rows(_ project: BattleProject) -> [(type: String, category: String?)]
   {
      guard let table = hit_table(project) else
      {
         return []
      }

      return types(project).map { ($0, table.text($0)) }
   }

   /// Turns the hit types' categories on or off. Says whether that changed something.
   /// - Parameter given: the category of a type without damaging moves.
   @discardableResult
   public static func set_hit(_ project: BattleProject, _ on: Bool, default given: String? = nil) throws -> Bool
   {
      guard on else
      {
         let had = !project.structure.data[HIT_KEY].is_null
         project.structure.data.remove(HIT_KEY)
         return had
      }

      guard hit_table(project) == nil else
      {
         return false
      }

      guard source(project) != .type else
      {
         throw DocumentError("\(BY_TYPE_KEY) already gives the hit types' categories (the category comes from the " +
                             "type)")
      }

      let damaging = try check_damaging(project, default: given)
      let table = most_common(project, damaging, given)
      project.structure.data.place(HIT_KEY, .object(table), after: CATEGORIES_KEY)
      return true
   }

   /// Sets the category a type gives a hit whose type is not its move's own.
   public static func set_hit_category(_ project: BattleProject, _ type: String, _ name: String) throws
   {
      guard let table = hit_table(project) else
      {
         throw DocumentError("the structure gives no hit types' categories: turn them on first")
      }

      try check_type(project, type)
      try check_is_damaging(name, try damaging_categories(project))
      table[type] = .string(name)
   }

   /// Checks the hit types' categories as the engine does it.
   public static func check_hit(_ project: BattleProject) throws
   {
      guard let given = hit_table(project) else
      {
         return
      }

      let categories = try compiled(project)

      _ = try refused
      {
         try BattleStats.hit_category_by_type(.object(given), types(project),
                                              listed(project).map { $0["name"].words }, categories, by_type: nil,
                                              BattleProject.STRUCTURE_FILE)
      }
   }

   // -- the categories -----------------------------------------------------------------------------------------------

   private static func check_stats(_ project: BattleProject, _ offense: String?, _ defense: String?) throws
   {
      guard (offense == nil) == (defense == nil) else
      {
         throw DocumentError("a damaging category names both offense and defense (neither: non-damaging)")
      }

      let usable = damage_stats(project)

      for (what, stat) in [("offense", offense), ("defense", defense)]
      {
         if let stat, !usable.contains(stat)
         {
            throw DocumentError("\(what) is a stat other than the pool stat (\(BattleChecks.listed(usable)); got " +
                                "\(JsonText.repr(stat)))")
         }
      }
   }

   /// Adds a category and says its place. With both stats it does damage by the formula.
   @discardableResult
   public static func add(_ project: BattleProject, _ given: String, offense: String? = nil, defense: String? = nil,
                          at index: Int? = nil) throws -> Int
   {
      let name = try BattleEditing.name(given)

      guard !project.names_of(CATEGORIES_KEY).contains(name) else
      {
         throw DocumentError("there is already a category \(JsonText.repr(name))")
      }

      guard listed(project).count < BattleStats.MAX_CATEGORIES else
      {
         throw DocumentError("at most \(BattleStats.MAX_CATEGORIES) categories (the engine's limit)")
      }

      try check_stats(project, offense, defense)
      let entry = JsonObject([("name", .string(name))])
      entry.set("offense", .optional(offense))
      entry.set("defense", .optional(defense))
      let list = project.structure.data.array_or_new(CATEGORIES_KEY)
      let place = BattleEditing.place(index, in: list.count)
      list.items.insert(.object(entry), at: place)
      return place
   }

   /// Sets the stats a category's damage uses; without them it does none.
   public static func set_damage(_ project: BattleProject, _ name: String, offense: String?, defense: String?) throws
   {
      let entry = try BattleEntries.entry(project, CATEGORIES_KEY, name)
      try check_stats(project, offense, defense)

      for (key, table) in [(BY_TYPE_KEY, table(project)), (HIT_KEY, hit_table(project))] where offense == nil
      {
         let users = (table?.keys ?? []).filter { table?.text($0) == name }

         guard users.isEmpty else
         {
            throw DocumentError("category \(JsonText.repr(name)) is the damaging category of type(s) " +
                                "\(BattleChecks.listed(users)) (\(key))")
         }
      }

      entry.set("offense", .optional(offense))
      entry.set("defense", .optional(defense))
   }

   /// Renames a category with everything that names it, and says how much did.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to new: String) throws -> Int
   {
      return try BattleEntries.rename(project, CATEGORIES_KEY, old, to: new)
   }

   /// Removes a category nothing names; a move without one names the first.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      if let row = rows(project).first(where: { $0.name == name }), row.index == 0, row.moves > 0
      {
         throw DocumentError("category \(JsonText.repr(name)) is the first: \(row.moves) move(s) take it (by name or " +
                             "by default)")
      }

      try BattleEntries.remove(project, CATEGORIES_KEY, name)
   }

   /// Moves a category up or down; no move's category changes. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      return try BattleEntries.move(project, CATEGORIES_KEY, name, by: delta)
   }

   /// After the order changed: moves that name no category take the first, so they get the old first's name.
   static func keep_default(_ project: BattleProject, _ first: String?)
   {
      guard source(project) == .move, let first, listed(project).first?.text("name") != first else
      {
         return
      }

      moves(project).filter { !$0.has("category") }.forEach { $0["category"] = .string(first) }
   }
}
