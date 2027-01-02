/// Reads the lists and methods of the calls: their expressions, chances and changes.
struct CallReader
{
   private static let ODDS_KEYS: Set = ["value", "out_of"]
   private static let FEE_KEYS: Set = ["value"]
   private static let ARRIVES_KEYS: Set = ["after", "odds"]
   private static let CHANGE_KEYS: Set = ["role", "value"]

   /// The moments only a contact that sets out has.
   private static let ARRIVAL_MOMENTS = ["arrived", "lost"]

   let scope: CombineScope
   let layout: RecordLayout
   let steps: [FieldRules.StepEffect]
   let texts: BattleTexts
   var expressions: CombineExpressions

   /// An expression or a plain number; a missing one has no number.
   private mutating func value(_ given: Json, owner: String, _ where_: String) throws -> Int
   {
      guard !given.is_null else
      {
         return BattleCalls.NO_EXPR
      }

      let text = given.integer.map { Json.string(String($0)) } ?? given
      return try expressions.add(text, scope, owner: owner, where_)
   }

   /// An expression that must be there.
   private mutating func needed_value(_ given: Json, owner: String, _ where_: String) throws -> Int
   {
      guard !given.is_null else
      {
         throw ManifestError("\(where_): an expression (the ruleset language) or a number")
      }

      return try value(given, owner: owner, where_)
   }

   /// A chance: its expression and what it is out of.
   private mutating func odds(_ given: Json, owner: String, _ where_: String) throws -> (value: Int, out_of: Int)
   {
      guard !given.is_null else
      {
         return (BattleCalls.NO_EXPR, BattleCalls.DEFAULT_OUT_OF)
      }

      let entry = try BattleChecks.keys(given, CallReader.ODDS_KEYS, where_)
      return (try needed_value(entry["value"], owner: owner, "\(where_).value"),
              try BattleChecks.integer(entry.get("out_of", missing: .int(BattleCalls.DEFAULT_OUT_OF)), 1,
                                       BattleChecks.U16_MAX, "\(where_).out_of"))
   }

   /// What a method's calls write at each moment.
   private mutating func changes(_ given: Json, owner: String, _ where_: String) throws -> [[BattleCalls.Change]]
   {
      let entry = try BattleChecks.keys(given.is_null ? .object(JsonObject()) : given, Set(CallNames.MOMENTS), where_)
      var found: [[BattleCalls.Change]] = []

      for moment in CallNames.MOMENTS
      {
         guard let rows = entry.get(moment, missing: []).array else
         {
            throw ManifestError("\(where_).\(moment): a list of changes")
         }

         var made: [BattleCalls.Change] = []

         for (index, row) in rows.items.enumerated()
         {
            let place = "\(where_).\(moment)[\(index)]"
            let change = try BattleChecks.keys(row, CallReader.CHANGE_KEYS, place)
            let (role, top) = try BattleEggs.single_role(change["role"], layout, "\(place).role")
            let name = change.text("role")!
            let value = try needed_value(change["value"], owner: "\(owner) \(moment) \(name)", "\(place).value")
            made.append(BattleCalls.Change(role: role, role_name: name, top: top, value: value))
         }

         found.append(made)
      }

      return found
   }

   /// A contact list.
   mutating func list(_ entry: JsonObject, first: Int, _ where_: String) throws -> BattleCalls.List
   {
      let name = entry.text("name")!
      let label = CallNames.label(of: entry)!
      let capacity = try BattleChecks.integer(entry["capacity"], 1, BattleCalls.MAX_CAPACITY, "\(where_).capacity")
      let codes = try texts.text(.string(label), "\(where_).label")
      return BattleCalls.List(name: name, label: label, label_text: codes, key: BattleCalls.list_key(name),
                              first: first, capacity: capacity,
                              accepts: try value(entry["accepts"], owner: "\(name) accepts", "\(where_).accepts"))
   }

   /// A call method.
   mutating func method(_ entry: JsonObject, list: Int, _ where_: String) throws -> BattleCalls.Method
   {
      let name = entry.text("name")!
      let label = CallNames.label(of: entry)!
      let direction = entry.text("direction") ?? CallNames.DIRECTIONS[0]
      let check = try check(entry, is_incoming: direction == CallNames.INCOMING, where_)
      let fee = try fee(entry["fee"], name, "\(where_).fee")
      let odds = try odds(entry["odds"], owner: "\(name) odds", "\(where_).odds")
      let (after, arrive_odds) = try arrival(entry["arrives"], name, "\(where_).arrives")
      let changes = try changes(entry["changes"], owner: name, "\(where_).changes")
      let arrives = !entry["arrives"].is_null

      guard arrives || zip(CallNames.MOMENTS, changes).allSatisfy({
         $1.isEmpty || !CallReader.ARRIVAL_MOMENTS.contains($0)
      }) else
      {
         throw ManifestError("\(where_).changes: arrived and lost need the method's arrives")
      }

      let codes = try texts.text(.string(label), "\(where_).label")
      let requires = try value(entry["requires"], owner: "\(name) requires", "\(where_).requires")
      let rest = try value(entry["rest"], owner: "\(name) rest", "\(where_).rest")
      return BattleCalls.Method(name: name, label: label, label_text: codes, key: BattleCalls.method_key(name),
                                list: list, direction: direction, check: check, check_name: entry.text("check"),
                                requires: requires, odds: odds.value, out_of: odds.out_of, fee: fee, after: after,
                                arrive_odds: arrive_odds.value, arrive_out_of: arrive_odds.out_of, rest: rest,
                                changes: changes, flags: arrives ? BattleCalls.FLAG_ARRIVES : 0)
   }

   /// The step effect that makes a contact call.
   private func check(_ entry: JsonObject, is_incoming: Bool, _ where_: String) throws -> Int
   {
      guard is_incoming else
      {
         guard entry["check"].is_null else
         {
            throw ManifestError("\(where_).check: only an incoming call is checked by a step effect")
         }

         return BattleCalls.NO_CHECK
      }

      let found = try BattleEggs.step_index(entry["check"], steps, "\(where_).check")

      guard entry["fee"].is_null else
      {
         throw ManifestError("\(where_).fee: only an outgoing call has a fee")
      }

      return found
   }

   private mutating func fee(_ given: Json, _ name: String, _ where_: String) throws -> Int
   {
      guard !given.is_null else
      {
         return BattleCalls.NO_EXPR
      }

      let entry = try BattleChecks.keys(given, CallReader.FEE_KEYS, where_)
      return try needed_value(entry["value"], owner: "\(name) fee", "\(where_).value")
   }

   /// How long a contact is on its way and the chance that it arrives.
   private mutating func arrival(_ given: Json, _ name: String,
                                 _ where_: String) throws -> (after: Int, odds: (value: Int, out_of: Int))
   {
      guard !given.is_null else
      {
         return (BattleCalls.NO_EXPR, (BattleCalls.NO_EXPR, BattleCalls.DEFAULT_OUT_OF))
      }

      let entry = try BattleChecks.keys(given, CallReader.ARRIVES_KEYS, where_)
      return (try value(entry["after"], owner: "\(name) arrives after", "\(where_).after"),
              try odds(entry["odds"], owner: "\(name) arrives odds", "\(where_).odds"))
   }
}
