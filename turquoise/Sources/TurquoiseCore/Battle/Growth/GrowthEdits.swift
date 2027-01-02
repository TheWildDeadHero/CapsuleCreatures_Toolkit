/// The changes of a species into others, and what defeating it trains (Content > Species: Transformations). Changes run
/// inside `BattleProject.edit`.
public enum GrowthEdits
{
   private static let TRANSFORMS_KEY = "transforms"
   static let WHEN_KEY = "when"
   static let ON_KEY = "on"
   private static let INTO_KEY = "into"
   private static let TAKES_ITEM_KEY = "takes_item"
   private static let ALSO_KEY = "also"
   private static let FIELDS = [INTO_KEY, WHEN_KEY, ON_KEY, TAKES_ITEM_KEY, ALSO_KEY]

   /// What may start a change; some come with an item.
   public static let TRIGGERS = GrowthRules.TRIGGERS
   public static let ITEM_TRIGGERS = GrowthRules.TRIGGERS.filter(GrowthRules.ITEM_TRIGGERS.contains)

   /// The most changes of one species.
   public static let MAX_TRANSFORMS = GrowthSpecies.MAX_TRANSFORMS

   // -- reading ------------------------------------------------------------------------------------------------------

   static func species(_ project: BattleProject, _ name: String) throws -> JsonObject
   {
      return try BattleEntries.entry(project, "species", name)
   }

   private static func rules(_ species: JsonObject) -> [JsonObject] { species.objects(TRANSFORMS_KEY) }

   /// The names of the triggers of a mask.
   static func names(ofTriggers mask: Int) -> [String]
   {
      return TRIGGERS.enumerated().filter { mask >> $0.offset & 1 == 1 }.map(\.element)
   }

   /// A change into another species.
   public struct Row
   {
      public let index: Int
      public let into: String
      public let when: String

      /// Its triggers as given, nil when the engine works them out; and as the engine has them.
      public let on: [String]?
      public let triggers: [String]

      /// Whether it uses up the held item, and the species that joins the party with it.
      public let takes_item: Bool
      public let also: String?
   }

   /// A species' changes; the first that holds counts.
   public static func rows(_ project: BattleProject, _ name: String) throws -> [Row]
   {
      let given = rules(try species(project, name))
      let compiled = (try? project.compiled())?.transform.species.first { $0.name == name }?.transforms ?? []

      return given.enumerated().map { index, rule in
         Row(index: index, into: rule.get(INTO_KEY, missing: "").words, when: rule.get(WHEN_KEY, missing: "").words,
             on: rule.array(ON_KEY)?.items.map(\.words),
             triggers: compiled.indices.contains(index) ? names(ofTriggers: compiled[index].triggers) : [],
             takes_item: rule[TAKES_ITEM_KEY].is_truthy, also: rule.text(ALSO_KEY))
      }
   }

   /// What an expression of a rule may read and name.
   public struct Words
   {
      public let inputs: OrderedMap<String, ValueRange>
      public let items: [String]

      /// The structure's own values with the names of their numbers.
      public let contexts: OrderedMap<String, [String]>
   }

   /// What a rule's expression may use; nothing while the battle data does not compile.
   public static func words(_ project: BattleProject) -> Words
   {
      guard let growth = (try? project.compiled())?.transform else
      {
         return Words(inputs: OrderedMap(), items: [], contexts: OrderedMap())
      }

      let items = growth.scope.constants.keys.filter { $0.hasPrefix(WhenScope.ITEM_PREFIX) }.sorted()
      return Words(inputs: growth.scope.ranges, items: items,
                   contexts: OrderedMap(growth.transformation.contexts.map { ($0.name, $0.values) }))
   }

   // -- training yields ----------------------------------------------------------------------------------------------

   /// What defeating a species adds to a stat's training.
   public struct Yield
   {
      public let stat: String

      /// The species field that holds it, and its value.
      public let field: String
      public let value: Json
      public let max: Int

      /// Whether the species gives a value of its own.
      public let own: Bool
   }

   /// A species' yields, for the stats the structure's training names a field for.
   public static func yields(_ project: BattleProject, _ name: String) throws -> [Yield]
   {
      let given = project.section("training")?.child("yields")
      let values = try SpeciesFieldEdits.values(project, of: name)

      return (given.map { Array($0.entries) } ?? []).compactMap { stat, field in
         values.first { $0.name == field.text }.map {
            Yield(stat: stat, field: $0.name, value: $0.value, max: $0.max, own: $0.own)
         }
      }
   }

