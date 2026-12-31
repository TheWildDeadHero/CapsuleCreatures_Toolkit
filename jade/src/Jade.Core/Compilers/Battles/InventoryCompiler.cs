using Jade.Core.Json;
using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>A pocket of the bag.</summary>
internal sealed class PocketInfo
{
   /// <summary>Its name.</summary>
   public required string name { get; init; }

   /// <summary>The codes of its label.</summary>
   public required List<int> label { get; init; }

   /// <summary>Its places.</summary>
   public required int capacity { get; init; }

   /// <summary>Most of one item in a place.</summary>
   public required int quantity_max { get; init; }

   /// <summary>The number of its order.</summary>
   public required int sort { get; init; }

   /// <summary>Its first place in the bag.</summary>
   public required int first { get; init; }

   /// <summary>Whether it keeps items of any pocket.</summary>
   public required bool store { get; init; }

   /// <summary>Its flags.</summary>
   public required int flags { get; init; }
}

/// <summary>What an item is outside of battle logic.</summary>
internal sealed record ItemFields
{
   /// <summary>The number of its pocket, or none.</summary>
   public required int pocket { get; init; }

   /// <summary>Its price.</summary>
   public required int price { get; init; }

   /// <summary>The number of where it is used.</summary>
   public required int use { get; init; }

   /// <summary>The number of what it is used on.</summary>
   public required int target { get; init; }

   /// <summary>Whether creatures can hold it.</summary>
   public required bool holdable { get; init; }

   /// <summary>Its flags.</summary>
   public required int flags { get; init; }

   /// <summary>Its key in saved games.</summary>
   public required uint save_key { get; init; }

   /// <summary>Whether it is used in battle.</summary>
   public bool in_battle => InventoryCompiler.ITEM_USES[use] is "battle" or "both";

   /// <summary>Whether it is used outside of battle.</summary>
   public bool in_field => InventoryCompiler.ITEM_USES[use] is "field" or "both";
}

/// <summary>A shop.</summary>
/// <param name="name">Its name.</param>
/// <param name="label">The name's codes.</param>
/// <param name="items">The numbers of what it sells.</param>
internal sealed record ShopInfo(string name, List<int> label, List<int> items);

/// <summary>The bag, the items and the shops.</summary>
/// <param name="pockets">The pockets.</param>
/// <param name="items">The items' fields; the first one is none.</param>
/// <param name="shops">The shops.</param>
internal sealed record InventoryInfo(IReadOnlyList<PocketInfo> pockets, IReadOnlyList<ItemFields?> items,
                                     IReadOnlyList<ShopInfo> shops)
{
   /// <summary>The places of all pockets.</summary>
   public int slot_count => pockets.Sum(pocket => pocket.capacity);
}

/// <summary>Checks pockets, items and shops.</summary>
internal static class InventoryCompiler
{
   /// <summary>The highest price.</summary>
   public const int MAX_PRICE = 999999;

   /// <summary>Most shops, and most items of one.</summary>
   public const int MAX_SHOPS = 255;

   /// <summary>Most of one item in a place where nothing is said.</summary>
   public const int DEFAULT_QUANTITY_MAX = 99;

   /// <summary>The orders of a pocket, by number.</summary>
   public static readonly IReadOnlyList<string> SORT_RULES = ["added", "index", "name"];

   /// <summary>Whether an item fills one place or several.</summary>
   public static readonly IReadOnlyList<string> POCKET_STACKS = ["one", "many"];

   /// <summary>Where an item is used, by number.</summary>
   public static readonly IReadOnlyList<string> ITEM_USES = ["none", "field", "battle", "both"];

   /// <summary>What an item is used on, by number.</summary>
   public static readonly IReadOnlyList<string> ITEM_TARGETS = ["none", "member", "move_slot", BATTLER];

   private const string BATTLER = "battler";
   private const int MANY_STACKS = 1;
   public const int KEEPS_EMPTY = 2;
   private const int STORE = 4;
   private const int CONSUMED = 1;
   private const int HOLDABLE = 2;
   private const int KEY = 4;
   private const int ALLOW_EGGS = 8;

   /// <summary>The keys of an item.</summary>
   public static readonly IReadOnlySet<string> ITEM_KEYS = new HashSet<string>
   {
      "name", "announce", "handlers", "pocket", "price", "use", "consumed", "holdable", "key", "target", "allow_eggs",
   };

   private static readonly HashSet<string> pocket_keys =
      ["name", "label", "capacity", "quantity_max", "sort", "stacks", "close_up", "store"];

   private static readonly HashSet<string> shop_keys = ["name", "items"];

