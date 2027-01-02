/// The places that keep creatures and give eggs (Structure > Nursery). Changes run inside `BattleProject.edit`; the
/// engine's words refuse one that leaves the battle data broken.
///
/// A structure has one nursery without a name, or a list of named ones. A name of nil is the first nursery.
public enum NurseryEdits
{
   private static let ONE_KEY = BattleNursery.NURSERY_KEY
   private static let LIST_KEY = BattleNursery.NURSERIES_KEY
   private static let NAME_KEY = "name"
   private static let SLOTS_KEY = "slots"
   private static let METHOD_KEY = "method"
   private static let CHECK_KEY = "check"
   private static let SCALE_KEY = "odds_scale"
   private static let VALUE_KEY = "value"
   private static let RENAME_LABEL = "Rename nursery"
   private static let IN_SCRIPTS = GameScripts.Statement(
      word: "nursery", kinds: ["deposit", "withdraw", "count", "levels", "fee", "ready", "odds", "take"], mark: "in")

   public static let DEFAULT_NAME = BattleNursery.DEFAULT_NURSERY_NAME
   public static let DEFAULT_ODDS_SCALE = BattleNursery.DEFAULT_ODDS_SCALE

   /// What a nursery's own expression calls the creature it keeps, and what else it reads.
   public static let RECORD_WORD = CombineScope.STAY_RECORD
   public static let VALUE_WORDS = CombineScope.STAY_PARTS

   /// What a stay in a nursery does besides an egg.
   public enum Effect: String
   {
      /// The creature gains experience.
      case gain

      /// Taking it back costs something.
      case fee
   }

   /// How an effect works.
   public enum Rule: Equatable
   {
      case off

      /// The ruleset's pipeline.
      case pipeline

      /// An expression of the nursery's own.
      case own(String)
   }

   /// A nursery with the engine's values for what it leaves out.
   public struct Row
   {
      public let slots: Int
      public let method: String

      /// The step effect that asks for an egg.
      public let check: String
      public let odds_scale: Int

      /// Whether a stay gains experience and costs something, and the nursery's own expressions for them.
      public let gain: Bool
      public let fee: Bool
      public let gain_value: String
      public let fee_value: String
      public let name: String
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   private static func most(_ limit: (BattlePlatform) -> Int, _ targets: [String]?) throws -> Int
   {
      return try StatEdits.chosen(targets).map(RecordEdits.limits).map(limit).min() ?? 0
   }

   /// The most slots, or nurseries, some platforms take; every platform without a wish.
   public static func max_slots(_ targets: [String]? = nil) throws -> Int { try most(\.max_nursery_slots, targets) }
   public static func max_nurseries(_ targets: [String]? = nil) throws -> Int { try most(\.max_nurseries, targets) }

   private static func nurseries(_ project: BattleProject) -> [JsonObject]
   {
      return is_named(project) ? project.rows(LIST_KEY) : project.section(ONE_KEY).map { [$0] } ?? []
   }

   /// Whether the structure lists its nurseries under names.
   public static func is_named(_ project: BattleProject) -> Bool
   {
      return project.data_of(LIST_KEY).array(LIST_KEY) != nil
   }

   private static func name(of nursery: JsonObject) -> String
   {
      return nursery.get(NAME_KEY, missing: .string(DEFAULT_NAME)).words
   }

   public static func names(_ project: BattleProject) -> [String] { nurseries(project).map(name) }

   private static func found(_ project: BattleProject, _ name: String?) -> JsonObject?
   {
      return nurseries(project).first { name == nil || self.name(of: $0) == name }
   }

   static func nursery(_ project: BattleProject, _ name: String?) throws -> JsonObject
   {
      guard let nursery = found(project, name) else
      {
         throw DocumentError("the structure states no nursery" + (name.map { " \(JsonText.repr($0))" } ?? ""))
      }

      return nursery
   }

   private static func own_value(_ nursery: JsonObject, _ effect: Effect) -> String
   {
      return nursery.child(effect.rawValue).map { $0.get(VALUE_KEY, missing: "").words } ?? ""
   }

   /// A nursery, or nil when there is none.
   public static func row(_ project: BattleProject, _ name: String? = nil) -> Row?
   {
      return found(project, name).map { nursery in
         let method = CombineEdits.methods(project).first { $0["name"] == nursery[METHOD_KEY] }
         let is_on = { (effect: Effect) in
            nursery[effect.rawValue].flag == true || nursery.child(effect.rawValue) != nil
         }

         return Row(slots: nursery.integer(SLOTS_KEY) ?? method.map { CombineEdits.count(of: $0).max } ?? 0,
                    method: nursery.get(METHOD_KEY, missing: "").words,
                                        check: nursery.get(CHECK_KEY, missing: "").words,
                    odds_scale: nursery.integer(SCALE_KEY) ?? DEFAULT_ODDS_SCALE, gain: is_on(.gain), fee: is_on(.fee),
                    gain_value: own_value(nursery, .gain), fee_value: own_value(nursery, .fee),
                                        name: self.name(of: nursery))
      }
   }

