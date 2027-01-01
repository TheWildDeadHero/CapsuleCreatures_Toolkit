/// @file
/// What items are for, and the shops that sell them.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct ItemRow
{
   std::optional<std::string> pocket;
   int64_t price;
   std::string use;
   std::string target;
   bool is_key;
   bool is_consumed;
   bool is_holdable;
   bool allows_eggs;
};

namespace inventory
{

inline constexpr const char* kPocket = "pocket";
inline constexpr const char* kPrice = "price";
inline constexpr const char* kUse = "use";
inline constexpr const char* kTarget = "target";
inline constexpr const char* kKeyItem = "key";
inline constexpr const char* kConsumed = "consumed";
inline constexpr const char* kHoldable = "holdable";
inline constexpr const char* kEggs = "allow_eggs";
inline constexpr const char* kShops = "shops";
inline constexpr const char* kFieldHook = "use_field";
inline constexpr const char* kBattleHook = "use_battle";

/// The code of a new use handler.
inline constexpr const char* kNewUseBody = "fail;";

/// The hooks an item's use needs.
std::vector<std::string> hooks_of(const std::optional<std::string>& use);
std::vector<std::string> pocket_names(const BattleProject& project);
ItemRow fields_of(const BattleProject& project, const std::string& name);

/// The code of both use hooks, or nothing where the item's logic has none.
std::map<std::string, std::optional<std::string>> use_logic(const BattleProject& project, const std::string& name);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void set(BattleProject& project, const std::string& name, const std::string& field, const json::Value& value);
void add_use(BattleProject& project, const std::string& name, const std::string& hook);

/// Widens an item's use so that a hook runs.
void need_hook(const BattleProject& project, const std::string& name, const std::string& hook);

/// The id of an item's logic, which is made when it is missing.
std::string owner_of(BattleProject& project, const std::string& name, const std::string& label);
///@}

/// @name Shops
///@{
std::vector<std::string> shops(const BattleProject& project);
std::vector<std::string> shop_items(const BattleProject& project, const std::string& shop);
void add_shop(const BattleProject& project, const std::string& name);
void remove_shop(const BattleProject& project, const std::string& name);
void rename_shop(const BattleProject& project, const std::string& old, const std::string& name);
void add_shop_item(const BattleProject& project, const std::string& shop, const std::string& item,
                   std::optional<int> at = std::nullopt);
void remove_shop_item(const BattleProject& project, const std::string& shop, const std::string& item);
///@}

} // namespace inventory
} // namespace jasper::battle_edits
