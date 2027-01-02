/// The bag's pockets, the items' bag and use fields, and the shops (the engine's tools/battlec/inventory.py).
public struct BattleInventory
{
   public static let SORT_RULES = ["added", "index", "name"]
   public static let DEFAULT_QUANTITY_MAX = 99

   /// How many slots one item may fill.
   public static let POCKET_STACKS = ["one", "many"]

   private static let POCKET_FLAG_BITS = (many_stacks: 1, keeps_empty: 2, store: 4)

   public static let MAX_QUANTITY = BattleChecks.U16_MAX
   public static let ITEM_USES = ["none", "field", "battle", "both"]
   public static let ITEM_TARGETS = ["none", "member", "move_slot", "battler"]
   public static let FIELD_USES: Set = ["field", "both"]
   public static let BATTLE_USES: Set = ["battle", "both"]

   /// The event of each kind of use.
   public static let USE_HOOKS = [("field", "use_field"), ("battle", "use_battle")]

   /// Targets only a battle has.
   public static let BATTLE_TARGETS: Set = ["battler"]

   public static let MAX_PRICE = 999_999
   private static let ITEM_FLAG_BITS = (consumed: 1, holdable: 2, key: 4, allow_eggs: 8)
   public static let ITEM_FIELDS = ["pocket", "price", "use", "consumed", "holdable", "key", "target", "allow_eggs"]
   public static let MAX_SHOPS = 255
   public static let MAX_SHOP_ITEMS = 255
   public static let NO_POCKET = BattleChecks.NONE8
   private static let ITEM_KEY_NAMESPACE = "item"

   /// The save key that means "no item".
   static let NO_SAVE_KEY = 0
   private static let KEY_DIGITS = 8

   private static let POCKET_KEYS: Set = ["name", "label", "capacity", "quantity_max", "sort", "stacks", "close_up",
                                          "store"]
   private static let SHOP_KEYS: Set = ["name", "items"]

   /// A pocket: a part of the bag's slots.
   public struct Pocket
   {
      public let name: String
      public let label: [Int]
      public let label_text: String
      public let capacity: Int
      public let quantity_max: Int
      public let sort: String
      public let sort_id: Int
      public let first: Int
      public let stacks: String
      public let close_up: Bool
      public let store: Bool
      public let flags: Int
   }

   /// How an item is kept and used.
   public struct ItemFields
   {
      public let pocket: Int
      public let pocket_name: String?
      public let price: Int
      public let use: String
      public let use_id: Int
      public let target: String
      public let target_id: Int
      public let consumed: Bool
      public let holdable: Bool
      public let key: Bool
      public let allow_eggs: Bool
      public let flags: Int
      public let save_key: Int

      /// Whether it is used in battle.
      public var runs_in_battle: Bool { BATTLE_USES.contains(use) }

      /// Whether it is used outside battle.
      public var runs_in_field: Bool { FIELD_USES.contains(use) }
   }

   /// What a shop sells.
   public struct Shop
   {
      public let name: String
      public let label: [Int]

      /// The items' numbers, from 1 on.
      public let items: [Int]
   }

   public let pockets: [Pocket]

   /// The items' fields, in the items' order.
   public let items: [ItemFields]

   public let shops: [Shop]
   public var slot_count: Int { pockets.reduce(0) { $0 + $1.capacity } }

   // -- pockets ------------------------------------------------------------------------------------------------------

   private static func option(_ entry: JsonObject, _ key: String, _ options: [String], _ where_: String) throws -> Int
   {
      let value = entry.get(key, missing: .string(options[0]))

      guard let index = value.text.flatMap(options.firstIndex) else
      {
         throw ManifestError("\(where_).\(key): one of \(BattleChecks.listed(options)), got \(JsonText.repr(value))")
      }

      return index
   }

   private static func shown_flag(_ entry: JsonObject, _ key: String, _ missing: Bool, _ where_: String) throws -> Bool
   {
      let value = entry.get(key, missing: .bool(missing))

      guard let flag = value.flag else
      {
         throw ManifestError("\(where_).\(key): true or false, got \(JsonText.repr(value))")
      }

      return flag
   }

   /// Reads the pockets.
   static func pockets(_ value: Json, _ platform: BattlePlatform, _ where_: String,
                       _ texts: BattleTexts) throws -> [Pocket]
   {
      let place = "\(where_): pockets"

      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= platform.max_pockets else
      {
         throw ManifestError("\(place): a list of at most \(platform.max_pockets) pockets (this platform's " +
                             "max_pockets)")
      }

      var found: [Pocket] = []
      var first = 0

      for (index, value) in entries.items.enumerated()
      {
         found.append(try pocket(value, found, first, platform, "\(place)[\(index)]", texts))
         first += found[index].capacity
      }

      guard first <= platform.max_bag_slots else
      {
         throw ManifestError("\(place): \(first) slots in all, this platform's bag holds \(platform.max_bag_slots) " +
                             "(max_bag_slots)")
      }

      return found
   }

