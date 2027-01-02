/// What happens every few steps on the field (Structure > Step effects). Changes run inside `BattleProject.edit`.
public enum StepEffectEdits
{
   private static let EVERY_KEY = "every"
   private static let DAMAGE_KEY = "damage"
   private static let MESSAGES_KEY = "messages"
   private static let SCRIPT_KEY = "script"
   private static let RENAME_LABEL = "Rename step effect"
   private static let HOOK = "steps"

   /// The steps between two runs of a new effect.
   public static let DEFAULT_EVERY = 4
   public static let MAX_EVERY = FieldRules.MAX_EVERY
   public static let DAMAGE_RULES = FieldRules.DAMAGE_RULES
   public static let DEFAULT_DAMAGE = FieldRules.DAMAGE_RULES[0]
   public static let MOMENTS = FieldRules.STEP_MOMENTS

   /// The variables an effect's script reads: whom it is about, and what happened.
   public static let SCRIPT_VARIABLES = [ScriptCompiler.StepNames.MEMBER, ScriptCompiler.StepNames.OUTCOME]

   static let RECORDS = NamedRecords(key: FieldRules.STEP_EFFECTS_KEY, singular: "step effect",
                                     most: FieldRules.MAX_STEP_EFFECTS) { project in
      let messages = BattleMessages.declared_messages(project.section(MESSAGES_KEY) ?? JsonObject())
      let given = project.data_of(FieldRules.STEP_EFFECTS_KEY)[FieldRules.STEP_EFFECTS_KEY]
      _ = try FieldRules.step_effects(Manifests.strip(given), messages, BattleProject.STRUCTURE_PLACE)
   }

   /// A step effect with the engine's values for what it leaves out.
   public struct Row
   {
      public let index: Int
      public let name: String

      /// What menus show.
      public let label: String

      /// The steps between two runs.
      public let every: Int
      public let damage: String

      /// The message of each moment that has one.
      public let messages: OrderedMap<String, String>

      /// The game's script after a run that changed something; empty for none.
      public let script: String

      /// The variable that counts its steps.
      public let `var`: String

      /// The effect code that names it.
      public let users: [String]
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func names(_ project: BattleProject) -> [String] { RECORDS.names(project) }

   /// The variable that counts an effect's steps.
   public static func variable(_ name: String) -> String { FieldRules.STEP_VAR_PREFIX + name }

   public static func rows(_ project: BattleProject) throws -> [Row]
   {
      return try RECORDS.records(project).enumerated().map { index, effect in
         let name = effect.text(NamedRecords.NAME_KEY)!
         let messages = effect.child(MESSAGES_KEY)?.entries.compactMap { key, value in value.text.map { (key, $0) } }
         return Row(index: index, name: name, label: effect.get("label", missing: .string(name)).words,
                    every: effect.integer(EVERY_KEY) ?? 0,
                    damage: effect.get(DAMAGE_KEY, missing: .string(DEFAULT_DAMAGE)).words,
                    messages: OrderedMap(messages ?? []), script: effect.text(SCRIPT_KEY) ?? "", var: variable(name),
                    users: try RECORDS.users(project, name))
      }
   }

   /// What is wrong with the records alone, or nil.
   public static func problem(_ project: BattleProject) -> String? { RECORDS.problem(project) }

   /// The battle's messages a moment may show.
   public static func message_choices(_ project: BattleProject) -> [String]
   {
      return BattleMessages.declared_messages(project.section(MESSAGES_KEY) ?? JsonObject()).compactMap { $0 }
   }

   /// The game's scripts an effect may run.
   public static func script_choices(_ project: BattleProject) -> [String]
   {
      return GameScripts(project)?.names[.script] ?? []
   }

   /// An owner whose code runs with the steps.
   public struct Handler
   {
      public let kind: String
      public let name: String
      public let file: String
   }

   /// The code that runs with the steps, in the engine's order for a party member.
   public static func handlers(_ project: BattleProject) throws -> [Handler]
   {
      let order = [LogicOwners.GLOBAL_KIND, "status", "passive", "item"]
      let found = try LogicOwners.rows(project).filter { row in
         try LogicOwners.handlers(project, "\(row.kind):\(row.name)").contains { $0.member == "on" && $0.name == HOOK }
      }
      let places = found.map { row in order.firstIndex(of: row.kind) ?? order.count }
      return found.indices.sorted { (places[$0], $0) < (places[$1], $1) }.map {
         Handler(kind: found[$0].kind, name: found[$0].name, file: found[$0].file)
      }
   }

