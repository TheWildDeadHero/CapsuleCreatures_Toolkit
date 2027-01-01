/// @file
/// See inventory_compiler.h.
#include "compilers/battles/inventory_compiler.h"

#include <algorithm>
#include <map>

#include "collections.h"

namespace jasper::battles
{

namespace
{

constexpr const char* kBattler = "battler";
constexpr int kManyStacks = 1;
constexpr int kStore = 4;
constexpr int kConsumed = 1;
constexpr int kHoldable = 2;
constexpr int kKey = 4;
constexpr int kAllowEggs = 8;

const Keys kPocketKeys = {"name", "label", "capacity", "quantity_max", "sort", "stacks", "close_up", "store"};
const Keys kShopKeys = {"name", "items"};

/// @return a yes or no, or nothing when it isn't said
std::optional<bool> stated(const json::Object& entry, const std::string& key, const std::string& where)
{
   const json::Value& value = entry.get(key);

   if (value.is_null())
   {
      return std::nullopt;
   }

   if (value.flag() == nullptr)
   {
      refuse(where, ".", key, ": true or false, got ", quote(value));
   }

   return *value.flag();
}

bool word(const json::Object& given, const std::string& key, bool usual, const std::string& place)
{
   json::Value value = given.get(key, usual);

   if (value.flag() == nullptr)
   {
      refuse(place, ".", key, ": true or false, got ", quote(value));
   }

   return *value.flag();
}

PocketInfo pocket(const json::Object& given, const std::string& name, int first, const PlatformLimits& limits,
                  const std::string& place, const BattleTexts& texts)
{
   using namespace inventory_compiler;
   PocketInfo made = {};
   made.name = name;
   made.first = first;
   made.capacity = integer(given.get("capacity"), 1, limits.max_bag_slots, place + ".capacity");
   made.quantity_max = integer(given.get("quantity_max", kDefaultQuantityMax), 1, kU16Max, place + ".quantity_max");
   made.sort = choice(given.get("sort", sort_rules()[0]), sort_rules(), place + ".sort");
   int stacks = choice(given.get("stacks", pocket_stacks()[0]), pocket_stacks(), place + ".stacks");
   bool closes_up = word(given, "close_up", true, place);
   made.is_store = word(given, "store", false, place);
   made.label = texts.text(given.get("label", name), place + ".label");
   made.flags = (stacks == 1 ? kManyStacks : 0) | (closes_up ? 0 : kKeepsEmpty) | (made.is_store ? kStore : 0);
   return made;
}

int pocket_of(const json::Value& name, const std::vector<PocketInfo>& pockets, const std::string& where)
{
   if (name.is_null())
   {
      return kNone8;
   }

   std::vector<std::string> names = mapped(pockets, &PocketInfo::name);
   int index = position(names, name);

   if (index < 0)
   {
      refuse(where, ".pocket: unknown pocket ", quote(name), " (pockets: ", listed(names), ")");
   }

   if (at(pockets, index).is_store)
   {
      refuse(where, ".pocket: ", quote(name), " is a store (any item goes into it; it is no item's pocket)");
   }

   return index;
}

void check_logic(const ItemFields& item, const std::vector<std::string>& hooks, const std::string& where)
{
   std::string use = quote(at(inventory_compiler::item_uses(), item.use));

   for (const auto& [is_used, hook] : {std::pair(item.in_field(), "use_field"), {item.in_battle(), "use_battle"}})
   {
      if (is_used && !contains(hooks, hook))
      {
         refuse(where, ": use ", use, " needs an `on ", hook, "` handler in its effect logic");
      }

      if (!is_used && contains(hooks, hook))
      {
         refuse(where, ": its effect logic has `on ", hook, "` but its use is ", use,
                " (the handler would never run)");
      }
   }
}

void check_save_keys(const std::vector<std::string>& names, const std::vector<std::optional<ItemFields>>& fields,
                     const std::string& where)
{
   std::map<uint32_t, std::string> keys;

   for (int i = 0; i < count_of(names); i++)
   {
      const std::string& name = at(names, i);
      uint32_t key = at(fields, i + 1)->save_key;

      if (key == 0)
      {
         refuse(where, ": item ", quote(name), " has save key 0 (the engine's no item); rename it");
      }

      if (!keys.emplace(key, name).second)
      {
         refuse(where, ": items ", quote(keys.at(key)), " and ", quote(name), " have one save key (", hex_text(key),
                "); rename one");
      }
   }
}

int sold_item(const json::Value& name, const std::vector<int>& others, const std::vector<std::string>& item_names,
              const std::vector<std::optional<ItemFields>>& fields, const std::string& where)
{
   int id = position(item_names, name) + 1;

   if (id == 0)
   {
      refuse(where, ": unknown item ", quote(name));
   }

   if (std::ranges::find(others, id) != others.end())
   {
      refuse(where, ": ", quote(name), " listed twice");
   }

   if (at(fields, id)->price == 0)
   {
      refuse(where, ": ", quote(name), " has no price");
   }

   if (at(fields, id)->pocket == kNone8)
   {
      refuse(where, ": ", quote(name), " has no pocket (it cannot go into the bag)");
   }

   return id;
}

std::vector<ShopInfo> compile_shops(const json::Value& value, const std::vector<std::string>& item_names,
                                    const std::vector<std::optional<ItemFields>>& fields, const std::string& where,
                                    const BattleTexts& texts)
{
   using inventory_compiler::kMaxShops;
   std::vector<ShopInfo> shops;

   if (value.is_null())
   {
      return shops;
   }

   if (value.array() == nullptr || value.array()->size() > kMaxShops)
   {
      refuse(where, ": shops: a list of at most ", kMaxShops, " shops");
   }

   for (const json::Value& entry : *value.array())
   {
      std::string place = message(where, ": shops[", shops.size(), "]");
      const json::Object& shop = check_keys(entry, kShopKeys, place);
      const std::string* name = shop.text("name");

      if (name == nullptr || trimmed(*name).empty())
      {
         refuse(place, ".name: needs a name");
      }

      if (std::ranges::find(shops, *name, &ShopInfo::name) != shops.end())
      {
         refuse(place, ".name: ", quote(*name), " declared twice");
      }

      json::Value items = shop.get("items", json::Array());

      if (items.array() == nullptr || items.array()->size() > kMaxShops)
      {
         refuse(place, ".items: a list of at most ", kMaxShops, " item names");
      }

      std::vector<int> sold;

      for (const json::Value& item : *items.array())
      {
         sold.push_back(sold_item(item, sold, item_names, fields, message(place, ".items[", sold.size(), "]")));
      }

      shops.push_back({*name, texts.text(*name, place + ".name"), std::move(sold)});
   }

   return shops;
}

} // namespace

bool ItemFields::in_battle() const
{
   const std::string& word = at(inventory_compiler::item_uses(), use);
   return word == "battle" || word == "both";
}

bool ItemFields::in_field() const
{
   const std::string& word = at(inventory_compiler::item_uses(), use);
   return word == "field" || word == "both";
}

int InventoryInfo::slot_count() const
{
   int count = 0;

   for (const PocketInfo& pocket : pockets)
   {
      count += pocket.capacity;
   }

   return count;
}

Lines InventoryInfo::write() const
{
   Lines lines = {"namespace capsule::inventory {", "", "namespace {", ""};
   Lines rows;

   for (const PocketInfo& pocket : pockets)
   {
      std::string label = message("kPocketLabel", rows.size());
      lines.push_back(codes_line(label, pocket.label));
      rows.push_back(message("    {", label, ", ", pocket.first, ", ", pocket.capacity, ", ", pocket.quantity_max,
                             ", static_cast<SortRule>(", pocket.sort, "), ", pocket.flags, "},   // ", pocket.name));
   }

   Lines shop_rows;
   std::vector<int> sold;

   for (const ShopInfo& shop : shops)
   {
      std::string label = message("kShopName", shop_rows.size());
      lines.push_back(codes_line(label, shop.label));
      shop_rows.push_back(message("    {", label, ", ", sold.size(), ", ", shop.items.size(), ", 0},   // ",
                                  shop.name));
      append(sold, shop.items);
   }

   lines.emplace_back("const PocketData kPockets[] = {");
   append(lines, rows_or(std::move(rows), "    {nullptr, 0, 0, 0, SortRule::Added, 0},"));
   append(lines,
          Lines{kEndOfTable, "const ItemInfo kItemInfo[] = {", "    {0, kNoPocket, Use::None, Target::None, 0},"});
   std::string keys = hex_text(0) + "u";

   for (const std::optional<ItemFields>& item : items)
   {
      if (item)
      {
         lines.push_back(message("    {", item->price, "u, ", item->pocket, ", static_cast<Use>(", item->use,
                                 "), static_cast<Target>(", item->target, "), ", item->flags, "},"));
         keys += ", " + hex_text(item->save_key) + "u";
      }
   }

   append(lines, Lines{kEndOfTable, message("const uint32_t kItemKeys[] = {", keys, "};"),
                       message("const uint16_t kShopItems[] = {", numbers_joined(sold, "0"), "};"),
                       "const ShopData kShops[] = {"});
   append(lines, rows_or(std::move(shop_rows), "    {nullptr, 0, 0, 0},"));
   append(lines, Lines
   {
      kEndOfTable,
      "",
      "} // namespace",
      "",
      message("static_assert(", pockets.size(), " <= kMaxPockets, \"more pockets than this platform's bag holds\");"),
      message("static_assert(", slot_count(), " <= kMaxBagSlots, \"more bag slots than this platform's bag holds\");"),
      message("const InventoryData kInventory = {kPockets, kItemInfo, kShops, kShopItems, ", items.size(), ", ",
              slot_count(), ", ", pockets.size(), ", ", shops.size(), ", {0, 0}, kItemKeys};"),
      "",
      "} // namespace capsule::inventory",
      "",
   });
   return lines;
}

Lines InventoryInfo::write_ids(const std::string& source) const
{
   auto ids = [&](const std::string& prefix, const std::vector<std::string>& names)
   {
      IdentifierLines found(source, lowered(prefix));

      for (int i = 0; i < count_of(names); i++)
      {
         found.add(message(prefix, "_", ident(at(names, i))), "uint8_t", std::to_string(i));
      }

      found.lines.push_back(message("inline constexpr int NUM_", prefix, "S = ", names.size(), ";"));
      found.lines.emplace_back();
      return found.lines;
   };
   Lines lines = ids("POCKET", mapped(pockets, &PocketInfo::name));
   append(lines, ids("SHOP", mapped(shops, &ShopInfo::name)));
   return lines;
}

namespace inventory_compiler
{

const std::vector<std::string>& sort_rules()
{
   static const std::vector<std::string> kRules = {"added", "index", "name"};
   return kRules;
}

const std::vector<std::string>& pocket_stacks()
{
   static const std::vector<std::string> kStacks = {"one", "many"};
   return kStacks;
}

const std::vector<std::string>& item_uses()
{
   static const std::vector<std::string> kUses = {"none", "field", "battle", "both"};
   return kUses;
}

const std::vector<std::string>& item_targets()
{
   static const std::vector<std::string> kTargets = {"none", "member", "move_slot", kBattler};
   return kTargets;
}

const Keys& item_keys()
{
   static const Keys kKeys = {"name", "announce", "handlers", "pocket", "price", "use",
                              "consumed", "holdable", "key", "target", "allow_eggs"};
   return kKeys;
}

InventoryInfo compile(const json::Object& battle, const std::function<std::vector<std::string>(int)>& hooks,
                      const PlatformLimits& limits, const std::string& structure_where, const std::string& where,
                      const BattleTexts& texts)
{
   InventoryInfo found;
   found.pockets = compile_pockets(battle.get("pockets"), limits, structure_where, texts);
   found.items.emplace_back();
   std::vector<std::string> names;

   json::Array items = list_of(battle, "items");

   for (const json::Object* entry : items.objects())
   {
      std::string place = message(where, ": items[", names.size(), "] (", shown(entry->get("name")), ")");
      ItemFields item = item_fields(*entry, found.pockets, place);
      check_logic(item, hooks(count_of(names)), place);
      found.items.emplace_back(item);
      names.push_back(text_in(*entry, "name"));
   }

   check_save_keys(names, found.items, where);
   found.shops = compile_shops(battle.get("shops"), names, found.items, where, texts);
   return found;
}

std::vector<PocketInfo> compile_pockets(const json::Value& value, const PlatformLimits& limits,
                                        const std::string& where, const BattleTexts& texts)
{
   std::vector<PocketInfo> pockets;

   if (value.is_null())
   {
      return pockets;
   }

   if (value.array() == nullptr || static_cast<int>(value.array()->size()) > limits.max_pockets)
   {
      refuse(where, ": pockets: a list of at most ", limits.max_pockets, " pockets (this platform's max_pockets)");
   }

   int first = 0;

   for (const json::Value& entry : *value.array())
   {
      std::string place = message(where, ": pockets[", pockets.size(), "]");
      const json::Object& given = check_keys(entry, kPocketKeys, place);
      const json::Value& name = given.get("name");

      if (!is_identifier(name))
      {
         refuse(place, ".name: a lower-case identifier, got ", quote(name));
      }

      if (std::ranges::find(pockets, *name.text(), &PocketInfo::name) != pockets.end())
      {
         refuse(place, ".name: ", quote(name), " declared twice");
      }

      pockets.push_back(pocket(given, *name.text(), first, limits, place, texts));
      first += pockets.back().capacity;
   }

   if (first > limits.max_bag_slots)
   {
      refuse(where, ": pockets: ", first, " slots in all, this platform's bag holds ", limits.max_bag_slots,
             " (max_bag_slots)");
   }

   return pockets;
}

ItemFields item_fields(const json::Object& entry, const std::vector<PocketInfo>& pockets, const std::string& where)
{
   ItemFields item = {};
   item.pocket = pocket_of(entry.get("pocket"), pockets, where);
   item.use = choice(entry.get("use", item_uses()[0]), item_uses(), where + ".use");
   item.target = choice(entry.get("target", item_targets()[0]), item_targets(), where + ".target");

   if (at(item_targets(), item.target) == kBattler && at(item_uses(), item.use) != "battle")
   {
      refuse(where, ".target: ", quote(kBattler), " is a battle's target; the item's use must be \"battle\"");
   }

   bool is_key = stated(entry, "key", where).value_or(false);
   bool is_consumed = stated(entry, "consumed", where).value_or(!is_key);
   item.holdable = stated(entry, "holdable", where).value_or(!is_key);
   bool allows_eggs = stated(entry, "allow_eggs", where).value_or(false);

   if (is_key && is_consumed)
   {
      refuse(where, ": a key item is never consumed (consumed must be false)");
   }

   item.price = integer(entry.get("price", 0), 0, kMaxPrice, where + ".price");
   item.flags = (is_consumed ? kConsumed : 0) | (item.holdable ? kHoldable : 0) | (is_key ? kKey : 0) |
                (allows_eggs ? kAllowEggs : 0);
   item.save_key = asset_key("item:" + shown(entry.get("name")), where);
   return item;
}

void check_held(const json::Array& parties, const std::vector<std::string>& item_names,
                const std::vector<std::optional<ItemFields>>& fields, const std::string& where)
{
   for (size_t i = 0; i < parties.size(); i++)
   {
      const json::Array* members = parties[i].object() != nullptr ? parties[i].object()->array("members") : nullptr;

      for (size_t j = 0; members != nullptr && j < members->size(); j++)
      {
         json::Value item = value_in((*members)[j], "item");
         int index = position(item_names, item);

         if (index >= 0 && !at(fields, index + 1)->holdable)
         {
            refuse(where, ": parties[", i, "].members[", j, "].item: ", quote(item), " is not holdable");
         }
      }
   }
}

} // namespace inventory_compiler

} // namespace jasper::battles