   private static func pocket(_ value: Json, _ before: [Pocket], _ first: Int, _ platform: BattlePlatform,
                              _ where_: String, _ texts: BattleTexts) throws -> Pocket
   {
      let entry = try BattleChecks.keys(value, POCKET_KEYS, where_)

      guard let name = entry.text("name"), BattleChecks.is_lower_name(name) else
      {
         throw ManifestError("\(where_).name: a lower-case identifier, got \(JsonText.repr(entry["name"]))")
      }

      guard !before.contains(where: { $0.name == name }) else
      {
         throw ManifestError("\(where_).name: \(JsonText.repr(name)) declared twice")
      }

      let label = entry.get("label", missing: .string(name))
      let capacity = try BattleChecks.integer(entry["capacity"], 1, platform.max_bag_slots, "\(where_).capacity")
      let most = try BattleChecks.integer(entry.get("quantity_max", missing: .int(DEFAULT_QUANTITY_MAX)), 1,
                                          MAX_QUANTITY, "\(where_).quantity_max")
      let sort = try option(entry, "sort", SORT_RULES, where_)
      let stacks = try option(entry, "stacks", POCKET_STACKS, where_)
      let close_up = try shown_flag(entry, "close_up", true, where_)
      let store = try shown_flag(entry, "store", false, where_)
      let flags = (stacks == 0 ? 0 : POCKET_FLAG_BITS.many_stacks) | (close_up ? 0 : POCKET_FLAG_BITS.keeps_empty) |
                  (store ? POCKET_FLAG_BITS.store : 0)

      return Pocket(name: name, label: try texts.text(label, "\(where_).label"), label_text: label.text ?? "",
                    capacity: capacity, quantity_max: most, sort: SORT_RULES[sort], sort_id: sort, first: first,
                    stacks: POCKET_STACKS[stacks], close_up: close_up, store: store, flags: flags)
   }

   // -- items --------------------------------------------------------------------------------------------------------

   private static func pocket_number(_ value: Json, _ pockets: [Pocket], _ where_: String) throws -> Int
   {
      guard !value.is_null else
      {
         return NO_POCKET
      }

      guard let index = pockets.firstIndex(where: { $0.name == value.text }) else
      {
         let known = pockets.isEmpty ? "none" : BattleChecks.listed(pockets.map(\.name))
         throw ManifestError("\(where_).pocket: unknown pocket \(JsonText.repr(value)) (pockets: \(known))")
      }

      guard !pockets[index].store else
      {
         throw ManifestError("\(where_).pocket: \(JsonText.repr(value)) is a store (any item goes into it; it is no " +
                             "item's pocket)")
      }

      return index
   }

   /// Reads an item's bag and use fields, without the checks of its code.
   static func item_fields(_ entry: JsonObject, _ pockets: [Pocket], _ where_: String) throws -> ItemFields
   {
      let pocket = try pocket_number(entry["pocket"], pockets, where_)
      let use = try option(entry, "use", ITEM_USES, where_)
      let target = try option(entry, "target", ITEM_TARGETS, where_)

      guard !BATTLE_TARGETS.contains(ITEM_TARGETS[target]) || ITEM_USES[use] == "battle" else
      {
         throw ManifestError("\(where_).target: \(JsonText.repr(ITEM_TARGETS[target])) is a battle's target; the " +
                             "item's use must be \"battle\"")
      }

      let flag = { (key: String) in entry[key].is_null ? nil : try shown_flag(entry, key, false, where_) }
      let is_key = try flag("key") ?? false
      let consumed = try flag("consumed") ?? !is_key
      let holdable = try flag("holdable") ?? !is_key
      let allow_eggs = try flag("allow_eggs") ?? false

      guard !is_key || !consumed else
      {
         throw ManifestError("\(where_): a key item is never consumed (consumed must be false)")
      }

      let price = try BattleChecks.integer(entry.get("price", missing: 0), 0, MAX_PRICE, "\(where_).price")
      let bits = ITEM_FLAG_BITS
      let flags = (consumed ? bits.consumed : 0) | (holdable ? bits.holdable : 0) | (is_key ? bits.key : 0) |
                  (allow_eggs ? bits.allow_eggs : 0)
      let save_key = Int(try Manifests.asset_key(ITEM_KEY_NAMESPACE, entry.text("name") ?? "", where_))

      return ItemFields(pocket: pocket, pocket_name: entry.text("pocket"), price: price, use: ITEM_USES[use],
                        use_id: use, target: ITEM_TARGETS[target], target_id: target, consumed: consumed,
                        holdable: holdable, key: is_key, allow_eggs: allow_eggs, flags: flags, save_key: save_key)
   }