   /// The ways to combine creatures a nursery may run.
   public static func method_choices(_ project: BattleProject) -> [String]
   {
      return CombineEdits.methods(project).filter { $0.text("kind") == BattleNursery.NURSERY_KIND }
         .map { $0["name"].words }
   }

   /// The step effects that may ask for an egg.
   public static func step_choices(_ project: BattleProject) -> [String] { StepEffectEdits.names(project) }

   /// A name no nursery has yet.
   public static func new_name(_ project: BattleProject) -> String
   {
      let names = names(project)
      return ((names.count + 1)...).lazy.map { "\(DEFAULT_NAME)_\($0)" }.first { !names.contains($0) }!
   }

   /// The game's scripts that name a nursery.
   public static func script_users(_ project: BattleProject, _ name: String) throws -> [String]
   {
      return try GameScripts.users(project, IN_SCRIPTS, name)
   }

   // -- the nurseries ------------------------------------------------------------------------------------------------

   /// What a new nursery names.
   public static func defaults(_ project: BattleProject) throws -> (method: String, check: String)
   {
      return (try EggEdits.pick(method_choices(project), [],
                                 "a combination method of kind nursery (Structure > Combination)"),
              try EggEdits.pick(step_choices(project), ["check", "nursery"], "a step effect for the nursery's checks"))
   }

   private static func check_method(_ project: BattleProject, _ method: String) throws
   {
      let choices = method_choices(project)

      guard choices.contains(method) else
      {
         let known = choices.isEmpty ? "none of kind nursery" : BattleChecks.listed(choices)
         throw DocumentError("nursery method: one of \(known)")
      }
   }

   private static func check_step(_ project: BattleProject, _ step: String) throws
   {
      let choices = step_choices(project)

      guard choices.contains(step) else
      {
         let known = choices.isEmpty ? "no step effects" : BattleChecks.listed(choices)
         throw DocumentError("nursery check: one of \(known)")
      }
   }

   /// Gives the game one nursery, with a slot for each input of its method.
   public static func enable(_ project: BattleProject, method: String, check: String) throws
   {
      guard nurseries(project).isEmpty else
      {
         throw DocumentError("the structure states a nursery already")
      }

      try check_method(project, method)
      try check_step(project, check)

      try project.guarded {
         project.data_of(ONE_KEY)[ONE_KEY] = .object(JsonObject([(METHOD_KEY, .string(method)),
                                                                (CHECK_KEY, .string(check))]))
      }
   }

   /// Takes every nursery out of the game.
   public static func disable(_ project: BattleProject) throws
   {
      guard !nurseries(project).isEmpty else
      {
         return
      }

      try project.guarded { [ONE_KEY, LIST_KEY].forEach { project.data_of($0).remove($0) } }
   }

   private static func check_name(_ project: BattleProject, _ name: String, current: String? = nil) throws
   {
      let most = BattleNursery.MAX_NURSERY_NAME

      guard name.unicodeScalars.count <= most, BattleChecks.is_lower_name(name) else
      {
         throw DocumentError("a nursery's name: 1 to \(most) lower-case letters, digits and _ (a letter first)")
      }

      guard name == current || !names(project).contains(name) else
      {
         throw DocumentError("there is already a nursery \(JsonText.repr(name))")
      }
   }

   /// The list of the nurseries for a change; the one without a name becomes its first entry.
   private static func list(_ project: BattleProject) -> JsonArray
   {
      let data = project.data_of(LIST_KEY)

      if let list = data.array(LIST_KEY)
      {
         return list
      }

      let list = data.array_or_new(LIST_KEY)

      if let one = data.child(ONE_KEY)
      {
         let named = JsonObject([(NAME_KEY, .string(DEFAULT_NAME))])
         one.entries.forEach { named[$0] = $1 }
         list.items.append(.object(named))
      }

      data.remove(ONE_KEY)
      return list
   }

   /// Adds a nursery after the others. One without a name becomes the first of the list, which scripts that name none
   /// and older saves still mean.
   public static func add(_ project: BattleProject, _ name: String, method: String, check: String) throws
   {
      try check_name(project, name)
      let most = try max_nurseries()

      guard nurseries(project).count < most else
      {
         throw DocumentError("at most \(most) nurseries")
      }

      try check_method(project, method)
      try check_step(project, check)

      try project.guarded {
         list(project).items.append(.object(JsonObject([(NAME_KEY, .string(name)), (METHOD_KEY, .string(method)),
                                                        (CHECK_KEY, .string(check))])))
      }
   }

