/// Makes the names a battle's code may use, with the numbers the engine gives them (parts of the engine's
/// tools/battlec/pipelines.py and logic.py).
enum BattleCatalog
{
   private typealias Entry = EffectCatalog.Entry
   typealias Conditions = BattleConditions

   /// The lists the handlers of points know; they read nothing else.
   private static let POINT_LISTS = ["types", "categories", "statuses", "weathers", "moves", "items", "passives",
                                     "species", "stats", "stages", "move_flags", "volatiles", "side_conditions",
                                     "field_conditions", "tags", "species_fields"]

   /// The lists the other code takes as they are.
   private static let PLAIN_LISTS = ["types", "categories", "moves", "items", "passives", "stats", "stages",
                                     "move_flags", "tags", "species_fields", "resources", "delayed_hits", "forms",
                                     "field_effects", "step_effects", "combine_methods"] + BattleContext.LISTS

   private static let SPECIES_NAMESPACE = "species"

   /// What the code calls a message the battle leaves out.
   private static let ABSENT_MESSAGE = ""

   /// The range of a point's value.
   static let POINT_VALUE_RANGE = EffectLanguage.WORD_RANGE

   private static func plain(_ names: BattleNamesTable, _ lists: [String]) -> [String: [Entry]]
   {
      return Dictionary(uniqueKeysWithValues: lists.map { ($0, names[$0].map { Entry($0) }) })
   }

   /// The names the points' handlers may use.
   static func of_points(_ names: BattleNamesTable) throws -> EffectCatalog
   {
      return try EffectCatalog(plain(names, POINT_LISTS))
   }

   /// The conditions of a structure and the numbers of their own texts.
   struct ConditionLists
   {
      let statuses: [Conditions.Status]
      let weathers: [Conditions.Weather]
      let volatiles: [Conditions.Volatile]
      let side_conditions: [Conditions.Condition]
      let field_conditions: [Conditions.Condition]

      /// The numbers of the own texts of the last three, by owner and moment.
      private(set) var own_texts: [OwnerKey: OrderedMap<String, Int>] = [:]

      /// Those texts, in the order of their numbers, with a name for each.
      private(set) var texts: [(name: String, codes: [Int])] = []

      init(statuses: [Conditions.Status], weathers: [Conditions.Weather], volatiles: [Conditions.Volatile],
           side_conditions: [Conditions.Condition], field_conditions: [Conditions.Condition])
      {
         self.statuses = statuses
         self.weathers = weathers
         self.volatiles = volatiles
         self.side_conditions = side_conditions
         self.field_conditions = field_conditions
      }

      /// Numbers the conditions' own texts.
      /// - Parameter first: the first number, after the battle's other texts.
      mutating func number_texts(from first: Int)
      {
         let records = volatiles.map { (OwnerKey("volatile", $0.source_name), $0.texts) } +
                       side_conditions.map { (OwnerKey("side_condition", $0.source_name), $0.texts) } +
                       field_conditions.map { (OwnerKey("field_condition", $0.source_name), $0.texts) }

         for (owner, given) in records
         {
            for (moment, text) in given.entries
            {
               guard case .text(let codes) = text else
               {
                  continue
               }

               own_texts[owner, default: OrderedMap()][moment] = first + texts.count
               texts.append(("\(owner.kind) \(owner.name): \(moment)", codes))
            }
         }
      }
   }

   /// The numbers of a status's or a weather's texts, which the engine keeps apart from the others.
   private static func numbers(_ texts: OrderedMap<String, [Int]?>, _ order: [String]) -> OrderedMap<String, Int>
   {
      return OrderedMap(order.enumerated().filter { (texts[$1] ?? nil) != nil }.map {
         ($1, Conditions.CONDITION_TEXT + $0)
      })
   }

