/// @file
/// See inventory.h.
#include "battles/content/inventory.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/logic/logic_owners.h"
#include "battles/logic/logic_parts.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/inventory_compiler.h"
#include "text.h"

namespace jasper::battle_edits::inventory
{

namespace
{

namespace compiler = battles::inventory_compiler;

using battle_kinds::kItems;

constexpr const char* kItem = "item";
constexpr const char* kHandlers = "handlers";
constexpr const char* kPockets = "pockets";

const std::vector<std::string> kFields = {kPocket, kPrice, kUse, kTarget, kKeyItem, kConsumed, kHoldable, kEggs};
const std::vector<std::string> kFlags = {kKeyItem, kConsumed, kHoldable, kEggs};
const std::vector<std::string> kHooks = {kFieldHook, kBattleHook};

std::string id_of(const std::string& name)
{
   return message(kItem, ":", name);
}

/// What a field is when an item doesn't say it.
json::Value usual_of(const std::string& key, bool is_key)
{
   if (key == kPocket)
   {
      return {};
   }

   if (key == kPrice)
   {
      return 0;
   }

   if (key == kUse)
   {
      return compiler::item_uses()[0];
   }

   if (key == kTarget)
   {
      return compiler::item_targets()[0];
   }

   return (key == kConsumed || key == kHoldable) && !is_key;
}

bool is_flag(const json::Value& value)
{
   return value == json::Value(true) || value == json::Value(false);
}

void check(const BattleProject& project, const std::string& field, const json::Value& value)
{
   if (field == kPrice && value.integer() == nullptr)
   {
      deny("price: a whole number 0-", compiler::kMaxPrice, " (got ", json::repr(value), ")");
   }

   if (field == kPocket && !value.is_null())
   {
      std::vector<std::string> pockets = pocket_names(project);

      if (!contains(pockets, value.text() != nullptr ? *value.text() : ""))
      {
         deny("pocket: one of ", battles::listed(pockets), " (got ", json::repr(value), ")");
      }
   }

   std::optional<std::string> word = value.text() != nullptr ? std::optional(*value.text()) : std::nullopt;

   if (field == kUse)
   {
      asked::choice(word, compiler::item_uses(), kUse);
   }

   if (field == kTarget)
   {
      asked::choice(word, compiler::item_targets(), kTarget);
   }

   if (contains(kFlags, field) && !is_flag(value))
   {
      deny(field, ": true or false (got ", json::repr(value), ")");
   }
}

void add_handler(BattleProject& project, const std::string& name, const std::string& hook, const std::string& label)
{
   logic_owners::change(project, owner_of(project, name, label), label, [&](json::Object& tree)
   {
      json::Array body;
      body.add(logic_parts::statement(kNewUseBody));
      tree.array_or_new(kHandlers).add(json::Object{{"on", hook}, {"body", std::move(body)}});
   });
}

const json::Object& shop_entry(const BattleProject& project, const std::string& name)
{
   const json::Object* found = named(project.battle().data(), kShops, name);

   if (found == nullptr)
   {
      deny("no shop ", json::repr(name), " (shops: ", battles::listed(shops(project)), ")");
   }

   return *found;
}

json::Object& edit_shop(const BattleProject& project, const std::string& name)
{
   return *edit_named(project.battle().edit_data(), kShops, name);
}

std::string checked_shop(const BattleProject& project, const std::string& name,
                         const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (given.empty())
   {
      deny("a shop needs a name");
   }

   if (given != current && contains(shops(project), given))
   {
      deny("there is already a shop ", json::repr(given));
   }

   return given;
}

} // namespace

// -- Reading ----------------------------------------------------------------------------------------------------------

std::vector<std::string> hooks_of(const std::optional<std::string>& use)
{
   std::vector<std::string> needed;

   if (use == "field" || use == "both")
   {
      needed.push_back(kFieldHook);
   }

   if (use == "battle" || use == "both")
   {
      needed.push_back(kBattleHook);
   }

   return needed;
}

std::vector<std::string> pocket_names(const BattleProject& project)
{
   return names(project.data_of(kPockets), kPockets);
}

ItemRow fields_of(const BattleProject& project, const std::string& name)
{
   const json::Object& one = battle_entries::entry(project, kItems, name);
   const json::Value yes = true;
   bool is_key = one.get(kKeyItem) == yes;
   return {text_in(one, kPocket),
           one.integer(kPrice, 0),
           text_in(one, kUse).value_or(compiler::item_uses()[0]),
           text_in(one, kTarget).value_or(compiler::item_targets()[0]),
           is_key,
           one.get(kConsumed, !is_key) == yes,
           one.get(kHoldable, !is_key) == yes,
           one.get(kEggs) == yes};
}

std::map<std::string, std::optional<std::string>> use_logic(const BattleProject& project, const std::string& name)
{
   std::map<std::string, std::optional<std::string>> found = {{kFieldHook, std::nullopt}, {kBattleHook, std::nullopt}};

   if (!logic_owners::has(project, kItem, name))
   {
      return found;
   }

   json::Object tree = logic_owners::tree_of(project, id_of(name));

   for (const json::Object* handler : tree.objects(kHandlers))
   {
      auto hook = found.find(handler->text_or("on", ""));

      if (hook != found.end())
      {
         hook->second = logic_parts::handler_text(*handler);
      }
   }

   return found;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void set(BattleProject& project, const std::string& name, const std::string& field, const json::Value& value)
{
   battle_entries::entry(project, kItems, name);
   check(project, field, value);
   guarded(project, [&]
   {
      battle_entries::edit_entry(project, kItems, name).set(field, value);

      if (field == kUse)
      {
         std::map<std::string, std::optional<std::string>> given = use_logic(project, name);

         for (const std::string& hook : hooks_of(*value.text()))
         {
            if (!given.at(hook))
            {
               add_handler(project, name, hook, "Item " + field);
            }
         }
      }

      json::Object& one = battle_entries::edit_entry(project, kItems, name);

      for (const std::string& key : kFields)
      {
         if (one.contains(key) && one.get(key) == usual_of(key, one.get(kKeyItem) == json::Value(true)))
         {
            one.remove(key);
         }
      }
   });
}

void add_use(BattleProject& project, const std::string& name, const std::string& hook)
{
   asked::choice(hook, kHooks, "a use hook");

   if (use_logic(project, name).at(hook))
   {
      deny("item ", json::repr(name), " has `on ", hook, "` already");
   }

   need_hook(project, name, hook);
   add_handler(project, name, hook, "Add use logic");
}

void need_hook(const BattleProject& project, const std::string& name, const std::string& hook)
{
   std::vector<std::string> needed = hooks_of(fields_of(project, name).use);

   if (contains(needed, hook))
   {
      return;
   }

   needed.push_back(hook);
   std::ranges::sort(needed);
   auto use = std::ranges::find_if(compiler::item_uses(), [&](const std::string& one)
   {
      std::vector<std::string> hooks = hooks_of(one);
      std::ranges::sort(hooks);
      return hooks == needed;
   });
   battle_entries::edit_entry(project, kItems, name).set(kUse, *use);
}

std::string owner_of(BattleProject& project, const std::string& name, const std::string& label)
{
   if (!logic_owners::has(project, kItem, name))
   {
      logic_owners::add(project, kItem, name, std::nullopt, label);
   }

   return id_of(name);
}

// -- Shops ------------------------------------------------------------------------------------------------------------

std::vector<std::string> shops(const BattleProject& project)
{
   return names(project.battle().data(), kShops);
}

std::vector<std::string> shop_items(const BattleProject& project, const std::string& shop)
{
   return shop_entry(project, shop).texts(kItems);
}

void add_shop(const BattleProject& project, const std::string& name)
{
   std::string given = checked_shop(project, name, std::nullopt);
   guarded(project, [&]
   {
      project.battle().edit_data().array_or_new(kShops).add(json::Object{{kName, given}, {kItems, json::Array()}});
   });
}

void remove_shop(const BattleProject& project, const std::string& name)
{
   shop_entry(project, name);
   guarded(project, [&]
   {
      json::Array& all = *project.battle().edit_data().edit_array(kShops);
      all.remove_at(static_cast<size_t>(place_of_named(all, name)));
   });
}

void rename_shop(const BattleProject& project, const std::string& old, const std::string& name)
{
   shop_entry(project, old);
   std::string now = checked_shop(project, name, old);
   guarded(project, [&] { edit_shop(project, old).set(kName, now); });
}

void add_shop_item(const BattleProject& project, const std::string& shop, const std::string& item,
                   std::optional<int> at)
{
   shop_entry(project, shop);
   battle_entries::entry(project, kItems, item);
   guarded(project, [&] { insert_entry(edit_shop(project, shop).array_or_new(kItems), item, at); });
}

void remove_shop_item(const BattleProject& project, const std::string& shop, const std::string& item)
{
   if (!contains(shop_items(project, shop), item))
   {
      deny("shop ", json::repr(shop), " does not sell ", json::repr(item));
   }

   guarded(project, [&]
   {
      json::Array& list = *edit_shop(project, shop).edit_array(kItems);
      list.remove_at(static_cast<size_t>(place_of(list, item)));
   });
}

} // namespace jasper::battle_edits::inventory