   /// Removes a nursery the game's scripts don't name.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      let removed = try nursery(project, name)
      let users = try script_users(project, name)

      guard users.isEmpty else
      {
         throw DocumentError("nursery \(JsonText.repr(name)) is used by \(BattleChecks.listed(users))")
      }

      guard nurseries(project).count > 1 else
      {
         return try disable(project)
      }

      try project.guarded { list(project).items.removeAll { $0.object === removed } }
   }

   /// Renames a nursery; the game's scripts follow. A save finds a nursery by its name, so what an older save has in it
   /// moves to free slots.
   /// - Returns: the scripts that followed.
   public static func rename(_ project: BattleProject, _ old: String, to new: String) throws -> [String]
   {
      _ = try nursery(project, old)
      try check_name(project, new, current: old)
      let index = names(project).firstIndex(of: old)!
      try project.guarded { list(project).objects[index][NAME_KEY] = .string(new) }
      return try GameScripts.follow(project, IN_SCRIPTS, old, to: new, label: RENAME_LABEL)
   }

   /// Moves a nursery up or down; the first is the one scripts without a name mean.
   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      _ = try nursery(project, name)
      let nurseries = nurseries(project)
      let index = names(project).firstIndex(of: name)!

      guard nurseries.indices.contains(index + delta) else
      {
         return
      }

      try project.guarded { list(project).swap(nurseries[index], nurseries[index + delta]) }
   }

   // -- a nursery's values -------------------------------------------------------------------------------------------

   private static func check_number(_ value: Int, _ key: String) throws
   {
      guard value >= 1 else
      {
         throw DocumentError("nursery \(key): a whole number 1 or more (got \(value))")
      }
   }

   public static func set_slots(_ project: BattleProject, _ name: String? = nil, _ slots: Int) throws
   {
      let nursery = try nursery(project, name)
      try check_number(slots, SLOTS_KEY)
      try project.guarded { nursery[SLOTS_KEY] = .int(slots) }
   }

   public static func set_method(_ project: BattleProject, _ name: String? = nil, _ method: String) throws
   {
      let nursery = try nursery(project, name)
      try check_method(project, method)
      try project.guarded { nursery[METHOD_KEY] = .string(method) }
   }

   public static func set_check(_ project: BattleProject, _ name: String? = nil, _ step: String) throws
   {
      let nursery = try nursery(project, name)
      try check_step(project, step)
      try project.guarded { nursery[CHECK_KEY] = .string(step) }
   }

   public static func set_odds_scale(_ project: BattleProject, _ name: String? = nil, _ scale: Int) throws
   {
      let nursery = try nursery(project, name)
      try check_number(scale, SCALE_KEY)
      try project.guarded { nursery.set(SCALE_KEY, scale == DEFAULT_ODDS_SCALE ? .none : .some(.int(scale))) }
   }

   /// Writes how a stay gains experience, or what it costs.
   public static func set(_ project: BattleProject, _ name: String? = nil, _ effect: Effect, _ rule: Rule) throws
   {
      let nursery = try nursery(project, name)

      try project.guarded {
         switch rule
         {
            case .off:
               nursery.remove(effect.rawValue)

            case .own(let text) where !text.is_blank:
               nursery[effect.rawValue] = .object(JsonObject([(VALUE_KEY, .string(text.trimmed))]))

            case .pipeline, .own:
               nursery[effect.rawValue] = true
         }
      }
   }

   // -- previews -----------------------------------------------------------------------------------------------------

   private static func record(_ species: String?, _ level: Int) -> JsonObject?
   {
      return species.map { JsonObject([("species", .string($0)), ("level", .int(level))]) }
   }

   /// What taking a creature back costs; nil while the battle data is broken.
   /// - Parameters:
   ///   - levels: the levels it has gained.
   ///   - level: its level when it was left.
   ///   - count: how many the nursery keeps.
   public static func fee(_ project: BattleProject, levels: Int, level: Int, count: Int, _ name: String? = nil,
                          species: String? = nil) throws -> Int?
   {
      guard let battle = try? project.compiled() else
      {
         return nil
      }

      let stay = NurseryStay(level: level, levels_gained: levels, count: count, slot: 0, record: record(species, level))
      return try battle.fee(of: stay, nursery: name)
   }

   /// The experience a creature gains with each step; nil while the battle data is broken.
   public static func gain(_ project: BattleProject, level: Int, slot: Int, _ name: String? = nil,
                           species: String? = nil, count: Int = 1) throws -> Int?
   {
      guard let battle = try? project.compiled() else
      {
         return nil
      }

      let stay = NurseryStay(level: level, levels_gained: 0, count: count, slot: slot, record: record(species, level))
      return try battle.gain(of: stay, nursery: name)
   }
}