   private static func entries(_ conditions: [Conditions.Condition], _ kind: String,
                               _ lists: ConditionLists) -> [Entry]
   {
      return conditions.map { condition in
         var entry = Entry(condition.source_name)
         entry.turns = condition.turns
         entry.texts = lists.own_texts[OwnerKey(kind, condition.source_name)] ?? OrderedMap()
         return entry
      }
   }

   /// The entries of the conditions: their counters, words, texts and durations.
   private static func entries(_ lists: ConditionLists) -> [String: [Entry]]
   {
      var found: [String: [Entry]] = [:]

      found["statuses"] = lists.statuses.map { status in
         var entry = Entry(status.source_name)
         entry.texts = numbers(status.texts, Conditions.STATUS_TEXTS)
         return entry
      }

      found["weathers"] = lists.weathers.map { weather in
         var entry = Entry(weather.source_name)
         entry.texts = numbers(weather.texts, Conditions.WEATHER_TEXTS)
         entry.turns = weather.turns
         return entry
      }

      found["volatiles"] = lists.volatiles.map { volatile in
         var entry = Entry(volatile.source_name)
         entry.has_counter = volatile.counter != Conditions.NO_SLOT
         entry.has_word = volatile.word != Conditions.NO_SLOT
         entry.texts = lists.own_texts[OwnerKey("volatile", volatile.source_name)] ?? OrderedMap()
         return entry
      }

      found["side_conditions"] = entries(lists.side_conditions, "side_condition", lists)
      found["field_conditions"] = entries(lists.field_conditions, "field_condition", lists)
      return found
   }

   /// The names the effect code may use.
   /// - Parameters:
   ///   - texts: the names of the battle's texts, at their numbers.
   ///   - cues: the names of its cues.
   static func of_logic(_ names: BattleNamesTable, _ conditions: ConditionLists, _ layout: RecordLayout,
                        _ points: OrderedMap<String, Ruleset.Point>, texts: [String],
                        cues: [String]) throws -> EffectCatalog
   {
      let ordered = points.entries.sorted { $0.1.id < $1.1.id }.map(\.0)
      return try of_logic(names, entries: entries(conditions), layout, points: ordered, texts: texts, cues: cues)
   }

   /// The names the effect code may use.
   /// - Parameters:
   ///   - entries: the conditions with what the code may ask about them, by list.
   ///   - layout: the record, whose roles the code may read; nil when it is not right.
   ///   - points: the ruleset's points, at their numbers.
   static func of_logic(_ names: BattleNamesTable, entries: [String: [EffectCatalog.Entry]], _ layout: RecordLayout?,
                        points: [String], texts: [String], cues: [String]) throws -> EffectCatalog
   {
      var lists = plain(names, PLAIN_LISTS).merging(entries) { $1 }

      // The engine keeps its species in the order of their keys.
      let species = try names["species"].map { ($0, try Manifests.asset_key(SPECIES_NAMESPACE, $0, "species")) }
      lists["species"] = species.enumerated().sorted {
         ($0.element.1, $0.offset) < ($1.element.1, $1.offset)
      }.map { Entry($0.element.0) }

      lists["texts"] = texts.map { Entry($0) }
      lists["messages"] = names.messages.map { Entry($0 ?? ABSENT_MESSAGE) }
      lists["cues"] = cues.map { Entry($0) }

      lists["roles"] = (layout?.all_roles ?? []).map { name in
         var entry = Entry(name)
         entry.id = layout?.id(name)
         entry.is_stored = layout?.role_info(name) != nil
         return entry
      }

      let slots = { (roles: [(name: String, input: Int?)]) in
         roles.map { role in
            var entry = Entry(role.name)
            entry.input = role.input
            return entry
         }
      }
      lists["combine_slots"] = slots(names.combine_slots)
      lists["combine_items"] = slots(names.combine_items)

      // Every handler of a point sees its value inside this range.
      return try EffectCatalog(lists, points: OrderedMap(points.map { ($0, POINT_VALUE_RANGE) }))
   }
}
