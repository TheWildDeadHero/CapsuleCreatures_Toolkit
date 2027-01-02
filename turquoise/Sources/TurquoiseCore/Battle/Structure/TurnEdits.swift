/// The order of a turn: who acts first, where hooks come from and what its end does. Changes run inside
/// `BattleProject.edit`.
public enum TurnEdits
{
   private static let TURN_KEY = "turn"
   static let BRACKETS_KEY = "brackets"
   static let TIE_KEY = "tie"
   static let END_KEY = "end_of_turn"
   static let ORDER_KEY = "effect_order"
   private static let SWITCHING_KEY = "switching"
   private static let RUN_KEY = "run"
   private static let SOURCES_KEY = "sources"
   private static let EACH_KEY = "each"
   private static let BATTLERS_PHASE = "battlers"
   static let MOVE_BRACKET = "move"

   private static let PHASE_NOTES = [
      "weather": "the weather's residual and countdown",
      "battlers": "each active battler's residual hooks, by source (its statuses, volatiles, ...)",
      "sides": "each side condition's residual and countdown",
      "field": "each field condition's residual and countdown",
      "regen": "the resources' end-of-turn amounts",
      "delayed": "the pending effects of `delay` count down; one that is due lands (its move's land phase runs); " +
                 "needed when the logic uses delay"]

   /// The settings that are one of some words.
   public static let CHOICES: OrderedMap<String, [String]> = OrderedMap([
      (TIE_KEY, BattleTurn.TIE_RULES), ("\(SWITCHING_KEY).send_out", BattleTurn.SEND_ORDERS),
      ("\(SWITCHING_KEY).switch_in", BattleTurn.SWITCH_IN_ORDERS)])

   /// The action brackets, and the numbers one may be.
   public static let BRACKETS = BattleTurn.default_turn().child(BRACKETS_KEY)?.keys ?? []
   public static let BRACKET_RANGE = BattleTurn.BRACKET_MIN...BattleTurn.BRACKET_MAX

   /// What a phase of the end of a turn runs, and how often a turn may have it.
   public static func note(of phase: String) -> String
   {
      let note = PHASE_NOTES[phase] ?? "an end-of-turn phase of the engine"

      if BattleTurn.ONCE_PHASES.contains(phase)
      {
         return note + " (exactly once)"
      }

      let count = BattleTurn.AT_MOST_ONCE_PHASES.contains(phase) ? " (at most once)"
                  : phase == BATTLERS_PHASE ? " (at least once)" : ""
      return note + count
   }

   // -- the turn -----------------------------------------------------------------------------------------------------

   /// The turn as the compiler takes it, and the parts that are the engine's own ("tie", "brackets.run").
   public static func turn(_ project: BattleProject) -> (value: JsonObject, defaults: Set<String>)
   {
      let given = project.section(TURN_KEY) ?? JsonObject()
      let made = BattleTurn.default_turn()
      var defaults: Set<String> = []

      for key in made.keys
      {
         let part = made.child(key)

         if !given.has(key)
         {
            defaults.formUnion(part?.keys.map { "\(key).\($0)" } ?? [key])
         }
         else if let part, let own = given.child(key)
         {
            for name in part.keys
            {
               if own.has(name)
               {
                  part[name] = own[name].copy()
               }
               else
               {
                  defaults.insert("\(key).\(name)")
               }
            }
         }
         else
         {
            made[key] = given[key].copy()
         }
      }

      return (made, defaults)
   }

   /// What the engine says about the turn, or nil.
   public static func problem(_ project: BattleProject) -> String?
   {
      do
      {
         _ = try compiled(project)
         return nil
      }
      catch
      {
         return words(for: error)
      }
   }

   private static func compiled(_ project: BattleProject) throws -> BattleTurn.Turn
   {
      return try BattleTurn.turn(project.data_of(TURN_KEY)[TURN_KEY], "battle")
   }

   private static func own(_ project: BattleProject) -> JsonObject
   {
      return project.data_of(TURN_KEY).child_or_new(TURN_KEY)
   }

   private static func keeping<Value>(_ project: BattleProject, _ change: () throws -> Value) throws -> Value
   {
      return try project.keeping({ try compiled(project) }, change)
   }

