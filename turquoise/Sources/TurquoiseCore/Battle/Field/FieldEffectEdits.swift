/// The timed effects of the field (Structure > Field effects). Changes run inside `BattleProject.edit`.
public enum FieldEffectEdits
{
   private static let LABEL_KEY = "label"
   private static let UNIT_KEY = "unit"
   private static let STACK_KEY = "stack"
   private static let EXPIRY_KEY = "expiry"
   private static let PERSISTS_KEY = "persists"
   private static let DEFAULT_PERSISTS = true
   private static let RENAME_LABEL = "Rename field effect"

   /// The statement of effect code and scripts about an effect, and its kinds in scripts.
   private static let STATEMENT = "field_effect"
   private static let SCRIPT_KINDS = ["start", "active", "remaining"]
   private static let START = "start"
   private static let ITEM_KIND = "item"
   private static let USE_HOOK = InventoryEdits.USE_HOOKS[0]

   public static let UNITS = FieldRules.UNITS
   public static let STACKS = FieldRules.STACKS
   public static let DEFAULT_STACK = FieldRules.STACKS[0]
   public static let MAX_EXPIRY = FieldRules.MAX_EXPIRY_CHARS
   public static let MAX_AMOUNT = FieldRules.MAX_AMOUNT

   /// How long an item's new effect lasts.
   public static let DEFAULT_AMOUNT = 100

   static let RECORDS = NamedRecords(key: FieldRules.FIELD_EFFECTS_KEY, singular: "field effect",
                                     most: FieldRules.MAX_FIELD_EFFECTS) { project in
      let given = project.data_of(FieldRules.FIELD_EFFECTS_KEY)[FieldRules.FIELD_EFFECTS_KEY]
      _ = try FieldRules.field_effects(Manifests.strip(given), BattleProject.STRUCTURE_PLACE)
   }

   /// A field effect with the engine's values for what it leaves out.
   public struct Row
   {
      public let index: Int
      public let name: String

      /// What menus show.
      public let label: String

      /// What it counts, and what starting it again does.
      public let unit: String
      public let stack: String

      /// The message when it ends; empty for none.
      public let expiry: String

      /// Whether a save keeps it.
      public let persists: Bool

      /// The variable that counts it down, and the script that shows the message.
      public let `var`: String
      public let end_script: String

      /// The effect code that names it.
      public let users: [String]
   }

   // -- reading ------------------------------------------------------------------------------------------------------

   public static func names(_ project: BattleProject) -> [String] { RECORDS.names(project) }

   /// The variable that counts an effect down.
   public static func variable(_ name: String) -> String { FieldRules.VAR_PREFIX + name }

   private static func end_script(_ name: String) -> String { FieldRules.END_SCRIPT_PREFIX + name }

   public static func rows(_ project: BattleProject) throws -> [Row]
   {
      return try RECORDS.records(project).enumerated().map { index, effect in
         let name = effect.text(NamedRecords.NAME_KEY)!
         let expiry = effect.text(EXPIRY_KEY)
         return Row(index: index, name: name, label: effect.get(LABEL_KEY, missing: .string(name)).words,
                    unit: effect.get(UNIT_KEY, missing: "").words,
                    stack: effect.get(STACK_KEY, missing: .string(DEFAULT_STACK)).words, expiry: expiry ?? "",
                    persists: effect.get(PERSISTS_KEY, missing: .bool(DEFAULT_PERSISTS)).is_truthy,
                    var: variable(name), end_script: expiry == nil ? "" : end_script(name),
                    users: try RECORDS.users(project, name))
      }
   }

   /// What is wrong with the records alone, or nil.
   public static func problem(_ project: BattleProject) -> String? { RECORDS.problem(project) }

   // -- changing -----------------------------------------------------------------------------------------------------

   private static func check(_ value: String, _ what: String, _ choices: [String]) throws
   {
      guard choices.contains(value) else
      {
         throw DocumentError("\(what): one of \(BattleChecks.listed(choices)) (got \(JsonText.repr(value)))")
      }
   }

   /// Adds an effect that starts over when started again, ends without a message and is saved.
   public static func add(_ project: BattleProject, _ given: String, unit: String = UNITS[0],
                          at index: Int? = nil) throws
   {
      let name = try RECORDS.check_name(project, given)
      try check(unit, UNIT_KEY, UNITS)
      try RECORDS.check_room(project)
      try RECORDS.insert(project, JsonObject([(NamedRecords.NAME_KEY, .string(name)), (UNIT_KEY, .string(unit))]),
                         at: index)
   }

