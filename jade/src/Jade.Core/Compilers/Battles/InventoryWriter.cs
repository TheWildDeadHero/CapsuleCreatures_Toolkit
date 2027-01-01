using static Jade.Core.Compilers.Battles.Checks;

namespace Jade.Core.Compilers.Battles;

/// <summary>Writes the bag's tables.</summary>
internal static class InventoryWriter
{
   /// <summary>The engine's tables.</summary>
   public static List<string> write(InventoryInfo inventory)
   {
      IEnumerable<ItemFields> items = inventory.items.OfType<ItemFields>();
      IEnumerable<string> keys = items.Select(item => $"0x{item.save_key:X8}u").Prepend("0x00000000u");
      string sold = string.Join(", ", inventory.shops.SelectMany(shop => shop.items));
      List<string> shops = [];
      int first = 0;

      foreach ((int i, ShopInfo shop) in inventory.shops.Index())
      {
         shops.Add($"    {{kShopName{i}, {first}, {shop.items.Count}, 0}},   // {shop.name}");
         first += shop.items.Count;
      }

      return
      [
         "namespace capsule::inventory {", "", "namespace {", "",
         .. inventory.pockets.Select((pocket, i) => codes($"kPocketLabel{i}", pocket.label)),
         .. inventory.shops.Select((shop, i) => codes($"kShopName{i}", shop.label)),
         "const PocketData kPockets[] = {",
         .. inventory.pockets.Count > 0
            ? inventory.pockets.Select(row)
            : ["    {nullptr, 0, 0, 0, SortRule::Added, 0},"],
         "};", "const ItemInfo kItemInfo[] = {", "    {0, kNoPocket, Use::None, Target::None, 0},",
         .. items.Select(item => $"    {{{item.price}u, {item.pocket}, static_cast<Use>({item.use}), " +
                                 $"static_cast<Target>({item.target}), {item.flags}}},"),
         "};", $"const uint32_t kItemKeys[] = {{{string.Join(", ", keys)}}};",
         $"const uint16_t kShopItems[] = {{{(sold.Length > 0 ? sold : "0")}}};", "const ShopData kShops[] = {",
         .. shops.Count > 0 ? shops : ["    {nullptr, 0, 0, 0},"], "};", "", "} // namespace", "",
         $"static_assert({inventory.pockets.Count} <= kMaxPockets, \"more pockets than this platform's bag holds\");",
         $"static_assert({inventory.slot_count} <= kMaxBagSlots, \"more bag slots than this platform's bag holds\");",
         $"const InventoryData kInventory = {{kPockets, kItemInfo, kShops, kShopItems, {inventory.items.Count}, " +
         $"{inventory.slot_count}, {inventory.pockets.Count}, {inventory.shops.Count}, {{0, 0}}, kItemKeys}};",
         "", "} // namespace capsule::inventory", "",
      ];

      static string row(PocketInfo pocket, int i)
      {
         return $"    {{kPocketLabel{i}, {pocket.first}, {pocket.capacity}, {pocket.quantity_max}, " +
            $"static_cast<SortRule>({pocket.sort}), {pocket.flags}}},   // {pocket.name}";
      }
   }

   /// <summary>The constants for the game's code.</summary>
   public static List<string> write_ids(InventoryInfo inventory, string source)
   {
      return
      [
         .. ids("POCKET", inventory.pockets.Select(pocket => pocket.name).ToList(), source), "",
         .. ids("SHOP", inventory.shops.Select(shop => shop.name).ToList(), source), "",
      ];
   }

   /// <summary>A table of character codes.</summary>
   public static string codes(string symbol, IEnumerable<int> codes)
   {
      return $"const text::Code {symbol}[] = {{{string.Join(", ", codes.Select(code => $"0x{code:X2}"))}}};";
   }

   private static List<string> ids(string prefix, List<string> names, string source)
   {
      List<string> lines = [];
      HashSet<string> seen = [];

      foreach ((int i, string name) in names.Index())
      {
         string id = $"{prefix}_{ident(name)}";
         lines.Add(seen.Add(id)
                      ? $"inline constexpr uint8_t {id} = {i};"
                      : throw new ManifestError($"{source}: two {prefix.ToLowerInvariant()} names give the " +
                                                $"identifier {id}"));
      }

      return [.. lines, $"inline constexpr int NUM_{prefix}S = {names.Count};"];
   }
}
