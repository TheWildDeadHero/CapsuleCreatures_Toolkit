/// The species a creature turns into, and the forms it takes (parts of the engine's tools/battlec/growth.py).
public struct GrowthSpecies
{
   public static let MAX_TRANSFORMS = 8
   public static let MAX_FORMS = 15
   public static let MAX_FORM_NAMES = 0xFE

   /// The name of a species' own form.
   public static let BASE_FORM = "base"

   private static let TAKES_ITEM_FLAG = 1
   private static let TRANSFORM_KEYS: Set = ["into", "when", "on", "takes_item", "also"]
   private static let FORM_KEYS: Set = ["name", "types", "base", "passives", "front", "back", "when", "on"]

   /// A change into another species.
   public struct Transform
   {
      public let into: Int
      public let into_name: String

      /// A creature made beside it.
      public let also: Int
      public let also_name: String?

      /// The number of its condition.
      public let rule: Int
      public let flags: Int
      public let triggers: Int

      /// Whether it uses up the held item.
      public var takes_item: Bool { flags & TAKES_ITEM_FLAG != 0 }
   }

   /// A form: what it changes of its species.
   public struct Form
   {
      public let name: String
      public internal(set) var base: [Int]
      public internal(set) var types: [Int]
      public internal(set) var passives: [Int]
      public internal(set) var front: Int
      public internal(set) var back: Int
      public internal(set) var rule: Int?
      public internal(set) var triggers = 0

      /// The number of its name among all forms' names.
      public internal(set) var name_id = 0
   }

   public let name: String
   public private(set) var transforms: [Transform] = []
   public internal(set) var forms: [Form] = []

   /// The condition that gives the species' own form back.
   public private(set) var base_rule: Int?
   public private(set) var base_triggers = 0

   /// What the checks read.
   struct Context
   {
      let species: [BattleSpecies.Species]
      let types: BattleNames
      let passives: BattleNames
      let scope: WhenScope
      let transformation: Transformation
      let stats: [String]
      let passive_slots: Int
      let types_per_species: Int

      func index(of species: Json) -> Int?
      {
         return species.text.flatMap { name in self.species.firstIndex { $0.name == name } }
      }
   }

   /// Reads a species' changes and forms; its conditions join the list of all.
   init(_ entry: JsonObject, _ species: BattleSpecies.Species, _ context: Context, _ rules: inout [GrowthRules.Rule],
        _ where_: String) throws
   {
      name = species.name
      let most = GrowthSpecies.MAX_TRANSFORMS

      guard let transforms = entry.get("transforms", missing: []).array, transforms.count <= most else
      {
         throw ManifestError("\(where_).transforms: a list of at most \(most) rules")
      }

      for (index, value) in transforms.items.enumerated()
      {
         self.transforms.append(try transform(value, context, &rules, "\(where_).transforms[\(index)]"))
      }

      guard let forms = entry.get("forms", missing: []).array, forms.count <= GrowthSpecies.MAX_FORMS else
      {
         throw ManifestError("\(where_).forms: a list of at most \(GrowthSpecies.MAX_FORMS) forms")
      }

      guard forms.count == 0 || context.transformation.form_role != nil else
      {
         throw ManifestError("\(where_).forms: the structure's transformation.form_role names no record role for the " +
                             "form")
      }

      for (index, value) in forms.items.enumerated()
      {
         try read_form(value, species, context, &rules, "\(where_).forms[\(index)]")
      }
   }

   private func transform(_ value: Json, _ context: Context, _ rules: inout [GrowthRules.Rule],
                          _ where_: String) throws -> Transform
   {
      let entry = try BattleChecks.keys(value, GrowthSpecies.TRANSFORM_KEYS, where_)

      guard let into = context.index(of: entry["into"]), context.species[into].name != name else
      {
         throw ManifestError("\(where_).into: another species")
      }

      let also = entry["also"].is_null ? BattleChecks.NONE16 : context.index(of: entry["also"])

      guard let also else
      {
         throw ManifestError("\(where_).also: a species (made beside it into a free party slot)")
      }

      let takes_item = try BattleChecks.flag(entry, "takes_item", false, where_)

      guard entry.has("when") else
      {
         throw ManifestError("\(where_).when: required (the rule's expression)")
      }

      var rule = try GrowthRules.rule(entry["when"], on: entry["on"], context.scope, where_)
      rule.owner = "\(name) -> \(context.species[into].name)"
      rules.append(rule)

      return Transform(into: into, into_name: context.species[into].name, also: also, also_name: entry.text("also"),
                       rule: rules.count - 1, flags: takes_item ? GrowthSpecies.TAKES_ITEM_FLAG : 0,
                       triggers: rule.triggers)
   }

   private static func require_stored(_ transformation: Transformation, _ where_: String) throws
   {
      guard transformation.form_stored else
      {
         throw ManifestError("\(where_).when: a form chosen by rules is written to the record: the form role " +
                             "\(JsonText.repr(transformation.form_role_name ?? "")) must be stored")
      }
   }