   /// Finds the messages the effects show; with a new key they follow.
   static func follow_message(_ data: JsonObject, _ key: String, to new: String?) -> [String]
   {
      var walk = ReferenceWalk(key, to: new)

      for effect in data.objects(RECORDS.key) where effect.text(NamedRecords.NAME_KEY) != nil
      {
         let messages = effect.child(MESSAGES_KEY)
         let place = "\(RECORDS.key) \(effect[NamedRecords.NAME_KEY].words): \(MESSAGES_KEY)"
         messages?.keys.forEach { walk.value(messages, $0, "\(place).\($0)") }
      }

      return walk.found
   }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func check_every(_ every: Int) throws
   {
      guard (1...MAX_EVERY).contains(every) else
      {
         throw DocumentError("every: 1 to \(MAX_EVERY) steps (got \(every))")
      }
   }

   /// Adds an effect without messages or script.
   public static func add(_ project: BattleProject, _ given: String, every: Int = DEFAULT_EVERY,
                          at index: Int? = nil) throws
   {
      let name = try RECORDS.check_name(project, given)
      try check_every(every)
      try RECORDS.check_room(project)
      try RECORDS.insert(project, JsonObject([(NamedRecords.NAME_KEY, .string(name)), (EVERY_KEY, .int(every))]),
                         at: index)
   }

   /// The code, the eggs, nurseries and calls that name an effect; with a new name the last three follow.
   private static func follow_data(_ project: BattleProject, _ name: String, to new: String?) -> [String]
   {
      let data = project.merged()
      return EggReferences.follow_step_effect(data, name, to: new) +
             CallReferences.follow_step_effect(data, name, to: new)
   }

   /// Removes an effect nothing names.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      _ = try RECORDS.record(project, name)
      try RECORDS.remove(project, name,
                         users: RECORDS.users(project, name) + follow_data(project, name, to: nil))
   }

   /// Renames an effect; the effect code, the data that names it and the game's scripts follow. Says where.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> [String]
   {
      let new = try RECORDS.check_name(project, given, current: old)
      let renamed = try RECORDS.record(project, old)
      let places = try RECORDS.guarded(project) {
         renamed[NamedRecords.NAME_KEY] = .string(new)
         let followed = follow_data(project, old, to: new)
         return try LogicReferences.follow(project, [RECORDS.key], old, to: new, RENAME_LABEL) +
                followed.map { "structure: \($0)" }
      }

      return places + (try GameScripts.follow(project, nil, old, to: new,
                                              implicit: [(variable(old), variable(new))], label: RENAME_LABEL))
   }

   public static func move(_ project: BattleProject, _ name: String, by delta: Int) throws
   {
      try RECORDS.move(project, name, by: delta)
   }

   /// Sets what menus show; empty for the name.
   public static func set_label(_ project: BattleProject, _ name: String, _ label: String) throws
   {
      try RECORDS.set_label(project, name, label)
   }

   /// Sets the steps between two runs.
   public static func set_every(_ project: BattleProject, _ name: String, _ every: Int) throws
   {
      try check_every(every)
      try RECORDS.set(project, name, EVERY_KEY, .int(every))
   }

   /// Sets what happens to a member whose hit points the run used up.
   public static func set_damage(_ project: BattleProject, _ name: String, _ damage: String) throws
   {
      guard DAMAGE_RULES.contains(damage) else
      {
         throw DocumentError("damage: one of \(BattleChecks.listed(DAMAGE_RULES)) (got \(JsonText.repr(damage)))")
      }

      try RECORDS.set(project, name, DAMAGE_KEY, damage == DEFAULT_DAMAGE ? .none : .some(.string(damage)))
   }

   /// Sets the message of a moment; nil or empty for none.
   public static func set_message(_ project: BattleProject, _ name: String, _ moment: String,
                                  _ given: String?) throws
   {
      guard MOMENTS.contains(moment) else
      {
         throw DocumentError("moment: one of \(BattleChecks.listed(MOMENTS)) (got \(JsonText.repr(moment)))")
      }

      let message = given.flatMap { $0.isEmpty ? nil : $0 }

      if let message, !message_choices(project).contains(message)
      {
         throw DocumentError("\(JsonText.repr(message)) is not one of the battle's messages")
      }

      let effect = try RECORDS.record(project, name)

      try RECORDS.guarded(project) {
         let messages = effect.child(MESSAGES_KEY) ?? JsonObject()
         messages.set(moment, message.map(Json.string))
         let ordered = JsonObject(MOMENTS.filter(messages.has).map { ($0, messages[$0]) })
         effect.set(MESSAGES_KEY, messages.count == 0 ? .none : .some(.object(ordered)))
      }
   }

   /// Sets the game's script after a run that changed something; nil or empty for none.
   public static func set_script(_ project: BattleProject, _ name: String, _ given: String?) throws
   {
      let script = given?.trimmed ?? ""
      try RECORDS.set(project, name, SCRIPT_KEY, script.isEmpty ? .none : .some(.string(script)))
   }
}
