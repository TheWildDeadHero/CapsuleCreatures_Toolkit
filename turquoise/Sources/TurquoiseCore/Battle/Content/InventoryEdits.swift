/// The items' bag fields and uses, and the shops (Content > Items, Content > Shops). Changes run inside
/// `BattleProject.edit`.
public enum InventoryEdits
{
   private static let ITEMS_KEY = "items"
   private static let ITEM_KIND = "item"
   private static let POCKET_KEY = "pocket"
   private static let PRICE_KEY = "price"
   private static let USE_KEY = "use"
   private static let TARGET_KEY = "target"
   private static let KEY_KEY = "key"
   private static let CONSUMED_KEY = "consumed"
   private static let HOLDABLE_KEY = "holdable"
   private static let EGGS_KEY = "allow_eggs"
   private static let FLAG_FIELDS = [KEY_KEY, CONSUMED_KEY, HOLDABLE_KEY, EGGS_KEY]

   /// What a new use does until its code is written: nothing.
   static let NEW_USE_CODE = "fail;"

   public static let FIELDS = BattleInventory.ITEM_FIELDS
   public static let USES = BattleInventory.ITEM_USES
   public static let TARGETS = BattleInventory.ITEM_TARGETS
   public static let MAX_PRICE = BattleInventory.MAX_PRICE

   /// The hook of the effect code for each kind of use.
   public static let USE_HOOKS = BattleInventory.USE_HOOKS.map(\.1)

   /// The hooks an item of a use needs.
   public static func hooks(for use: String) -> [String]
   {
      let used = [BattleInventory.FIELD_USES, BattleInventory.BATTLE_USES]
      return zip(used, USE_HOOKS).filter { $0.0.contains(use) }.map(\.1)
   }

   // -- items --------------------------------------------------------------------------------------------------------

   /// An item's bag and use fields.
   public struct Fields
   {
      public let pocket: String?
      public let price: Int
      public let use: String
      public let target: String
      public let key: Bool
      public let consumed: Bool
      public let holdable: Bool
      public let allow_eggs: Bool
   }

   /// An item's fields with the engine's values for what it leaves out; of fields the engine refuses, what is given.
   public static func fields(_ project: BattleProject, of name: String) throws -> Fields
   {
      let entry = try BattleEntries.entry(project, ITEMS_KEY, name)
      let pockets = PocketEdits.names(project).map(BattleInventory.Pocket.init(named:))

      if let found = try? BattleInventory.item_fields(entry, pockets, name)
      {
         return Fields(pocket: found.pocket_name, price: found.price, use: found.use, target: found.target,
                       key: found.key, consumed: found.consumed, holdable: found.holdable,
                       allow_eggs: found.allow_eggs)
      }

      let key = entry[KEY_KEY].flag == true
      return Fields(pocket: entry.text(POCKET_KEY), price: entry.integer(PRICE_KEY) ?? 0,
                    use: entry.text(USE_KEY) ?? USES[0], target: entry.text(TARGET_KEY) ?? TARGETS[0], key: key,
                    consumed: entry[CONSUMED_KEY].flag ?? !key, holdable: entry[HOLDABLE_KEY].flag ?? !key,
                    allow_eggs: entry[EGGS_KEY].flag == true)
   }

   private static func check(_ project: BattleProject, _ field: String, _ value: Json) throws
   {
      let shown = JsonText.repr(value)

      switch field
      {
         case PRICE_KEY:
            guard value.integer != nil else
            {
               throw DocumentError("price: a whole number 0-\(MAX_PRICE) (got \(shown))")
            }

         case POCKET_KEY:
            let pockets = PocketEdits.names(project)

            guard value.is_null || pockets.contains(value.text ?? "") else
            {
               throw DocumentError("pocket: one of \(BattleEditing.listed(pockets)) (got \(shown))")
            }

         case USE_KEY, TARGET_KEY:
            let choices = field == USE_KEY ? USES : TARGETS

            guard choices.contains(value.text ?? "") else
            {
               throw DocumentError("\(field): one of \(BattleChecks.listed(choices)) (got \(shown))")
            }

         default:
            guard value.flag != nil else
            {
               throw DocumentError("\(field): true or false (got \(shown))")
            }
      }
   }