   /// Checks that an item's code handles exactly the uses it has.
   static func check_item_logic(_ fields: ItemFields, _ hooks: Set<String>, _ where_: String) throws
   {
      let shown = JsonText.repr(fields.use)

      for (use, hook) in USE_HOOKS
      {
         let runs = use == "field" ? fields.runs_in_field : fields.runs_in_battle

         guard !runs || hooks.contains(hook) else
         {
            throw ManifestError("\(where_): use \(shown) needs an `on \(hook)` handler in its effect logic")
         }

         guard runs || !hooks.contains(hook) else
         {
            throw ManifestError("\(where_): its effect logic has `on \(hook)` but its use is \(shown) (the handler " +
                                "would never run)")
         }
      }
   }

   // -- shops --------------------------------------------------------------------------------------------------------

   private static func shops(_ value: Json, _ names: [String], _ fields: [ItemFields], _ where_: String,
                             _ texts: BattleTexts) throws -> [Shop]
   {
      let place = "\(where_): shops"

      guard let entries = value.is_null ? JsonArray() : value.array, entries.count <= MAX_SHOPS else
      {
         throw ManifestError("\(place): a list of at most \(MAX_SHOPS) shops")
      }

      var found: [Shop] = []

      for (index, value) in entries.items.enumerated()
      {
         let entry_place = "\(place)[\(index)]"
         let entry = try BattleChecks.keys(value, SHOP_KEYS, entry_place)

         guard let name = entry.text("name"), !name.is_blank else
         {
            throw ManifestError("\(entry_place).name: needs a name")
         }

         guard !found.contains(where: { $0.name == name }) else
         {
            throw ManifestError("\(entry_place).name: \(JsonText.repr(name)) declared twice")
         }

         guard let items = entry.get("items", missing: []).array, items.count <= MAX_SHOP_ITEMS else
         {
            throw ManifestError("\(entry_place).items: a list of at most \(MAX_SHOP_ITEMS) item names")
         }

         let ids = try shop_items(items, names, fields, entry_place)
         found.append(Shop(name: name, label: try texts.text(.string(name), "\(entry_place).name"), items: ids))
      }

      return found
   }

   private static func shop_items(_ items: JsonArray, _ names: [String], _ fields: [ItemFields],
                                  _ where_: String) throws -> [Int]
   {
      var found: [Int] = []

      for (index, item) in items.items.enumerated()
      {
         let place = "\(where_).items[\(index)]"
         let shown = JsonText.repr(item)

         guard let number = item.text.flatMap(names.firstIndex) else
         {
            throw ManifestError("\(place): unknown item \(shown)")
         }

         guard !found.contains(number + 1) else
         {
            throw ManifestError("\(place): \(shown) listed twice")
         }

         guard fields[number].price > 0 else
         {
            throw ManifestError("\(place): \(shown) has no price")
         }

         guard fields[number].pocket != NO_POCKET else
         {
            throw ManifestError("\(place): \(shown) has no pocket (it cannot go into the bag)")
         }

         found.append(number + 1)
      }

      return found
   }

   /// Reads the pockets, the items' fields and the shops.
   /// - Parameter hooks: the events each item's code handles.
   init(_ battle: JsonObject, items entries: [JsonObject], hooks: [Set<String>], _ platform: BattlePlatform,
        structure_where: String, _ where_: String, _ texts: BattleTexts) throws
   {
      let pockets = try BattleInventory.pockets(battle["pockets"], platform, structure_where, texts)
      let names = entries.map { $0.text("name") ?? "" }

      let fields = try entries.enumerated().map { index, entry in
         let place = "\(where_): items[\(index)] (\(names[index]))"
         let found = try BattleInventory.item_fields(entry, pockets, place)
         try BattleInventory.check_item_logic(found, hooks[index], place)
         return found
      }

      try BattleInventory.check_save_keys(names, fields, where_)
      self.pockets = pockets
      items = fields
      shops = try BattleInventory.shops(battle["shops"], names, fields, where_, texts)
   }

   private static func check_save_keys(_ names: [String], _ fields: [ItemFields], _ where_: String) throws
   {
      var owners: [Int: String] = [:]

      for (name, item) in zip(names, fields)
      {
         guard item.save_key != NO_SAVE_KEY else
         {
            throw ManifestError("\(where_): item \(JsonText.repr(name)) has save key 0 (the engine's no item); " +
                                "rename it")
         }

         if let other = owners[item.save_key], other != name
         {
            throw ManifestError("\(where_): items \(JsonText.repr(other)) and \(JsonText.repr(name)) have one save " +
                                "key (0x\(item.save_key.hexadecimal(digits: KEY_DIGITS))); rename one")
         }

         owners[item.save_key] = name
      }
   }

   /// Checks that party members hold only what can be held.
   static func check_held_items(_ parties: [Json], _ names: [String], _ fields: [ItemFields],
                                _ where_: String) throws
   {
      for (index, party) in parties.enumerated()
      {
         for (slot, member) in (party.object?.array("members")?.items ?? []).enumerated()
         {
            guard let name = member.object?.text("item"), let number = names.firstIndex(of: name),
                  !fields[number].holdable else
            {
               continue
            }

            throw ManifestError("\(where_): parties[\(index)].members[\(slot)].item: \(JsonText.repr(name)) is not " +
                                "holdable")
         }
      }
   }
}