   /// Reads the entry that gives a species its own form back.
   private mutating func read_base_form(_ entry: JsonObject, _ context: Context, _ rules: inout [GrowthRules.Rule],
                                        _ where_: String) throws
   {
      guard base_rule == nil, entry.has("when"), Set(entry.keys).isSubset(of: ["name", "when", "on"]) else
      {
         throw ManifestError("\(where_): a '\(GrowthSpecies.BASE_FORM)' entry gives the rule back to the species' " +
                             "own form: only when (and on), once")
      }

      try GrowthSpecies.require_stored(context.transformation, where_)
      var rule = try GrowthRules.rule(entry["when"], on: entry["on"], context.scope, where_)
      rule.owner = "\(name) form \(GrowthSpecies.BASE_FORM)"
      rules.append(rule)
      base_rule = rules.count - 1
      base_triggers = rule.triggers
   }

   private static func is_form_name(_ text: String) -> Bool
   {
      return text.utf8.first.map { $0.is_lower || $0.is_upper } ?? false &&
             text.utf8.allSatisfy { $0.is_lower || $0.is_upper || $0.is_digit || $0.is_underscore }
   }

   private mutating func read_form(_ value: Json, _ species: BattleSpecies.Species, _ context: Context,
                                   _ rules: inout [GrowthRules.Rule], _ where_: String) throws
   {
      let entry = try BattleChecks.keys(value, GrowthSpecies.FORM_KEYS, where_)
      let base_form = GrowthSpecies.BASE_FORM

      guard entry.text("name")?.lowercased() != base_form else
      {
         return try read_base_form(entry, context, &rules, where_)
      }

      guard let name = entry.text("name"), GrowthSpecies.is_form_name(name),
            !forms.contains(where: { $0.name.lowercased() == name.lowercased() }) else
      {
         throw ManifestError("\(where_).name: a new word ('\(base_form)' is the species itself)")
      }

      var form = Form(name: name, base: species.base, types: species.types, passives: species.passives,
                      front: species.front, back: species.back)
      try GrowthSpecies.read_overrides(entry, &form, context, where_)

      if entry.has("when")
      {
         try GrowthSpecies.require_stored(context.transformation, where_)
         var rule = try GrowthRules.rule(entry["when"], on: entry["on"], context.scope, where_)
         rule.owner = "\(self.name) form \(name)"
         rules.append(rule)
         form.rule = rules.count - 1
         form.triggers = rule.triggers
      }
      else if entry.has("on")
      {
         throw ManifestError("\(where_).on: only a form with `when` has triggers")
      }

      forms.append(form)
   }

   /// Reads what a form changes.
   private static func read_overrides(_ entry: JsonObject, _ form: inout Form, _ context: Context,
                                      _ where_: String) throws
   {
      let padded = { (values: [Int], count: Int) in
         values + Array(repeating: BattleChecks.NONE8, count: count - values.count)
      }

      if entry.has("types")
      {
         let most = context.types_per_species

         guard let types = entry.array("types"), (1...max(most, 1)).contains(types.count) else
         {
            throw ManifestError("\(where_).types: 1 to \(most) types")
         }

         form.types = padded(try types.items.map { try context.types.number($0, "\(where_).types") }, form.types.count)
      }

      if entry.has("base")
      {
         guard let base = entry.array("base"), base.count == context.stats.count else
         {
            throw ManifestError("\(where_).base: \(context.stats.count) base stats " +
                                "(\(context.stats.joined(separator: " ")))")
         }

         form.base = try base.items.map { try BattleChecks.integer($0, 1, BattleChecks.U16_MAX, "\(where_).base") }
      }

      if entry.has("passives")
      {
         guard let passives = entry.array("passives"), passives.count <= context.passive_slots else
         {
            throw ManifestError("\(where_).passives: up to \(context.passive_slots), one per passive slot")
         }

         form.passives = padded(try passives.items.map {
            $0.is_null ? BattleChecks.NONE8 : try context.passives.number($0, "\(where_).passives")
         }, context.passive_slots)
      }

      if entry.has("front")
      {
         form.front = entry["front"].is_truthy ? try SequenceValue.asset(entry["front"], "\(where_).front") : 0
      }

      if entry.has("back")
      {
         form.back = entry["back"].is_truthy ? try SequenceValue.asset(entry["back"], "\(where_).back") : 0
      }
   }

   /// Every form's name, the species' own first.
   public static func form_names(_ entries: [Json]) -> [String]
   {
      let names = entries.compactMap(\.object).flatMap { $0.objects("forms") }.compactMap { $0.text("name") }
      return [BASE_FORM] + names.filter { $0.lowercased() != BASE_FORM }.distinct().filter { $0 != BASE_FORM }
   }
}
