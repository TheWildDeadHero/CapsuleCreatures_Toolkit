using Jade.Core.Battles.Logic;
using Jade.Core.Battles.Structure;
using Jade.Core.Compilers;
using Jade.Core.Compilers.Battles;
using Jade.Core.Compilers.Effects;
using Jade.Core.Documents;
using Jade.Core.Json;

namespace Jade.Core.Battles.Content;

/// <summary>An item in the bag: where it lies, what it costs, how it is used.</summary>
internal sealed record ItemRow(string? pocket, long price, string use, string target, bool is_key, bool is_consumed,
                               bool is_holdable, bool allows_eggs);

/// <summary>The items' bag fields and use logic, and the shops.</summary>
internal static class Inventory
{
   public const string POCKET = "pocket";
   public const string PRICE = "price";
   public const string USE = "use";
   public const string TARGET = "target";
   public const string KEY = "key";
   public const string CONSUMED = "consumed";
   public const string HOLDABLE = "holdable";
   public const string EGGS = "allow_eggs";
   public const string SHOPS = "shops";
   public const string FIELD_HOOK = "use_field";
   public const string BATTLE_HOOK = "use_battle";

   /// <summary>What new use logic does.</summary>
   public const string NEW_USE_BODY = "fail;";

   private const string ITEM = "item";
   private const string HANDLERS = "handlers";
   private const string POCKETS = "pockets";

   /// <summary>The bag fields.</summary>
   public static readonly IReadOnlyList<string> FIELDS =
      [POCKET, PRICE, USE, TARGET, KEY, CONSUMED, HOLDABLE, EGGS];

   private static readonly string[] flags = [KEY, CONSUMED, HOLDABLE, EGGS];
   private static readonly string[] hooks = [FIELD_HOOK, BATTLE_HOOK];

   /// <summary>The hooks an item needs for its use.</summary>
   public static List<string> hooks_of(string? use)
   {
      List<string> needed = [];

      if (use is "field" or "both")
      {
         needed.Add(FIELD_HOOK);
      }

      if (use is "battle" or "both")
      {
         needed.Add(BATTLE_HOOK);
      }

      return needed;
   }

   public static List<string> pocket_names(BattleProject project) => project.data_of(POCKETS).names(POCKETS);

   public static ItemRow fields_of(BattleProject project, string name)
   {
      JsonObject one = BattleEntries.entry(project, BattleKinds.ITEMS, name);
      bool is_key = one.get(KEY) is true;
      return new ItemRow(one.text(POCKET), one.integer(PRICE, 0),
                         one.text(USE) ?? InventoryCompiler.ITEM_USES[0],
                         one.text(TARGET) ?? InventoryCompiler.ITEM_TARGETS[0], is_key,
                         one.get(CONSUMED, !is_key) is true, one.get(HOLDABLE, !is_key) is true, one.get(EGGS) is true);
   }

   /// <summary>Sets a bag field; a new use gets the logic it needs.</summary>
   public static void set(BattleProject project, string name, string field, object? value)
   {
      JsonObject one = BattleEntries.entry(project, BattleKinds.ITEMS, name);
      check(project, field, value);
      project.guarded(() =>
      {
         one[field] = value;

         if (field == USE)
         {
            Dictionary<string, string?> given = use_logic(project, name);

            foreach (string hook in hooks_of((string?)value).Where(hook => given[hook] is null))
            {
               add_handler(project, name, hook, $"Item {field}");
            }
         }

         foreach (string key in FIELDS.Where(key => one.ContainsKey(key) &&
                                                    JsonValues.same(one[key], usual_of(key, one.get(KEY) is true)))
                     .ToList())
         {
            one.Remove(key);
         }
      });
   }

   /// <summary>The bodies of an item's use hooks, or null where it has none.</summary>
   public static Dictionary<string, string?> use_logic(BattleProject project, string name)
   {
      Dictionary<string, string?> found = hooks.ToDictionary(hook => hook, _ => (string?)null);

      if (LogicOwners.has(project, ITEM, name))
      {
         foreach (JsonObject handler in LogicOwners.tree_of(project, id_of(name)).objects(HANDLERS)
                     .Where(one => found.ContainsKey(one.text("on") ?? "")))
         {
            found[handler.text("on")!] = LogicParts.handler_text(handler);
         }
      }

      return found;
   }

   /// <summary>Adds logic for a use; the item's use grows with it.</summary>
   public static void add_use(BattleProject project, string name, string hook)
   {
      Asked.choice(hook, hooks, "a use hook");

      if (use_logic(project, name)[hook] is not null)
      {
         throw new DocumentError($"item {JsonText.repr(name)} has `on {hook}` already");
      }

      need_hook(project, name, hook);
      add_handler(project, name, hook, "Add use logic");
   }