   /// <summary>Checks the pockets, the items and the shops.</summary>
   /// <param name="battle">The battle with its structure.</param>
   /// <param name="hooks">The hooks an item's logic handles, by the item's place.</param>
   /// <param name="limits">The platform's limits.</param>
   /// <param name="structure_where">The structure's file.</param>
   /// <param name="where">The battle's file.</param>
   /// <param name="texts">Encodes texts.</param>
   public static InventoryInfo compile(JsonObject battle, Func<int, IReadOnlySet<string>> hooks, PlatformLimits limits,
                                       string structure_where, string where, BattleTexts texts)
   {
      List<PocketInfo> pockets = compile_pockets(battle.get("pockets"), limits, structure_where, texts);
      List<JsonObject> entries = list_of(battle, "items").objects().ToList();
      List<ItemFields?> fields = [null];

      foreach ((int i, JsonObject entry) in entries.Index())
      {
         string place = $"{where}: items[{i}] ({shown(entry.get("name"))})";
         ItemFields item = item_fields(entry, pockets, place);
         check_logic(item, hooks(i), place);
         fields.Add(item);
      }

      List<string> names = entries.Select(entry => (string)entry["name"]!).ToList();
      check_save_keys(names, fields, where);
      return new InventoryInfo(pockets, fields, compile_shops(battle.get("shops"), names, fields, where, texts));
   }

   /// <summary>Checks the pockets.</summary>
   public static List<PocketInfo> compile_pockets(object? value, PlatformLimits limits, string where, BattleTexts texts)
   {
      if ((value ?? new JsonArray()) is not JsonArray entries || entries.Count > limits.max_pockets)
      {
         throw new ManifestError($"{where}: pockets: a list of at most {limits.max_pockets} pockets (this " +
                                 "platform's max_pockets)");
      }

      List<PocketInfo> pockets = [];
      int first = 0;

      foreach ((int i, object? entry) in entries.Index())
      {
         string place = $"{where}: pockets[{i}]";
         JsonObject given = check_keys(entry, pocket_keys, place);
         object? name = given.get("name");

         if (!is_identifier(name))
         {
            throw new ManifestError($"{place}.name: a lower-case identifier, got {quote(name)}");
         }

         if (pockets.Any(other => other.name == (string)name!))
         {
            throw new ManifestError($"{place}.name: {quote(name)} declared twice");
         }

         pockets.Add(pocket(given, (string)name!, first, limits, place, texts));
         first += pockets[^1].capacity;
      }

      return first <= limits.max_bag_slots
         ? pockets
         : throw new ManifestError($"{where}: pockets: {first} slots in all, this platform's bag holds " +
                                   $"{limits.max_bag_slots} (max_bag_slots)");
   }

   /// <summary>Checks an item's fields.</summary>
   public static ItemFields item_fields(JsonObject entry, IReadOnlyList<PocketInfo> pockets, string where)
   {
      int pocket = pocket_of(entry.get("pocket"), pockets, where);
      int use = choice(entry.get("use", ITEM_USES[0]), ITEM_USES, $"{where}.use");
      int target = choice(entry.get("target", ITEM_TARGETS[0]), ITEM_TARGETS, $"{where}.target");

      if (ITEM_TARGETS[target] == BATTLER && ITEM_USES[use] != "battle")
      {
         throw new ManifestError($"{where}.target: {quote(BATTLER)} is a battle's target; the item's use must be " +
                                 "\"battle\"");
      }

      bool key = stated(entry, "key", where) ?? false;
      bool consumed = stated(entry, "consumed", where) ?? !key;
      bool holdable = stated(entry, "holdable", where) ?? !key;
      bool eggs = stated(entry, "allow_eggs", where) ?? false;

      if (key && consumed)
      {
         throw new ManifestError($"{where}: a key item is never consumed (consumed must be false)");
      }

      return new ItemFields
      {
         pocket = pocket, price = integer(entry.get("price", 0L), 0, MAX_PRICE, $"{where}.price"), use = use,
         target = target, holdable = holdable,
         flags = (consumed ? CONSUMED : 0) | (holdable ? HOLDABLE : 0) | (key ? KEY : 0) | (eggs ? ALLOW_EGGS : 0),
         save_key = asset_key($"item:{shown(entry.get("name"))}", where),
      };
   }

   /// <summary>Checks that the items the parties hold can be held.</summary>
   public static void check_held(JsonArray parties, IReadOnlyList<string> item_names, IReadOnlyList<ItemFields?> fields,
                                 string where)
   {
      foreach ((int i, object? party) in parties.Index())
      {
         foreach ((int j, object? member) in ((party as JsonObject)?.array("members") ?? []).Index())
         {
            object? item = (member as JsonObject)?.get("item");
            int index = position(item_names, item);

            if (index >= 0 && !fields[index + 1]!.holdable)
            {
               throw new ManifestError($"{where}: parties[{i}].members[{j}].item: {quote(item)} is not holdable");
            }
         }
      }
   }

