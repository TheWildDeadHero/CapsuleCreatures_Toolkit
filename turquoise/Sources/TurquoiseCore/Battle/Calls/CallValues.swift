/// The values of the contact lists and of the ways to call. Changes run inside `BattleProject.edit`.
public enum CallValues
{
   private static let VALUE_KEY = "value"
   private static let ARRIVES_KEY = "arrives"
   private static let CHANGES_KEY = "changes"
   private static let FEE_KEY = "fee"
   private static let CHECK_KEY = "check"
   private static let DIRECTION_KEY = "direction"

   /// The moments only a contact that sets out has.
   static let ARRIVAL_MOMENTS = ["arrived", "lost"]

   /// A list with the engine's values for what it leaves out.
   public struct List
   {
      public let label: String
      public let capacity: Int

      /// The expression that says which creatures it takes; empty for all.
      public let accepts: String
   }

   /// A method with the engine's values for what it leaves out; an expression it does not have is empty.
   public struct Method
   {
      public let label: String
      public let list: String
      public let direction: String

      /// The step effect whose steps may start an incoming call.
      public let check: String
      public let requires: String

      /// The chance that a call is answered.
      public let odds: String
      public let out_of: Int
      public let fee: String

      /// Whether an answered contact sets out, after how many steps it arrives, and the chance that it does.
      public let arrives: Bool
      public let after: String
      public let arrive_odds: String
      public let arrive_out_of: Int

      /// The steps before the contact answers again.
      public let rest: String
   }

   /// What a call writes at a moment.
   public struct Change
   {
      public let moment: String
      public let role: String
      public let value: String
   }

   /// The values of a method by the names `set_method` takes.
   public enum MethodKey: String, CaseIterable
   {
      case label
      case list
      case direction
      case check
      case requires
      case odds
      case out_of
      case fee
      case arrives
      case after
      case arrive_odds
      case arrive_out_of
      case rest

      /// The objects of the method it is in, and its key there.
      fileprivate var place: (path: [String], key: String)
      {
         switch self
         {
            case .odds: return (["odds"], VALUE_KEY)
            case .out_of: return (["odds"], "out_of")
            case .fee: return ([FEE_KEY], VALUE_KEY)
            case .after: return ([ARRIVES_KEY], "after")
            case .arrive_odds: return ([ARRIVES_KEY, "odds"], VALUE_KEY)
            case .arrive_out_of: return ([ARRIVES_KEY, "odds"], "out_of")
            default: return ([], rawValue)
         }
      }

      /// Whether only a contact that sets out has it.
      fileprivate var needs_arrival: Bool { [.after, .arrive_odds, .arrive_out_of].contains(self) }

      /// The value an "out of" belongs to.
      fileprivate var odds_key: MethodKey? { self == .out_of ? .odds : self == .arrive_out_of ? .arrive_odds : nil }
   }

   /// The values of a list by the names `set_list` takes.
   public enum ListKey: String, CaseIterable
   {
      case label
      case capacity
      case accepts
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func shown(_ value: Json) -> String { value.is_null ? "" : value.words }

   private static func label(_ entry: JsonObject) -> String
   {
      let name = entry[CallEdits.NAME_KEY].words.unicodeScalars.prefix(CallEdits.MAX_LABEL_CHARS)
      return entry.get("label", missing: .string(String(name))).words
   }

   private static func value(_ method: JsonObject, _ key: MethodKey) -> Json
   {
      let (path, own) = key.place
      return path.reduce(method) { $0?.child($1) }?[own] ?? .null
   }

   public static func list(_ project: BattleProject, _ name: String) throws -> List
   {
      let list = try CallEdits.entry(project, .lists, name)
      return List(label: label(list), capacity: list.integer("capacity") ?? 0, accepts: shown(list["accepts"]))
   }

   public static func method(_ project: BattleProject, _ name: String) throws -> Method
   {
      let method = try CallEdits.entry(project, .methods, name)
      let text = { (key: MethodKey) in shown(value(method, key)) }
      let number = { (key: MethodKey) in value(method, key).integer ?? CallEdits.DEFAULT_OUT_OF }

      return Method(label: label(method), list: text(.list),
                    direction: method.get(DIRECTION_KEY, missing: .string(CallEdits.DIRECTIONS[0])).words,
                    check: text(.check), requires: text(.requires), odds: text(.odds), out_of: number(.out_of),
                    fee: text(.fee), arrives: method.child(ARRIVES_KEY) != nil, after: text(.after),
                    arrive_odds: text(.arrive_odds), arrive_out_of: number(.arrive_out_of), rest: text(.rest))
   }

