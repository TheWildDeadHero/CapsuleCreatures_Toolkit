/// A game's eggs (parts of the engine's tools/battlec/nursery.py).
public struct BattleEggs
{
   public static let EGGS_KEY = "eggs"
   public static let ALLOW_EGGS = "allow_eggs"
   public static let DEFAULT_EGG_NAME = "Egg"
   public static let MAX_NAME_CHARS = 10
   public static let TRANSFER_EGGS_KEY = "transfer_eggs"
   public static let TRANSFER_EGGS = ["refuse", "hatch"]
   private static let EGG_TRANSFER_NAME = "egg"
   private static let EGG_DELIVERY = "egg"
   private static let KEYS: Set = ["role", "counter", "cycles_field", "step_effect", "hatch_script", "name", "sprite",
                                   "sprite_field"]

   /// The bit of every section that may take eggs, and of eggs that hatch on their way to another game.
   private static let SECTION_FLAGS = [("rules", 1), ("recruit", 2), ("lead", 4), ("transformation", 8)]
   /// Set when an egg from another game arrives hatched where records have no role for eggs.
   static let TRANSFER_HATCH_FLAG = 16

   public let role: Int
   public let role_name: String
   public let counter: Int
   public let counter_name: String
   public let counter_max: Int
   public let cycles_field: Int
   public let cycles_name: String
   public let step_effect: Int
   public let step_name: String
   public let hatch_script: String?
   public let name: String
   public let name_text: [Int]
   public let sprite: Int
   public let sprite_name: String?
   public let sprite_field: Int
   public let sprite_field_name: String?
   public let flags: Int

   /// A bit for each field action and step effect that takes eggs.
   public let field_actions: Int
   public let step_effects: Int

