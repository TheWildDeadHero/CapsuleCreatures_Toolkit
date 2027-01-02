/// What moves cost and the bases they give the move resources. Changes run inside `BattleProject.edit`.
public enum MoveCosts
{
   private static let MOVES_KEY = "moves"
   private static let COST_KEY = "cost"

   /// A move's cost of a resource.
   public struct Row
   {
      public let resource: String?
      public let scope: String?

      /// A number or the name of a formula.
      public let amount: Json

      /// Whether the move states no cost of its own.
      public let `default`: Bool

      /// Whether it is the move that runs when nothing can be paid, which costs nothing.
      public let fallback: Bool
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func moves(_ project: BattleProject) -> [JsonObject] { project.rows(MOVES_KEY) }

   private static func default_cost(_ project: BattleProject) -> JsonObject
   {
      return JsonObject(ResourceEdits.names(project, scope: ResourceEdits.MOVE).map {
         ($0, .int(BattleResources.DEFAULT_COST))
      })
   }

   private static func given_cost(_ project: BattleProject, _ move: JsonObject?) -> JsonObject
   {
      return move?.child(COST_KEY) ?? default_cost(project)
   }

   private static func is_free(_ cost: Json) -> Bool { cost.is_null || cost.integer == 0 }

   /// What a move pays, by resource.
   public static func cost(_ project: BattleProject, _ move: String) -> OrderedMap<String, Json>
   {
      let given = given_cost(project, moves(project).first { $0.text("name") == move })
      return OrderedMap(ResourceEdits.names(project).map { ($0, given[$0]) }.filter { !is_free($0.1) })
   }

   /// How many moves pay a resource.
   static func payers(_ project: BattleProject, _ name: String) -> Int
   {
      return moves(project).count { !is_free(given_cost(project, $0)[name]) }
   }

   /// The moves whose own cost names a resource.
   public static func users(_ project: BattleProject, _ name: String) -> [String]
   {
      return moves(project).filter { $0.child(COST_KEY)?.has(name) == true }.map { "move \($0["name"].words)" }
   }

   /// The formulas the moves' costs name.
   static func formulas(_ project: BattleProject) -> [String]
   {
      return moves(project).flatMap { $0.child(COST_KEY)?.entries.compactMap(\.1.text) ?? [] }
   }

   private static func is_fallback(_ project: BattleProject, _ move: String) -> Bool
   {
      return project.section("rules")?.text("fallback_move") == move
   }

   /// A move's cost of each resource.
   public static func rows(_ project: BattleProject, _ name: String) throws -> [Row]
   {
      let move = try BattleEntries.entry(project, MOVES_KEY, name)
      let given = given_cost(project, move)
      let is_fallback = is_fallback(project, name)

      return ResourceEdits.rows(project).map { row in
         Row(resource: row.name, scope: row.scope, amount: is_fallback ? 0 : given.get(row.name ?? "", missing: 0),
             default: move.child(COST_KEY) == nil, fallback: is_fallback)
      }
   }

   /// A move's base of a move resource.
   public struct Base
   {
      public let resource: String?

      /// The move's field.
      public let field: String
      public let value: Json
   }

   public static func bases(_ project: BattleProject, _ name: String) throws -> [Base]
   {
      let move = try BattleEntries.entry(project, MOVES_KEY, name)

      return ResourceEdits.rows(project).filter { $0.scope == ResourceEdits.MOVE }.compactMap { row in
         row.base.map { Base(resource: row.name, field: $0, value: move[$0]) }
      }
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// Sets what a move pays of a resource; null takes the engine's own. The move then states its whole cost, unless
   /// that is what every move pays anyway.
   public static func set(_ project: BattleProject, _ name: String, _ resource: String, _ given: Json) throws
   {
      let move = try BattleEntries.entry(project, MOVES_KEY, name)
      let entry = try ResourceEdits.resource(project, resource)
      let is_move = entry.text("scope") == ResourceEdits.MOVE

      guard !is_fallback(project, name) else
      {
         throw DocumentError("\(name) is rules.fallback_move: it pays nothing, so it states no cost")
      }

      let most = BattleResources.STORAGE_MAX[entry.text("scope") ?? ""] ?? 0
      let amount: Json = try given.is_null ? .int(is_move ? BattleResources.DEFAULT_COST : 0)
                                           : ResourceEdits.check_amount(project, given, "cost", 0...most)

      if entry.text("empty") == "faint", let number = amount.integer,
         let top = ResourceEdits.pool_caps(project)[resource], number >= top
      {
         throw DocumentError("a \(resource) cost must stay below the most \(resource) (\(top)): paying never faints " +
                             "the user")
      }

      let cost = given_cost(project, move).shallow_copy()
      cost[resource] = amount
      let known = ResourceEdits.names(project)
      let paid = known.map { ($0, cost[$0]) }.filter { !is_free($0.1) }
      let written = JsonObject(paid + cost.entries.filter { !known.contains($0.0) })
      let is_default = Json.object(written) == .object(default_cost(project))

      try ResourceEdits.keeping(project) { move.set(COST_KEY, is_default ? nil : .object(written)) }
   }

   /// Drops a move's own cost; says whether it had one.
   @discardableResult
   public static func reset(_ project: BattleProject, _ name: String) throws -> Bool
   {
      let move = try BattleEntries.entry(project, MOVES_KEY, name)
      let had = !move[COST_KEY].is_null
      move.remove(COST_KEY)
      return had
   }

   // -- following the resources --------------------------------------------------------------------------------------

   /// Renames a resource in the moves' own costs, and says in how many.
   static func rename(_ project: BattleProject, _ old: String, to new: String) -> Int
   {
      let costs = moves(project).compactMap { $0.child(COST_KEY) }.filter { $0.has(old) }
      costs.forEach { $0.rename_in_place(old, to: new) }
      return costs.count
   }

   /// Gives every move a base field it does not have.
   static func add_base(_ project: BattleProject, _ field: String)
   {
      moves(project).filter { !$0.has(field) }.forEach { $0[field] = .int(ResourceEdits.NEW_BASE) }
   }

   static func rename_base(_ project: BattleProject, _ old: String, to new: String)
   {
      moves(project).filter { $0.has(old) }.forEach { $0.rename_in_place(old, to: new) }
   }

   static func remove_base(_ project: BattleProject, _ field: String) { moves(project).forEach { $0.remove(field) } }
}