   private typealias Row = (moment: String, row: JsonObject)

   private static func change_rows(_ method: JsonObject) -> [Row]
   {
      let changes = method.child(CHANGES_KEY)
      return CallEdits.MOMENTS.flatMap { moment in (changes?.objects(moment) ?? []).map { (moment, $0) } }
   }

   /// What a method's calls write, in the order of the moments.
   public static func changes(_ project: BattleProject, _ name: String) throws -> [Change]
   {
      return change_rows(try CallEdits.entry(project, .methods, name)).map {
         Change(moment: $0, role: $1.get("role", missing: "").words, value: shown($1[VALUE_KEY]))
      }
   }

   // -- changing a list or a method ----------------------------------------------------------------------------------

   /// An expression as the manifest has it: a number, a text, or null for none.
   private static func expression(_ value: Json) -> Json
   {
      let text = CombineText.number_or_name(shown(value).trimmed)
      return text.text == "" ? .null : text
   }

   private static func trimmed(_ value: Json) -> Json
   {
      let text = shown(value).trimmed
      return text.isEmpty ? .null : .string(text)
   }

   public static func set_list(_ project: BattleProject, _ name: String, _ key: ListKey, _ value: Json) throws
   {
      let list = try CallEdits.entry(project, .lists, name)
      let given = switch key
      {
         case .capacity: Json.int(try CallEdits.whole(value, key.rawValue))
         case .accepts: expression(value)
         case .label: trimmed(value)
      }

      try project.guarded { list.set(key.rawValue, given) }
   }

   /// Writes a value of a method. Turning a call round takes along what only the other direction has: an incoming one
   /// gets a check and loses its fee, an outgoing one loses its check.
   public static func set_method(_ project: BattleProject, _ name: String, _ key: MethodKey, _ value: Json) throws
   {
      let method = try CallEdits.entry(project, .methods, name)

      guard !key.needs_arrival || method.child(ARRIVES_KEY) != nil else
      {
         throw DocumentError("\(key.rawValue): call method \(JsonText.repr(name)) has no arrival (set arrives first)")
      }

      switch key
      {
         case .list, .check:
            let choices = key == .list ? CallEdits.names(project, .lists) : CallEdits.step_choices(project)
            try CallEdits.check_choice(value.words, choices, key.rawValue)
            try project.guarded { method.set(key.rawValue, trimmed(value)) }

         case .direction:
            try CallEdits.check_choice(value.words, CallEdits.DIRECTIONS, key.rawValue)
            try turn(project, method, value.words)

         case .arrives:
            try set_arrives(project, method, value.is_truthy)

         case .label:
            try project.guarded { method.set(key.rawValue, trimmed(value)) }

         case .requires, .rest:
            try project.guarded { method.set(key.rawValue, expression(value)) }

         default:
            try set_part(project, method, key, value)
      }
   }

   private static func turn(_ project: BattleProject, _ method: JsonObject, _ direction: String) throws
   {
      let is_incoming = direction == CallEdits.INCOMING
      var check = method[CHECK_KEY]

      if is_incoming, check.is_null
      {
         let steps = CallEdits.step_choices(project)

         guard let step = steps.first(where: { $0.contains("call") }) ?? steps.first else
         {
            throw DocumentError("an incoming call needs a step effect for its check (Structure > Step effects)")
         }

         check = .string(step)
      }

      try project.guarded {
         method.set(DIRECTION_KEY, direction == CallEdits.DIRECTIONS[0] ? .none : .some(.string(direction)))
         method.set(CHECK_KEY, is_incoming ? .some(check) : .none)

         if is_incoming
         {
            method.remove(FEE_KEY)
         }
      }
   }

   /// Writes whether an answered contact sets out; without that the changes of its two moments go.
   private static func set_arrives(_ project: BattleProject, _ method: JsonObject, _ is_on: Bool) throws
   {
      try project.guarded {
         guard !is_on else
         {
            _ = method.child_or_new(ARRIVES_KEY)
            return
         }

         method.remove(ARRIVES_KEY)
         let changes = method.child(CHANGES_KEY)
         ARRIVAL_MOMENTS.forEach { changes?.remove($0) }

         if changes?.count == 0
         {
            method.remove(CHANGES_KEY)
         }
      }
   }