   /// Removes an effect no effect code names.
   public static func remove(_ project: BattleProject, _ name: String) throws
   {
      _ = try RECORDS.record(project, name)
      try RECORDS.remove(project, name, users: RECORDS.users(project, name))
   }

   /// Renames an effect; the effect code and the game's scripts follow. Says where.
   @discardableResult
   public static func rename(_ project: BattleProject, _ old: String, to given: String) throws -> [String]
   {
      let new = try RECORDS.check_name(project, given, current: old)
      let renamed = try RECORDS.record(project, old)
      let places = try RECORDS.guarded(project) {
         renamed[NamedRecords.NAME_KEY] = .string(new)
         return try LogicReferences.follow(project, [RECORDS.key], old, to: new, RENAME_LABEL)
      }
      let statement = GameScripts.Statement(word: STATEMENT, kinds: SCRIPT_KINDS)
      let implicit = [(variable(old), variable(new)), (end_script(old), end_script(new))]
      return places + (try GameScripts.follow(project, statement, old, to: new, implicit: implicit,
                                              label: RENAME_LABEL))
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

   /// Sets what an effect counts.
   public static func set_unit(_ project: BattleProject, _ name: String, _ unit: String) throws
   {
      try check(unit, UNIT_KEY, UNITS)
      try RECORDS.set(project, name, UNIT_KEY, .string(unit))
   }

   /// Sets what starting an effect does while it runs.
   public static func set_stack(_ project: BattleProject, _ name: String, _ stack: String) throws
   {
      try check(stack, STACK_KEY, STACKS)
      try RECORDS.set(project, name, STACK_KEY, stack == DEFAULT_STACK ? .none : .some(.string(stack)))
   }

   /// Sets the message when an effect ends; empty for none.
   public static func set_expiry(_ project: BattleProject, _ name: String, _ given: String) throws
   {
      let message = given.trimmed

      guard message.unicodeScalars.count <= MAX_EXPIRY else
      {
         throw DocumentError("an expiry message is at most \(MAX_EXPIRY) letters")
      }

      try RECORDS.set(project, name, EXPIRY_KEY, message.isEmpty ? .none : .some(.string(message)))
   }

   /// Sets whether a save keeps an effect.
   public static func set_persists(_ project: BattleProject, _ name: String, _ persists: Bool) throws
   {
      try RECORDS.set_flag(project, name, PERSISTS_KEY, persists, own: DEFAULT_PERSISTS)
   }

   // -- items that start one -----------------------------------------------------------------------------------------

   private static func is_start(_ statement: Json) -> Bool
   {
      return statement.object?.text("stmt") == STATEMENT && statement.object?.text("mode") == START
   }

   /// The effect an item starts when used on the field, and for how long; nil when it starts none.
   public static func of_item(_ project: BattleProject, _ item: String) throws -> (effect: String, amount: String)?
   {
      guard try LogicOwners.rows(project, kind: ITEM_KIND).contains(where: { $0.name == item }) else
      {
         return nil
      }

      let handlers = try LogicOwners.tree(project, "\(ITEM_KIND):\(item)").objects("handlers")
      let body = handlers.filter { $0.text("on") == USE_HOOK }.flatMap { $0.array("body")?.items ?? [] }

      guard let start = body.first(where: is_start)?.object else
      {
         return nil
      }

      return (start["effect"].words, try LogicTree.text(start["amount"]))
   }

   /// Makes an item start an effect when used on the field, after what its code does already. A start it has goes.
   public static func set_for_item(_ project: BattleProject, _ item: String, _ effect: String, amount: Int,
                                   label: String = "Item field effect") throws
   {
      _ = try RECORDS.record(project, effect)

      guard (1...MAX_AMOUNT).contains(amount) else
      {
         throw DocumentError("a field effect runs 1 to \(MAX_AMOUNT) steps or minutes (got \(amount))")
      }

      try RECORDS.guarded(project) {
         try InventoryEdits.grow_use(project, item, to: USE_HOOK)
         let text = "\(STATEMENT) \(START) \(EffectFormatter.format_id(effect)) \(amount);"
         let start = Json.object(try LogicTree.statement(text))

         try InventoryEdits.change_logic(project, item, label) { handlers in
            guard let handler = handlers.objects.first(where: { $0.text("on") == USE_HOOK }) else
            {
               handlers.append(["on": .string(USE_HOOK), "body": .array(JsonArray([start]))])
               return
            }

            // The stand-in of a new use does nothing; the start replaces it.
            let stand_in = Json.object(try LogicTree.statement(InventoryEdits.NEW_USE_CODE))
            let kept = handler.array("body")?.items.filter { $0 != stand_in && !is_start($0) } ?? []
            handler["body"] = .array(JsonArray(kept + [start]))
         }
      }
   }
}