   /// Sets one of an item's bag or use fields; the engine's own value is left out. A use whose hook the item's code
   /// lacks gets one that does nothing.
   public static func set(_ project: BattleProject, _ name: String, _ field: String, _ value: Json) throws
   {
      guard FIELDS.contains(field) else
      {
         throw DocumentError("an item's bag field is one of \(BattleChecks.listed(FIELDS)) " +
                             "(got \(JsonText.repr(field)))")
      }

      let entry = try BattleEntries.entry(project, ITEMS_KEY, name)
      try check(project, field, value)

      try project.guarded {
         entry[field] = value

         if field == USE_KEY
         {
            let own = use_logic(project, name)

            for hook in hooks(for: value.text ?? "") where own[hook] == .some(nil)
            {
               try add_handler(project, name, hook, "Item \(field)")
            }
         }

         let key = entry[KEY_KEY].flag == true
         let defaults: [String: Json] = [
            POCKET_KEY: .null, PRICE_KEY: 0, USE_KEY: .string(USES[0]), TARGET_KEY: .string(TARGETS[0]),
            KEY_KEY: false, CONSUMED_KEY: .bool(!key), HOLDABLE_KEY: .bool(!key), EGGS_KEY: false]

         for field in FIELDS where entry.has(field) && entry[field] == defaults[field]
         {
            entry.remove(field)
         }
      }
   }

   // -- use code -----------------------------------------------------------------------------------------------------

   private static func reference(_ item: String) -> String { "\(ITEM_KIND):\(item)" }

   /// The code of each hook for a use as text, or nil for one the item lacks.
   public static func use_logic(_ project: BattleProject, _ item: String) -> OrderedMap<String, String?>
   {
      var found = OrderedMap<String, String?>(USE_HOOKS.map { ($0, nil) })

      guard let tree = try? LogicOwners.tree(project, reference(item)) else
      {
         return found
      }

      for handler in tree.objects("handlers")
      {
         guard let hook = handler.text("on"), USE_HOOKS.contains(hook) else
         {
            continue
         }

         // The handler alone in a block of its own, without that block's lines and indent.
         let owner = JsonObject([("owner", tree["owner"]), ("handlers", .array(JsonArray([.object(handler)])))])
         let lines = ((try? LogicSource.text(owner)) ?? "").split(separator: "\n", omittingEmptySubsequences: false)
         let indent = EffectLanguage.INDENT.count
         found[hook] = lines.dropFirst().dropLast().map { String($0.dropFirst(indent)) }.joined(separator: "\n")
      }

      return found
   }

   /// Changes the handlers of an item's code, which is made when it has none.
   static func change_logic(_ project: BattleProject, _ item: String, _ label: String,
                            _ change: (JsonArray) throws -> Void) throws
   {
      if try !LogicOwners.rows(project, kind: ITEM_KIND).contains(where: { $0.name == item })
      {
         try LogicOwners.add(project, ITEM_KIND, item, label: label)
      }

      let tree = try LogicOwners.tree(project, reference(item))
      try change(tree.array_or_new("handlers"))
      try LogicOwners.set_tree(project, reference(item), tree, label: label)
   }

   private static func add_handler(_ project: BattleProject, _ item: String, _ hook: String, _ label: String) throws
   {
      try change_logic(project, item, label) {
         let body = JsonArray([.object(try LogicTree.statement(NEW_USE_CODE))])
         $0.items.append(["on": .string(hook), "body": .array(body)])
      }
   }

   /// Makes an item's use one that also runs a hook.
   static func grow_use(_ project: BattleProject, _ item: String, to hook: String) throws
   {
      let entry = try BattleEntries.entry(project, ITEMS_KEY, item)
      let needed = hooks(for: try fields(project, of: item).use)

      if !needed.contains(hook)
      {
         let grown = Set(needed + [hook])
         entry[USE_KEY] = .optional(USES.first { Set(hooks(for: $0)) == grown })
      }
   }

   /// Gives an item a hook for a use, which does nothing until its code is written; the item's use grows to it.
   public static func add_use_handler(_ project: BattleProject, _ item: String, _ hook: String,
                                      label: String = "Add use logic") throws
   {
      guard USE_HOOKS.contains(hook) else
      {
         throw DocumentError("a use hook is one of \(BattleChecks.listed(USE_HOOKS)) (got \(JsonText.repr(hook)))")
      }

      guard use_logic(project, item)[hook] == .some(nil) else
      {
         throw DocumentError("item \(JsonText.repr(item)) has `on \(hook)` already")
      }

      try grow_use(project, item, to: hook)
      try add_handler(project, item, hook, label)
   }
}