   /// Writes a value that is part of an object, which comes and goes with it.
   private static func set_part(_ project: BattleProject, _ method: JsonObject, _ key: MethodKey, _ value: Json) throws
   {
      let (path, own) = key.place
      var given = Json.null

      if let odds = key.odds_key
      {
         guard !self.value(method, odds).is_null else
         {
            throw DocumentError("\(key.rawValue): set \(odds.rawValue) first")
         }

         let number = try CallEdits.whole(value, key.rawValue)
         given = number == CallEdits.DEFAULT_OUT_OF ? .null : .int(number)
      }
      else
      {
         given = expression(value)
      }

      try project.guarded {
         let holder = path.dropLast().reduce(method) { $0.child_or_new($1) }

         if given.is_null, own == VALUE_KEY
         {
            holder.remove(path.last!)
         }
         else
         {
            holder.child_or_new(path.last!).set(own, given)
         }
      }
   }

   // -- the changes --------------------------------------------------------------------------------------------------

   private static func needed(_ value: Json) throws -> Json
   {
      let given = expression(value)

      guard !given.is_null else
      {
         throw DocumentError("a change needs a value: a number or an expression")
      }

      return given
   }

   /// Adds a change after the moment's others.
   /// - Parameter value: a number or an expression.
   public static func add_change(_ project: BattleProject, _ name: String, _ moment: String, _ role: String,
                                 _ value: Json) throws
   {
      let method = try CallEdits.entry(project, .methods, name)
      try CallEdits.check_choice(moment, CallEdits.MOMENTS, "moment")
      try CallEdits.check_choice(role, CallEdits.role_choices(project), "role")
      let given = try needed(value)

      try project.guarded {
         method.child_or_new(CHANGES_KEY).array_or_new(moment).items.append(
            .object(JsonObject([("role", .string(role)), (VALUE_KEY, given)])))
      }
   }

   private static func change(_ project: BattleProject, _ name: String, _ index: Int) throws -> Row
   {
      let rows = change_rows(try CallEdits.entry(project, .methods, name))

      guard rows.indices.contains(index) else
      {
         throw DocumentError("call method \(JsonText.repr(name)) has no change \(index) (\(rows.count) changes, " +
                             "counted from 0)")
      }

      return rows[index]
   }

   /// Writes the value of a change, by its place among all of the method.
   public static func set_change(_ project: BattleProject, _ name: String, _ index: Int, _ value: Json) throws
   {
      let changed = try change(project, name, index).row
      let given = try needed(value)
      try project.guarded { changed[VALUE_KEY] = given }
   }

   public static func remove_change(_ project: BattleProject, _ name: String, _ index: Int) throws
   {
      let (moment, removed) = try change(project, name, index)
      let method = try CallEdits.entry(project, .methods, name)

      try project.guarded {
         let changes = method.child_or_new(CHANGES_KEY)
         changes.array(moment)?.items.removeAll { $0.object === removed }

         if changes.array(moment)?.count == 0
         {
            changes.remove(moment)
         }

         if changes.count == 0
         {
            method.remove(CHANGES_KEY)
         }
      }
   }

   // -- previews -----------------------------------------------------------------------------------------------------

   /// A creature to try a call with; its custom roles are those of a new one.
   public static func test_record(_ project: BattleProject, _ species: String, level: Int,
                                  _ roles: [(String, Json)] = []) -> JsonObject
   {
      let layout = project.merged().child("monster_layout")?.objects("roles") ?? []
      let fresh = layout.filter { $0.has("custom") && $0.has("default") }.map { ($0["custom"].words, $0["default"]) }
      let made = JsonObject([("species", .string(species)), ("level", .int(level))])
      (fresh + roles).forEach { made[$0] = $1 }
      return made
   }

   /// What a call would be before any draw; nil while the battle data is broken.
   /// - Parameter parts: what the expressions read of the call besides the two creatures (`CallEdits.CALL_WORDS`).
   public static func preview(_ project: BattleProject, _ name: String, callee: JsonObject, caller: JsonObject? = nil,
                              parts: [String: Int] = [:],
                              _ state: CombineText.State = CombineText.State()) throws -> CallPreview?
   {
      guard let battle = try? project.compiled() else
      {
         return nil
      }

      return try CallPreview(battle, name, callee: callee, caller: caller, parts: parts,
                             context: state.context.dictionary,
                             game: state.game.dictionary)
   }
}