   /// Sets an action bracket: a bigger one acts first. The move bracket may be "priority", each move's own; null gives
   /// it back to the engine.
   public static func set_bracket(_ project: BattleProject, _ name: String, _ value: Json) throws
   {
      guard BRACKETS.contains(name) else
      {
         throw DocumentError("no bracket \(JsonText.repr(name)) (brackets: \(BattleChecks.listed(BRACKETS)))")
      }

      let is_move = name == MOVE_BRACKET
      let is_word = is_move && value.text == BattleTurn.MOVE_PRIORITY

      guard value.is_null || is_word || value.integer.map(BRACKET_RANGE.contains) == true else
      {
         let word = is_move ? " or \(JsonText.repr(BattleTurn.MOVE_PRIORITY))" : ""
         throw DocumentError("bracket \(name): \(BRACKET_RANGE.lowerBound) to \(BRACKET_RANGE.upperBound)\(word), " +
                             "got \(JsonText.repr(value))")
      }

      try keeping(project) { own(project).child_or_new(BRACKETS_KEY).set(name, value.present) }
   }

   /// Sets one of `CHOICES`; nil gives it back to the engine.
   public static func set_choice(_ project: BattleProject, _ key: String, _ value: String?) throws
   {
      guard let choices = CHOICES[key] else
      {
         throw DocumentError("no turn setting \(JsonText.repr(key)) (\(BattleChecks.listed(CHOICES.keys)))")
      }

      if let value, !choices.contains(value)
      {
         throw DocumentError("\(key): one of \(BattleChecks.listed(choices)), got \(JsonText.repr(value))")
      }

      try keeping(project) {
         let turn = own(project)
         let holder = key == TIE_KEY ? turn : turn.child_or_new(SWITCHING_KEY)
         let name = key == TIE_KEY ? key : String(key.dropFirst(SWITCHING_KEY.count + 1))
         holder.set(name, value.map(Json.string))
      }
   }

   /// Where hooks come from, in the order they run.
   public static func effect_order(_ project: BattleProject) -> [String]
   {
      return turn(project).value.array(ORDER_KEY)?.texts ?? []
   }

   /// Sets the order of the hooks' sources, each once; nil gives it back to the engine.
   public static func set_effect_order(_ project: BattleProject, _ order: [String]?) throws
   {
      let sources = BattleTurn.SOURCES

      guard order == nil || order?.sorted() == sources.sorted() else
      {
         throw DocumentError("effect_order lists every source once (\(BattleChecks.listed(sources)))")
      }

      try keeping(project) { own(project).set(ORDER_KEY, order.map(Json.strings)) }
   }

   /// Moves a source up or down the order of the hooks.
   @discardableResult
   public static func move_source(_ project: BattleProject, _ name: String, by delta: Int) throws -> Bool
   {
      var order = effect_order(project)

      guard let from = order.firstIndex(of: name) else
      {
         throw DocumentError("no source \(JsonText.repr(name)) (\(BattleChecks.listed(order)))")
      }

      guard order.indices.contains(from + delta) else
      {
         return false
      }

      order.insert(order.remove(at: from), at: from + delta)
      try set_effect_order(project, order)
      return true
   }

   /// Gives a part of the turn back to the engine, or with "turn" all of it.
   @discardableResult
   public static func reset(_ project: BattleProject, _ key: String) throws -> Bool
   {
      let data = project.data_of(TURN_KEY)

      guard key != TURN_KEY else
      {
         let had = !data[TURN_KEY].is_null
         data.remove(TURN_KEY)
         return had
      }

      let parts = BattleTurn.default_turn().keys

      guard parts.contains(key) else
      {
         throw DocumentError("no turn part \(JsonText.repr(key)) (\(BattleChecks.listed(parts)))")
      }

      guard let turn = data.child(TURN_KEY), turn.has(key) else
      {
         return false
      }

      try keeping(project) { turn.remove(key) }
      return true
   }

   // -- the end of a turn --------------------------------------------------------------------------------------------

   /// A phase of the end of a turn.
   public struct Phase
   {
      public let index: Int
      public let run: String?

      /// The sources a battlers phase states, or nil when it follows the hooks' order.
      public let sources: [String]?

      /// The sources it runs.
      public let runs: [String]

      /// For whom a sides or field phase runs its residual.
      public let each: String?

      /// Whether the list is the engine's own.
      public let `default`: Bool
   }

