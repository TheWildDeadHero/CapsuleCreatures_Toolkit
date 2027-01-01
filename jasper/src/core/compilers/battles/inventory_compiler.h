/// @file
/// Compiles the bag of a battle's game: its pockets, what its items are and the shops.
#pragma once

#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/platform_limits.h"
#include "compilers/battles/source_lines.h"
#include "json/value.h"

namespace jasper::battles
{

struct PocketInfo
{
   std::string name;
   Codes label;
   int capacity;
   int quantity_max;
   int sort;                ///< A place in the sort rules.
   int first;               ///< Its first slot in the bag.
   bool is_store;           ///< Whether every item goes into it.
   int flags;
};

struct ItemFields
{
   int pocket;              ///< The number of its pocket, or kNone8.
   int price;
   int use;                 ///< A place in the uses.
   int target;              ///< A place in the targets.
   bool holdable;
   int flags;
   uint32_t save_key;       ///< What a saved game knows it by.

   bool in_battle() const;
   bool in_field() const;
};

struct ShopInfo
{
   std::string name;
   Codes label;
   std::vector<int> items;
};

struct InventoryInfo
{
   std::vector<PocketInfo> pockets;
   std::vector<std::optional<ItemFields>> items;    ///< By item number: nothing at 0.
   std::vector<ShopInfo> shops;

   int slot_count() const;
   Lines write() const;
   Lines write_ids(const std::string& source) const;
};

namespace inventory_compiler
{

inline constexpr int kMaxPrice = 999999;
inline constexpr int kMaxShops = 255;
inline constexpr int kDefaultQuantityMax = 99;
inline constexpr int kKeepsEmpty = 2;               ///< A pocket's flag: its slots stay where they are.

const std::vector<std::string>& sort_rules();
const std::vector<std::string>& pocket_stacks();
const std::vector<std::string>& item_uses();
const std::vector<std::string>& item_targets();
const Keys& item_keys();

/// @param hooks  the hooks an item's logic has, by its place in the list
InventoryInfo compile(const json::Object& battle, const std::function<std::vector<std::string>(int)>& hooks,
                      const PlatformLimits& limits, const std::string& structure_where, const std::string& where,
                      const BattleTexts& texts);

std::vector<PocketInfo> compile_pockets(const json::Value& value, const PlatformLimits& limits,
                                        const std::string& where, const BattleTexts& texts);

ItemFields item_fields(const json::Object& entry, const std::vector<PocketInfo>& pockets, const std::string& where);

/// Checks that what the parties hold can be held.
void check_held(const json::Array& parties, const std::vector<std::string>& item_names,
                const std::vector<std::optional<ItemFields>>& fields, const std::string& where);

} // namespace inventory_compiler

} // namespace jasper::battles