   /// A kept role of the layout's own with one element.
   static func single_role(_ value: Json, _ layout: RecordLayout, _ where_: String) throws -> (id: Int, top: Int)
   {
      guard let name = value.text, layout.custom.contains(where: { $0.name == name }) else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) is not a stored custom role of the layout")
      }

      guard let shape = layout.role_info(name), shape.count == 1 else
      {
         throw ManifestError("\(where_): \(JsonText.repr(value)) must be a custom role of one element")
      }

      return (shape.id, layout.role_max_value(name))
   }

   private static func index(_ value: Json, _ names: [String], _ what: String, _ where_: String) throws -> Int
   {
      guard let index = value.text.flatMap(names.firstIndex) else
      {
         let known = names.isEmpty ? "none declared" : BattleChecks.listed(names)
         throw ManifestError("\(where_): \(JsonText.repr(value)) is not a \(what) (\(known))")
      }

      return index
   }

   /// A step effect's number.
   static func step_index(_ value: Json, _ steps: [FieldRules.StepEffect], _ where_: String) throws -> Int
   {
      return try index(value, steps.map(\.name), "step effect", where_)
   }

   /// What the section's checks read.
   struct Context
   {
      let layout: RecordLayout
      let species: [BattleSpecies.Species]
      let fields: [SpeciesFields.Field]
      let steps: [FieldRules.StepEffect]
      let methods: [CombineMethod]
      let texts: BattleTexts
   }

   /// Reads the section; nil when the structure has none.
   init?(_ battle: JsonObject, _ context: Context, _ where_: String) throws
   {
      let methods = context.methods.filter { $0.delivery == BattleEggs.EGG_DELIVERY }

      guard !battle[BattleEggs.EGGS_KEY].is_null else
      {
         if let method = methods.first
         {
            throw ManifestError("\(where_): combine_methods \(JsonText.repr(method.name)) delivers eggs: the " +
                                "structure needs its \(BattleEggs.EGGS_KEY) section")
         }

         return nil
      }

      let place = "\(where_): \(BattleEggs.EGGS_KEY)"
      let given = try BattleChecks.keys(battle[BattleEggs.EGGS_KEY], BattleEggs.KEYS, place)
      let fields = context.fields.map(\.name)
      (role, _) = try BattleEggs.single_role(given["role"], context.layout, "\(place).role")
      (counter, counter_max) = try BattleEggs.single_role(given["counter"], context.layout, "\(place).counter")

      guard given.text("counter") != given.text("role") else
      {
         throw ManifestError("\(place): role and counter must be two roles")
      }

      cycles_field = try BattleEggs.index(given["cycles_field"], fields, "species field", "\(place).cycles_field")
      step_effect = try BattleEggs.step_index(given["step_effect"], context.steps, "\(place).step_effect")
      cycles_name = fields[cycles_field]
      let most = context.species.map { [cycles_name] in $0.fields[cycles_name]! }.max() ?? 0

      if let method = methods.first(where: { [counter_max] in most * $0.cycle_steps > counter_max })
      {
         throw ManifestError("\(place).counter: \(JsonText.repr(given["counter"])) holds up to \(counter_max); " +
                             "\(JsonText.repr(method.name)) seeds up to \(most) x \(method.cycle_steps) = " +
                             "\(most * method.cycle_steps) steps")
      }

      guard given["hatch_script"].is_null || given.text("hatch_script") != nil else
      {
         throw ManifestError("\(place).hatch_script: a script name (or leave it out)")
      }

      guard let name = given.short_text("name", missing: .string(BattleEggs.DEFAULT_EGG_NAME),
                                        BattleEggs.MAX_NAME_CHARS) else
      {
         throw ManifestError("\(place).name: 1 to \(BattleEggs.MAX_NAME_CHARS) letters")
      }

      guard given["sprite"].is_null || given.text("sprite")?.isEmpty == false else
      {
         throw ManifestError("\(place).sprite: an asset name (or leave it out)")
      }

      sprite_field = given["sprite_field"].is_null
                     ? BattleChecks.NONE8
                     : try BattleEggs.index(given["sprite_field"], fields, "species field", "\(place).sprite_field")
      flags = try BattleEggs.flags(battle, where_)
      field_actions = try BattleEggs.takers(battle, FieldActions.FIELD_ACTIONS_KEY, where_)
      step_effects = try BattleEggs.takers(battle, FieldRules.STEP_EFFECTS_KEY, where_)
      name_text = try context.texts.text(.string(name), "\(place).name")
      sprite = given["sprite"].is_null ? 0 : try SequenceValue.asset(given["sprite"], "\(place).sprite")

      self.name = name
      (role_name, counter_name) = (given.text("role")!, given.text("counter")!)
      (step_name, hatch_script) = (given.text("step_effect")!, given.text("hatch_script"))
      (sprite_name, sprite_field_name) = (given.text("sprite"), given.text("sprite_field"))
   }

   private static func flags(_ battle: JsonObject, _ where_: String) throws -> Int
   {
      let found = try SECTION_FLAGS.reduce(0) { found, section in
         let given = battle.child(section.0) ?? JsonObject()
         return found | (try BattleChecks.flag(given, ALLOW_EGGS, false, "\(where_): \(section.0)") ? section.1 : 0)
      }

      return found | (try transfer_flag(battle, where_))
   }

   /// What happens to an egg from another game.
   static func transfer_flag(_ battle: JsonObject, _ where_: String) throws -> Int
   {
      guard let rule = battle.get(TRANSFER_EGGS_KEY, missing: .string(TRANSFER_EGGS[0])).text,
            TRANSFER_EGGS.contains(rule) else
      {
         throw ManifestError("\(where_): \(TRANSFER_EGGS_KEY): one of \(BattleChecks.listed(TRANSFER_EGGS))")
      }

      return rule == TRANSFER_EGGS[1] ? TRANSFER_HATCH_FLAG : 0
   }

   /// A bit for each entry of a list that takes eggs.
   private static func takers(_ battle: JsonObject, _ key: String, _ where_: String) throws -> Int
   {
      return try (battle.array(key)?.items ?? []).enumerated().reduce(0) { found, entry in
         guard let given = entry.element.object else
         {
            return found
         }

         let takes = try BattleChecks.flag(given, ALLOW_EGGS, false, "\(where_): \(key)[\(entry.offset)]")
         return found | (takes ? 1 << entry.offset : 0)
      }
   }

   /// Gives the egg role the name every game knows it by.
   func share_role(_ layout: inout RecordLayout, _ where_: String) throws
   {
      let key = RecordRoleTable.role_key(BattleEggs.EGG_TRANSFER_NAME)

      if let other = layout.custom.first(where: { $0.name != role_name && $0.transfer_key == key })
      {
         throw ManifestError("\(where_): monster_layout: the custom role \(JsonText.repr(other.name)) has the egg " +
                             "role's transfer key (the name '\(BattleEggs.EGG_TRANSFER_NAME)'); rename it or make it " +
                             "the egg role")
      }

      for index in layout.custom.indices where layout.custom[index].name == role_name
      {
         layout.custom[index].shared_name = BattleEggs.EGG_TRANSFER_NAME
      }
   }
}
