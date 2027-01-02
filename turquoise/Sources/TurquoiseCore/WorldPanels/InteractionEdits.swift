/// Changes of the world's cell interaction rules: what acting on a cell does when no object and no sign answers. The
/// first rule that holds starts its script. Call them inside the world document's `edit`.
enum InteractionEdits
{
   static let KEY = "interactions"
   static let BEHAVIOR = "behavior"
   static let SCRIPT = "script"
   static let FACING = "facing"
   static let VEHICLE = "vehicle"
   static let FLAG = "flag"
   static let SAME_LEVEL = "same_level"
   static let AFTER_ACTIONS = "after_actions"

   private static let NAMED = [FACING, VEHICLE, FLAG]
   private static let SWITCHES = [SAME_LEVEL, AFTER_ACTIONS]
   private static let KEYS = [BEHAVIOR, SCRIPT] + NAMED + SWITCHES

   static func behaviors(_ world: JsonObject) -> [String]
   {
      guard world.array(BehaviorEdits.KEY) != nil else
      {
         return [MapFormat.DEFAULT_BEHAVIOR]
      }

      return world.objects(BehaviorEdits.KEY).map { $0["name"] }.filter(\.is_truthy).map(\.words)
   }

   static func rules(_ world: JsonObject) -> [Json] { world.array(KEY)?.items ?? [] }

   private static func check(_ world: JsonObject, _ rules: [Json], _ names: WorldNames) throws
   {
      let given = JsonObject([(KEY, .array(JsonArray(rules)))])
      _ = try Interaction.read(given, behaviors: behaviors(world), classes: ModeEdits.names(world), names)
   }

   /// A rule without what means "any", in the keys' order.
   private static func clean(_ rule: JsonObject) -> JsonObject
   {
      let made = JsonObject()

      for key in KEYS
      {
         let value = rule[key]
         let is_left_out = SWITCHES.contains(key) ? !value.is_truthy && value.text == nil : value == ""

         if !value.is_null, !is_left_out
         {
            made[key] = value
         }
      }

      return made
   }

   /// Keeps rules the engine takes. Scripts and flags may be written later, so any name counts here.
   private static func store(_ world: JsonObject, _ rules: [Json]) throws
   {
      var names = WorldNames()
      names.takes_any = true
      try check(world, rules, names)

      if rules.isEmpty
      {
         world.remove(KEY)
      }
      else
      {
         world[KEY] = .array(JsonArray(rules))
      }
   }

   private static func rule(_ rules: [Json], _ index: Int) throws -> JsonObject
   {
      guard rules.indices.contains(index), let rule = rules[index].object else
      {
         throw DocumentError("no interaction rule \(index)")
      }

      return rule
   }

   /// Adds a rule, last unless a place is given.
   static func add(_ world: JsonObject, _ rule: JsonObject, at place: Int? = nil) throws
   {
      var rules = rules(world)
      rules.insert(.object(clean(rule)), at: min(max(place ?? rules.count, 0), rules.count))
      try store(world, rules)
   }

   /// Changes fields of a rule; null, an empty text or false takes a condition away.
   static func set(_ world: JsonObject, _ index: Int, _ fields: JsonObject) throws
   {
      var rules = rules(world)
      let changed = try rule(rules, index).copy()
      let unknown = fields.keys.filter { !KEYS.contains($0) }.sorted()

      guard unknown.isEmpty else
      {
         throw DocumentError("a rule has no \(unknown.joined(separator: ", ")) (its keys: " +
                             "\(KEYS.joined(separator: ", ")))")
      }

      fields.entries.forEach { changed[$0] = $1 }
      rules[index] = .object(clean(changed))
      try store(world, rules)
   }

   static func remove(_ world: JsonObject, _ index: Int) throws
   {
      var rules = rules(world)
      _ = try rule(rules, index)
      rules.remove(at: index)
      try store(world, rules)
   }

   /// Moves a rule in the order they are tried.
   /// - Returns: its new place.
   @discardableResult
   static func move(_ world: JsonObject, _ index: Int, by delta: Int) throws -> Int
   {
      var rules = rules(world)
      _ = try rule(rules, index)
      let place = min(max(index + delta, 0), rules.count - 1)
      rules.insert(rules.remove(at: index), at: place)
      try store(world, rules)
      return place
   }

   /// What the build refuses, and rules that never run because an earlier one takes every case they cover.
   static func problems(_ world: JsonObject, _ scripts: WorldScripts.Names) -> [String]
   {
      let rules = rules(world)

      guard !rules.isEmpty else
      {
         return []
      }

      // Without a manifest the compiler asks for one; one with errors can't be checked against.
      let is_unread = scripts.problem != nil && scripts.file != nil
      var names = scripts.checked
      names.takes_any = is_unread
      var found = is_unread ? ["warning: scripts and flags not checked: \(scripts.problem ?? "")"] : []

      do
      {
         try check(world, rules, names)
      }
      catch
      {
         return found + ["error: \(words(for: error))"]
      }

      let listed = rules.map { $0.object ?? JsonObject() }

      for (i, rule) in listed.enumerated()
      {
         if let earlier = listed[..<i].firstIndex(where: { covers($0, rule) })
         {
            found.append("warning: rule \(i) (\(rule[BEHAVIOR].words) -> \(rule[SCRIPT].words)) never runs: rule " +
                         "\(earlier) is tried first and holds whenever it does")
         }
      }

      return found
   }

   /// Whether an earlier rule holds whenever a later one does.
   private static func covers(_ earlier: JsonObject, _ later: JsonObject) -> Bool
   {
      return earlier[BEHAVIOR] == later[BEHAVIOR]
         && earlier[AFTER_ACTIONS].is_truthy == later[AFTER_ACTIONS].is_truthy
         && NAMED.allSatisfy { earlier[$0].is_null || earlier[$0] == later[$0] }
         && (!earlier[SAME_LEVEL].is_truthy || later[SAME_LEVEL].is_truthy)
   }
}