   public static func phases(_ project: BattleProject) -> [Phase]
   {
      let (value, defaults) = turn(project)
      let order = value.array(ORDER_KEY)?.texts ?? []

      return (value.array(END_KEY)?.items ?? []).enumerated().map { index, item in
         let phase = item.object ?? JsonObject()
         let run = phase.text(RUN_KEY)
         let own = phase.array(SOURCES_KEY)?.texts
         let has_each = run.map(BattleTurn.EACH_PHASES.contains) == true
         return Phase(index: index, run: run, sources: own, runs: run == BATTLERS_PHASE ? own ?? order : [],
                      each: has_each ? phase.get(EACH_KEY, missing: .string(BattleTurn.PHASE_EACH[0])).text : nil,
                      default: defaults.contains(END_KEY))
      }
   }

   private static func listed(_ project: BattleProject) -> JsonArray
   {
      let end = turn(project).value[END_KEY]
      let turn = own(project)

      if turn.array(END_KEY) == nil
      {
         turn[END_KEY] = end
      }

      return turn.array_or_new(END_KEY)
   }

   private static func phase(_ project: BattleProject, _ index: Int) throws -> JsonObject
   {
      let list = listed(project)

      guard list.items.indices.contains(index), let phase = list.items[index].object else
      {
         throw DocumentError("no end-of-turn phase \(index) (0-\(list.count - 1))")
      }

      return phase
   }

   /// Adds a phase and says its place.
   @discardableResult
   public static func add_phase(_ project: BattleProject, _ run: String, at index: Int? = nil) throws -> Int
   {
      let known = BattleTurn.END_PHASES

      guard known.contains(run) else
      {
         throw DocumentError("no phase \(JsonText.repr(run)) (\(BattleChecks.listed(known)))")
      }

      guard phases(project).count < BattleTurn.MAX_END_PHASES else
      {
         throw DocumentError("at most \(BattleTurn.MAX_END_PHASES) end-of-turn phases (the engine's limit)")
      }

      return try keeping(project) {
         let list = listed(project)
         let place = BattleEditing.place(index, in: list.count)
         list.items.insert(.object(JsonObject([(RUN_KEY, .string(run))])), at: place)
         return place
      }
   }

   public static func remove_phase(_ project: BattleProject, _ index: Int) throws
   {
      _ = try phase(project, index)
      try keeping(project) { _ = listed(project).items.remove(at: index) }
   }

   /// Moves a phase to another place in the order the end of a turn runs them.
   @discardableResult
   public static func move_phase(_ project: BattleProject, _ index: Int, to place: Int) throws -> Bool
   {
      _ = try phase(project, index)
      let list = listed(project)

      guard list.items.indices.contains(place), place != index else
      {
         return false
      }

      try keeping(project) { list.items.insert(list.items.remove(at: index), at: place) }
      return true
   }

   /// Sets the sources a battlers phase runs, in order; nil follows the hooks' order.
   public static func set_sources(_ project: BattleProject, _ index: Int, _ names: [String]?) throws
   {
      let phase = try phase(project, index)

      guard phase.text(RUN_KEY) == BATTLERS_PHASE else
      {
         throw DocumentError("only a \(BATTLERS_PHASE) phase lists sources")
      }

      if let names, names.isEmpty || Set(names).count != names.count ||
                    !names.allSatisfy(BattleTurn.SOURCES.contains)
      {
         throw DocumentError("sources: a non-empty list of distinct sources " +
                             "(\(BattleChecks.listed(BattleTurn.SOURCES)))")
      }

      try keeping(project) { phase.set(SOURCES_KEY, names.map(Json.strings)) }
   }

   /// Sets for whom a sides or field phase runs its residual; nil gives it back to the engine.
   public static func set_each(_ project: BattleProject, _ index: Int, _ each: String?) throws
   {
      let phase = try phase(project, index)

      guard phase.text(RUN_KEY).map(BattleTurn.EACH_PHASES.contains) == true else
      {
         throw DocumentError("only a \(BattleTurn.EACH_PHASES.joined(separator: " or ")) phase says for whom its " +
                             "residual runs")
      }

      if let each, !BattleTurn.PHASE_EACH.contains(each)
      {
         throw DocumentError("each: one of \(BattleChecks.listed(BattleTurn.PHASE_EACH)), got \(JsonText.repr(each))")
      }

      try keeping(project) { phase.set(EACH_KEY, each.map(Json.string)) }
   }
}
