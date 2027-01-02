/// What a call would be, before any draw (the previews of the engine's tools/battlec/call.py). The contact and the
/// caller are given as records (see `CreaturePreview`).
public struct CallPreview
{
   private static let CALLS_PART = BattleCalls.CALL_PARTS[0]
   private static let UNANSWERED = CallNames.MOMENTS[1]

   /// A role a call writes, and what it becomes.
   public struct Change: Equatable
   {
      public let role: String
      public let value: Int
   }

   /// Whether the method's condition holds.
   public let requires: Bool

   /// The chance that it is answered; nil is always.
   public let odds: Int?
   public let out_of: Int
   public let fee: Int

   /// The steps until the contact arrives, and the chance that it does; without an arrival the steps are nil.
   public let after: Int?
   public let arrive_odds: Int?
   public let arrive_out_of: Int

   /// The steps before the contact answers again.
   public let rest: Int

   /// What each moment writes.
   public let changes: OrderedMap<String, [Change]>

   /// What the expressions of a call read.
   private struct Reader
   {
      let values: CombineValues
      let caller: JsonObject?

      /// An expression's value, or what stands for a missing one.
      func value(_ expression: Int, _ callee: JsonObject, _ parts: [String: Int], missing: Int?,
                 most: Int = RulesetLanguage.COMBINE_VALUE_MAX) throws -> Int?
      {
         guard expression != BattleCalls.NO_EXPR else
         {
            return missing
         }

         let roles = BattleCalls.RECORDS
         var read = try values.inputs(roles: roles, records: Array(roles.indices),
                                      [callee] + (caller.map { [$0] } ?? []))
         BattleCalls.CALL_PARTS.forEach { read[$0] = parts[$0] ?? 0 }
         return max(0, min(most, RulesetLanguage.COMBINE_VALUE_MAX, try values.value(expression, read)))
      }
   }

   /// - Parameter parts: what the expressions read of the call besides the two creatures (`BattleCalls.CALL_PARTS`).
   init(_ battle: CompiledBattle, _ name: String, callee: JsonObject, caller: JsonObject? = nil,
        parts: [String: Int] = [:], context: [String: Json] = [:], game: [String: Int] = [:]) throws
   {
      let methods = battle.calls?.methods ?? []

      guard let method = methods.first(where: { $0.name == name }) else
      {
         let known = methods.isEmpty ? "none declared" : BattleChecks.listed(methods.map(\.name))
         throw DocumentError("\(CallNames.CALLS_KEY).\(CallNames.METHODS_KEY): no \(JsonText.repr(name)) (\(known))")
      }

      let reader = Reader(values: CombineValues(battle: battle, context: context, game: game), caller: caller)

      // An answered call counts before anything it changes.
      var answered = parts
      answered[CallPreview.CALLS_PART] = min(BattleChecks.U16_MAX, (parts[CallPreview.CALLS_PART] ?? 0) + 1)

      requires = try reader.value(method.requires, callee, parts, missing: 1) != 0
      (odds, out_of) = (try reader.value(method.odds, callee, parts, missing: nil), method.out_of)
      fee = try reader.value(method.fee, callee, parts, missing: 0) ?? 0
      let arrives = method.flags & BattleCalls.FLAG_ARRIVES != 0
      after = arrives ? try reader.value(method.after, callee, answered, missing: 0, most: BattleChecks.U16_MAX) : nil
      (arrive_odds, arrive_out_of) = (try reader.value(method.arrive_odds, callee, answered, missing: nil),
                                      method.arrive_out_of)
      rest = try reader.value(method.rest, callee, parts, missing: 0, most: BattleChecks.U16_MAX) ?? 0

      changes = OrderedMap(try zip(CallNames.MOMENTS, method.changes).map { moment, rows in
         let record = callee.shallow_copy()
         let read = moment == CallPreview.UNANSWERED ? parts : answered

         for row in rows
         {
            record[row.role_name] = .int(try reader.value(row.value, record, read, missing: 0, most: row.top) ?? 0)
         }

         let roles = OrderedMap(rows.map { ($0.role_name, true) }).keys
         return (moment, roles.map { Change(role: $0, value: record.integer($0) ?? 0) })
      })
   }

   private static func text(_ odds: Int?, _ out_of: Int) -> String
   {
      return odds.map { "\(min($0, out_of)) in \(out_of)" } ?? "always"
   }

   /// The call as one line.
   public var text: String
   {
      let arrival = after.map { "arrives after \($0) steps, \(CallPreview.text(arrive_odds, arrive_out_of))" }

      let parts = (requires ? [] : ["the condition does not hold"]) +
                  ["odds \(CallPreview.text(odds, out_of))", "fee \(fee)", "rest \(rest) steps"] +
                  (arrival.map { [$0] } ?? []) +
                  changes.entries.filter { !$1.isEmpty }.map { moment, made in
                     "\(moment): \(BattleChecks.listed(made.map { "\($0.role) \($0.value)" }))"
                  }

      return parts.joined(separator: "; ")
   }
}