   /// <summary>Lets an item's use cover a hook.</summary>
   public static void need_hook(BattleProject project, string name, string hook)
   {
      List<string> needed = hooks_of(fields_of(project, name).use);

      if (!needed.Contains(hook))
      {
         BattleEntries.entry(project, BattleKinds.ITEMS, name)[USE] = InventoryCompiler.ITEM_USES.First(
            use => hooks_of(use).ToHashSet().SetEquals([.. needed, hook]));
      }
   }

   /// <summary>Lets an item's use cover a hook; the bag's own word for it.</summary>
   public static void need_use(BattleProject project, string name, string hook) => need_hook(project, name, hook);

   /// <summary>The logic owner of an item, started when it has none.</summary>
   public static string owner_of(BattleProject project, string name, string label)
   {
      if (!LogicOwners.has(project, ITEM, name))
      {
         LogicOwners.add(project, ITEM, name, null, label);
      }

      return id_of(name);
   }

   public static List<string> shops(BattleProject project) => project.battle.data.names(SHOPS);

   public static List<string> shop_items(BattleProject project, string shop)
   {
      return shop_entry(project, shop).texts(BattleKinds.ITEMS);
   }

   public static void add_shop(BattleProject project, string name)
   {
      name = checked_shop(project, name, null);
      project.guarded(() => project.battle.data.array_or_new(SHOPS).Add(new JsonObject
      {
         [Given.NAME] = name, [BattleKinds.ITEMS] = new JsonArray(),
      }));
   }

   public static void remove_shop(BattleProject project, string name)
   {
      JsonObject one = shop_entry(project, name);
      project.guarded(() => project.battle.data.array(SHOPS)!.take(one));
   }

   public static void rename_shop(BattleProject project, string old, string name)
   {
      JsonObject one = shop_entry(project, old);
      name = checked_shop(project, name, old);
      project.guarded(() => one[Given.NAME] = name);
   }

   public static void add_shop_item(BattleProject project, string shop, string item, int? at = null)
   {
      JsonObject one = shop_entry(project, shop);
      BattleEntries.entry(project, BattleKinds.ITEMS, item);
      project.guarded(() => one.array_or_new(BattleKinds.ITEMS).insert(item, at));
   }

   public static void remove_shop_item(BattleProject project, string shop, string item)
   {
      JsonArray list = shop_entry(project, shop).array_or_new(BattleKinds.ITEMS);

      if (!list.Contains(item))
      {
         throw new DocumentError($"shop {JsonText.repr(shop)} does not sell {JsonText.repr(item)}");
      }

      project.guarded(() => list.Remove(item));
   }

   private static string id_of(string name) => $"{ITEM}:{name}";

   private static object? usual_of(string key, bool is_key)
   {
      return key switch
      {
         POCKET => null,
         PRICE => 0L,
         USE => InventoryCompiler.ITEM_USES[0],
         TARGET => InventoryCompiler.ITEM_TARGETS[0],
         CONSUMED or HOLDABLE => !is_key,
         _ => false,
      };
   }

   private static void check(BattleProject project, string field, object? value)
   {
      List<string> pockets = pocket_names(project);

      switch (field)
      {
         case PRICE when value is not long:
            throw new DocumentError(
               $"price: a whole number 0-{InventoryCompiler.MAX_PRICE} (got {JsonText.repr(value)})");

         case POCKET when value is not null && !pockets.Contains(value as string ?? ""):
            throw new DocumentError($"pocket: one of {Checks.listed(pockets)} (got {JsonText.repr(value)})");

         case USE:
            Asked.choice(value as string, InventoryCompiler.ITEM_USES, USE);
            break;

         case TARGET:
            Asked.choice(value as string, InventoryCompiler.ITEM_TARGETS, TARGET);
            break;

         default:
            if (flags.Contains(field) && value is not bool)
            {
               throw new DocumentError($"{field}: true or false (got {JsonText.repr(value)})");
            }

            break;
      }
   }

   private static void add_handler(BattleProject project, string name, string hook, string label)
   {
      LogicOwners.change(project, owner_of(project, name, label), label,
                         tree => tree.array_or_new(HANDLERS).Add(new JsonObject
                         {
                            ["on"] = hook, ["body"] = new JsonArray([LogicParts.statement(NEW_USE_BODY)]),
                         }));
   }

   private static JsonObject shop_entry(BattleProject project, string name)
   {
      return project.battle.data.named(SHOPS, name) ?? throw new DocumentError(
         $"no shop {JsonText.repr(name)} (shops: {Checks.listed(shops(project))})");
   }

   private static string checked_shop(BattleProject project, string name, string? current)
   {
      name = Given.is_filled(name) ? name.Trim() : throw new DocumentError("a shop needs a name");
      return name == current || !shops(project).Contains(name) ? name
         : throw new DocumentError($"there is already a shop {JsonText.repr(name)}");
   }
}