   /// Sets a species' yield of a stat; nil or the field's own value makes it follow the field. Says whether something
   /// changed.
   @discardableResult
   public static func set_yield(_ project: BattleProject, _ name: String, _ stat: String, _ value: Int?) throws -> Bool
   {
      guard let row = try yields(project, name).first(where: { $0.stat == stat }) else
      {
         throw DocumentError("the training names no yield for \(JsonText.repr(stat)) (Structure > Growth: " +
                             "training yields)")
      }

      return try SpeciesFieldEdits.set_value(project, name, row.field, value.map(Json.int) ?? .null)
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   /// A rule's triggers, each once; nil for those the engine works out.
   static func check_triggers(_ given: [String]?) throws -> Json?
   {
      guard let given, !given.isEmpty else
      {
         return .none
      }

      guard given.allSatisfy(TRIGGERS.contains) else
      {
         throw DocumentError("on: triggers among \(BattleChecks.listed(TRIGGERS)) (got " +
                             "\(JsonText.repr(.strings(given))))")
      }

      return .some(.strings(given.distinct()))
   }

   private static func check_species(_ project: BattleProject, _ name: String?, _ what: String) throws
   {
      guard let name, project.names_of("species").contains(name) else
      {
         let shown = name.map { JsonText.repr($0) } ?? "None"
         throw DocumentError("\(what): a species of the battle (got \(shown))")
      }
   }

   /// Adds a change into another species under a condition, and says its place.
   @discardableResult
   public static func add(_ project: BattleProject, _ name: String, into: String, when: String, on: [String]? = nil,
                          takes_item: Bool = false, also: String? = nil, at index: Int? = nil) throws -> Int
   {
      let entry = try species(project, name)
      try check_species(project, into, INTO_KEY)
      try also.map { try check_species(project, $0, ALSO_KEY) }

      guard !when.is_blank else
      {
         throw DocumentError("when: the rule's expression (e.g. level >= 16)")
      }

      let count = rules(entry).count

      guard count < MAX_TRANSFORMS else
      {
         throw DocumentError("at most \(MAX_TRANSFORMS) rules per species (the engine's limit)")
      }

      let rule = JsonObject([(INTO_KEY, .string(into)), (WHEN_KEY, .string(when.trimmed))])
      rule.set(ON_KEY, try check_triggers(on))
      rule.set(TAKES_ITEM_KEY, takes_item ? .some(true) : .none)
      rule.set(ALSO_KEY, also.map(Json.string))
      let place = BattleEditing.place(index, in: count)

      return try project.guarded {
         entry.array_or_new(TRANSFORMS_KEY).items.insert(.object(rule), at: place)
         return place
      }
   }

   private static func rule(_ project: BattleProject, _ name: String,
                            _ index: Int) throws -> (list: JsonArray, rule: JsonObject, entry: JsonObject)
   {
      let entry = try species(project, name)
      let rules = rules(entry)

      guard rules.indices.contains(index), let list = entry.array(TRANSFORMS_KEY) else
      {
         throw DocumentError("\(name) has \(rules.count) rule(s): no rule \(index)")
      }

      return (list, rules[index], entry)
   }

   public static func remove(_ project: BattleProject, _ name: String, _ index: Int) throws
   {
      let (list, rule, entry) = try rule(project, name, index)

      try project.guarded {
         list.items.removeAll { $0.object === rule }

         if list.count == 0
         {
            entry.remove(TRANSFORMS_KEY)
         }
      }
   }

   /// Moves a change up or down. Says whether there was room.
   @discardableResult
   public static func move(_ project: BattleProject, _ name: String, _ index: Int, by delta: Int) throws -> Bool
   {
      let (list, moved, entry) = try rule(project, name, index)
      let rules = rules(entry)

      guard rules.indices.contains(index + delta), let first = list.items.firstIndex(where: { $0.object === moved }),
            let second = list.items.firstIndex(where: { $0.object === rules[index + delta] }) else
      {
         return false
      }

      try project.guarded { list.items.swapAt(first, second) }
      return true
   }

   /// Sets one field of a change: into, when, on, takes_item or also. Null, no triggers or a false takes_item leave the
   /// field out.
   public static func set(_ project: BattleProject, _ name: String, _ index: Int, _ field: String,
                          _ given: Json) throws
   {
      let rule = try rule(project, name, index).rule
      var value: Json? = given.text == "" ? Json?.none : given.present

      switch field
      {
         case INTO_KEY:
            try check_species(project, given.text, field)

         case ALSO_KEY:
            if let value
            {
               try check_species(project, value.text, field)
            }

         case ON_KEY:
            value = try check_triggers(given.array?.items.map(\.words))

         case TAKES_ITEM_KEY:
            value = given.is_truthy ? .some(true) : .none

         case WHEN_KEY:
            guard let when = given.text, !when.is_blank else
            {
               throw DocumentError("when: the rule's expression")
            }

            value = .string(when.trimmed)

         default:
            throw DocumentError("a rule's field is one of \(BattleChecks.listed(FIELDS)) (got \(JsonText.repr(field)))")
      }

      try project.guarded { rule.set(field, value) }
   }

   // -- following ----------------------------------------------------------------------------------------------------

   /// Finds the changes that name a species.
   static func follow_species(_ data: JsonObject, _ walk: inout ReferenceWalk)
   {
      for species in data.objects("species")
      {
         for (index, rule) in rules(species).enumerated()
         {
            let place = "species \(species["name"].words) transforms[\(index)]"
            walk.value(rule, INTO_KEY, "\(place).\(INTO_KEY)")
            walk.value(rule, ALSO_KEY, "\(place).\(ALSO_KEY)")
         }
      }
   }

   /// Finds the conditions that name an item, by its word alone or after "item.".
   static func follow_item(_ data: JsonObject, _ walk: inout ReferenceWalk)
   {
      let places = data.objects("species").flatMap { species in
         let place = "species \(species["name"].words)"
         return rules(species).enumerated().flatMap { index, rule in
            ExpressionPlace.at(rule, WHEN_KEY, "\(place) transforms[\(index)].when")
         } + species.objects(FormEdits.FORMS_KEY).flatMap { form in
            ExpressionPlace.at(form, WHEN_KEY, "\(place) form \(form["name"].words) when")
         }
      } + ExpressionPlace.at(data.child("transformation"), "blocked", "transformation.blocked")

      let (old, new) = (FieldReferences.item_words(walk.old), walk.new.map(FieldReferences.item_words))

      walk.words(places) { word, _ in
         // What follows a second dot is no part of the item's word.
         old.indices.first { word == old[$0] || word.hasPrefix(old[$0] + ".") }.map { place in
            (new?[place] ?? old[place]) + word.dropFirst(old[place].count)
         }
      }
   }
}