   private static PocketInfo pocket(JsonObject given, string name, int first, PlatformLimits limits, string place,
                                    BattleTexts texts)
   {
      int capacity = integer(given.get("capacity"), 1, limits.max_bag_slots, $"{place}.capacity");
      int most = integer(given.get("quantity_max", (long)DEFAULT_QUANTITY_MAX), 1, U16_MAX, $"{place}.quantity_max");
      int sort = choice(given.get("sort", SORT_RULES[0]), SORT_RULES, $"{place}.sort");
      int stacks = choice(given.get("stacks", POCKET_STACKS[0]), POCKET_STACKS, $"{place}.stacks");
      bool close_up = word(given, "close_up", true, place);
      bool store = word(given, "store", false, place);
      return new PocketInfo
      {
         name = name, label = texts.text(given.get("label", name), $"{place}.label"), capacity = capacity,
         quantity_max = most, sort = sort, first = first, store = store,
         flags = (stacks == 1 ? MANY_STACKS : 0) | (close_up ? 0 : KEEPS_EMPTY) | (store ? STORE : 0),
      };
   }

   private static bool word(JsonObject given, string key, bool usual, string place)
   {
      return given.get(key, usual) is bool found
         ? found
         : throw new ManifestError($"{place}.{key}: true or false, got {quote(given[key])}");
   }

   private static bool? stated(JsonObject entry, string key, string where)
   {
      return entry.get(key) switch
      {
         null => null,
         bool found => found,
         var other => throw new ManifestError($"{where}.{key}: true or false, got {quote(other)}"),
      };
   }

   private static int pocket_of(object? name, IReadOnlyList<PocketInfo> pockets, string where)
   {
      if (name is null)
      {
         return NONE8;
      }

      List<string> names = pockets.Select(pocket => pocket.name).ToList();
      int index = position(names, name);

      if (index < 0)
      {
         throw new ManifestError($"{where}.pocket: unknown pocket {quote(name)} (pockets: {listed(names)})");
      }

      return !pockets[index].store
         ? index
         : throw new ManifestError($"{where}.pocket: {quote(name)} is a store (any item goes into it; it is no " +
                                   "item's pocket)");
   }

   private static void check_logic(ItemFields item, IReadOnlySet<string> hooks, string where)
   {
      string use = quote(ITEM_USES[item.use]);

      foreach ((bool used, string hook) in new[] { (item.in_field, "use_field"), (item.in_battle, "use_battle") })
      {
         if (used && !hooks.Contains(hook))
         {
            throw new ManifestError($"{where}: use {use} needs an `on {hook}` handler in its effect logic");
         }

         if (!used && hooks.Contains(hook))
         {
            throw new ManifestError($"{where}: its effect logic has `on {hook}` but its use is {use} (the handler " +
                                    "would never run)");
         }
      }
   }

   private static void check_save_keys(List<string> names, List<ItemFields?> fields, string where)
   {
      Dictionary<uint, string> keys = [];

      foreach ((int i, string name) in names.Index())
      {
         uint key = fields[i + 1]!.save_key;

         if (key == 0)
         {
            throw new ManifestError($"{where}: item {quote(name)} has save key 0 (the engine's no item); rename it");
         }

         if (!keys.TryAdd(key, name))
         {
            throw new ManifestError($"{where}: items {quote(keys[key])} and {quote(name)} have one save key " +
                                    $"(0x{key:X8}); rename one");
         }
      }
   }

   private static List<ShopInfo> compile_shops(object? value, List<string> item_names, List<ItemFields?> fields,
                                               string where, BattleTexts texts)
   {
      if ((value ?? new JsonArray()) is not JsonArray { Count: <= MAX_SHOPS } entries)
      {
         throw new ManifestError($"{where}: shops: a list of at most {MAX_SHOPS} shops");
      }

      List<ShopInfo> shops = [];

      foreach ((int i, object? entry) in entries.Index())
      {
         string place = $"{where}: shops[{i}]";
         JsonObject shop = check_keys(entry, shop_keys, place);

         if (shop.get("name") is not string name || string.IsNullOrWhiteSpace(name))
         {
            throw new ManifestError($"{place}.name: needs a name");
         }

         if (shops.Any(other => other.name == name))
         {
            throw new ManifestError($"{place}.name: {quote(name)} declared twice");
         }

         if (shop.get("items", new JsonArray()) is not JsonArray { Count: <= MAX_SHOPS } items)
         {
            throw new ManifestError($"{place}.items: a list of at most {MAX_SHOPS} item names");
         }

         List<int> sold = [];

         foreach ((int j, object? item) in items.Index())
         {
            sold.Add(sold_item(item, sold, item_names, fields, $"{place}.items[{j}]"));
         }

         shops.Add(new ShopInfo(name, texts.text(name, $"{place}.name"), sold));
      }

      return shops;
   }

   private static int sold_item(object? name, List<int> others, List<string> item_names, List<ItemFields?> fields,
                                string where)
   {
      int id = position(item_names, name) + 1;
      return id == 0 ? throw new ManifestError($"{where}: unknown item {quote(name)}")
         : others.Contains(id) ? throw new ManifestError($"{where}: {quote(name)} listed twice")
         : fields[id]!.price == 0 ? throw new ManifestError($"{where}: {quote(name)} has no price")
         : fields[id]!.pocket == NONE8
            ? throw new ManifestError($"{where}: {quote(name)} has no pocket (it cannot go into the bag)")
            : id;
   }
}
