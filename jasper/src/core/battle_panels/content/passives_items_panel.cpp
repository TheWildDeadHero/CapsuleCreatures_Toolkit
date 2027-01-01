/// @file
/// The Passives / Items panel, with the shops that sell the items.
#include <memory>
#include <string>
#include <vector>

#include "battle_panels/content/content_panels.h"
#include "battle_panels/content/holder_part.h"
#include "battle_panels/fields.h"
#include "battle_panels/names_part.h"
#include "battles/battle_kinds.h"
#include "battles/content/inventory.h"
#include "battles/structure/field_effects.h"
#include "battles/structure/pockets.h"
#include "battles/structure/recruit.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/inventory_compiler.h"
#include "pages/battle_page.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kShops = "shops";
constexpr int64_t kNewBonus = 10;
constexpr float kLogicLines = 8;

EntryActions shop_actions()
{
   return {
      .names = inventory::shops,
      .add = inventory::add_shop,
      .rename = inventory::rename_shop,
      .remove = inventory::remove_shop,
   };
}

std::string price_of(const BattleProject& battle, const std::string& item)
{
   try
   {
      return std::to_string(inventory::fields_of(battle, item).price);
   }
   catch (const StudioError&)
   {
      return "?";
   }
}

class PassivesItemsPanel : public ContentPanel
{
public:
   explicit PassivesItemsPanel(BattlePage& page)
      : ContentPanel(page, "passives_items", "Passives / Items"), passives_(*this, battle_kinds::kPassives),
        items_(*this, battle_kinds::kItems), shops_(*this, "shop", shop_actions()), sold_(*this, "item")
   {
   }

   std::string shown_title() const override
   {
      return page().project() != nullptr ? message(word("passive", true), " / ", word("item", true)) : title();
   }

protected:
   Node build(BattleProject& battle) override
   {
      std::vector<TabsNode::Tab> tabs = {{battle_kinds::kPassives, word("passive", true)},
                                         {battle_kinds::kItems, word("item", true)},
                                         {kShops, "Shops"}};
      return nodes::tabs(std::move(tabs), tab_, shown(battle).with({.key = tab_, .fills = true}), keeps(tab_))
         .with({.key = "holder tabs", .fills = true});
   }

private:
   Node shown(const BattleProject& battle)
   {
      if (tab_ == battle_kinds::kItems)
      {
         return items_.entries().beside(battle, [&](const std::string& name)
         {
            return nodes::column({items_.form(battle, name), bag(battle, name), logic(battle, name)});
         });
      }

      if (tab_ == kShops)
      {
         return shops_.beside(battle, [&](const std::string& shop)
         {
            return sold_.node("Sells (at the items' prices)", inventory::shop_items(battle, shop),
                              battle.names(battle_kinds::kItems),
                              [this, shop](const std::vector<std::string>& wanted) { change_shop(shop, wanted); },
                              {.line = [&](const std::string& item)
                               {
                                  return message(item, "  ", price_of(battle, item));
                               },
                               .is_ordered = false});
         });
      }

      return passives_.entries().beside(battle, [&](const std::string& name) { return passives_.form(battle, name); });
   }

   void change_shop(const std::string& shop, const std::vector<std::string>& wanted)
   {
      std::vector<std::string> had = inventory::shop_items(project(), shop);
      edit("Shop item", [&]
      {
         for (const std::string& item : without(had, wanted))
         {
            inventory::remove_shop_item(project(), shop, item);
         }

         for (const std::string& item : without(wanted, had))
         {
            inventory::add_shop_item(project(), shop, item);
         }
      });
   }

   Node bag(const BattleProject& battle, const std::string& name)
   {
      ItemRow row = inventory::fields_of(battle, name);
      auto give = [this, name](const char* field)
      {
         return [this, name, field](const auto& value)
         {
            edit(message("Item ", field), [&] { inventory::set(project(), name, field, value); });
         };
      };
      return fields::group("Bag and use", {
         fields::row({
            fields::optional_choice("Pocket", pockets::names(battle), row.pocket,
                                    [give](const std::optional<std::string>& pocket)
            {
               give(inventory::kPocket)(pocket ? json::Value(*pocket) : json::Value());
            }),
            nodes::number("Price", row.price, 0, battles::inventory_compiler::kMaxPrice, give(inventory::kPrice)),
            fields::choice("Use", battles::inventory_compiler::item_uses(), row.use, give(inventory::kUse)),
            fields::choice("Target", battles::inventory_compiler::item_targets(), row.target,
                           give(inventory::kTarget)),
         }),
         fields::row({
            nodes::check("Key item", row.is_key, give(inventory::kKeyItem)).with({.tip = "Never consumed or sold"}),
            nodes::check("Consumed", row.is_consumed, give(inventory::kConsumed)),
            nodes::check("Holdable", row.is_holdable, give(inventory::kHoldable)),
            nodes::check("Allows eggs", row.allows_eggs, give(inventory::kEggs)),
         }),
      });
   }

   Node logic(const BattleProject& battle, const std::string& name)
   {
      std::map<std::string, std::optional<std::string>> hooks = inventory::use_logic(battle, name);
      std::string use = inventory::fields_of(battle, name).use;
      std::vector<std::string> needed = inventory::hooks_of(use);
      std::string text = message("# use ", use, ": ", needed.empty() ? "no use logic" : names_joined(needed,
         [](const std::string& one) { return "on " + one; }));
      std::vector<Node> buttons;

      for (const auto& [hook, source] : hooks)
      {
         text += message("\n\n", source.value_or(message("# no `on ", hook, "` handler")));
         buttons.push_back(nodes::button("Add " + hook, [this, name, key = hook]
         {
            edit("Add use logic", [&] { inventory::add_use(project(), name, key); });
         }).with({.tip = message("Write `on ", hook, " { fail; }` into the item's logic (its use grows to cover it)"),
                  .enabled = !source}));
      }

      CodeNode code = {.text = text, .is_read_only = true, .has_line_numbers = false, .commit = {}, .color = {},
                       .complete = {}, .help = {}};
      return fields::group("Use logic", {
         Node{std::move(code)}.with({.key = "use logic", .height = kLogicLines}),
         fields::row(buttons),
         recruits(battle, name),
         field_effect(battle, name),
      });
   }

   Node recruits(const BattleProject& battle, const std::string& name)
   {
      std::optional<RecruitCall> call = recruit::call_of(battle, name);
      std::string rules = recruit::is_stated(battle) ? "" : " (no recruit rules yet: Structure > Recruit)";
      auto give = [this, name](int64_t bonus)
      {
         edit("Recruit logic", [&] { recruit::set_call(project(), name, bonus); });
      };
      std::optional<Node> start;

      if (!call)
      {
         start = nodes::button("Recruit", [give] { give(kNewBonus); })
                    .with({.tip = "The item recruits the battler it is used on (use_battle; battle use, target "
                                  "battler)"});
      }

      return fields::row({
         nodes::number("Recruit bonus", call ? fields::typed(call->bonus).value_or(0) : 0, 0,
                       battles::kU8Max, give)
            .with({.tip = "The bonus the item passes the ruleset's recruit_odds pipeline"}),
         start,
         nodes::label(call ? message("recruits with bonus ", call->bonus, rules) : "does not recruit" + rules),
      });
   }

   Node field_effect(const BattleProject& battle, const std::string& name)
   {
      std::vector<std::string> names = field_effects::list().names(battle);
      std::optional<std::pair<std::string, std::string>> started = field_effects::of_item(battle, name);
      int64_t count = started ? fields::typed(started->second).value_or(field_effects::kDefaultAmount)
                              : field_effects::kDefaultAmount;
      auto give = [this, name](const std::string& effect, int64_t amount)
      {
         edit("Item field effect", [&] { field_effects::set_of_item(project(), name, effect, amount); });
      };
      std::string info = names.empty() ? "no field effects (Structure > Field effects)" : "starts none";
      std::optional<Node> choice;
      std::optional<Node> amount;

      if (!names.empty())
      {
         choice = fields::choice("Field effect", names, started ? std::optional(started->first) : std::nullopt,
                                 [give, count](const std::string& effect) { give(effect, count); });
      }

      if (started)
      {
         std::string unit;

         for (const FieldEffectRow& one : field_effects::rows(battle))
         {
            unit = one.name == started->first ? one.unit : unit;
         }

         info = trimmed(message("starts ", started->first, " for ", started->second, " ", unit));
         amount = nodes::number("for", count, 1, field_effects::kMaxAmount,
                                [give, effect = started->first](int64_t steps) { give(effect, steps); });
      }

      return fields::row({choice, amount, nodes::label(info)});
   }

   HolderPart passives_;
   HolderPart items_;
   EntryPart shops_;
   NamesPart sold_;
   std::string tab_ = battle_kinds::kPassives;
};

} // namespace

std::unique_ptr<BattlePanel> passives_items_panel(BattlePage& page)
{
   return std::make_unique<PassivesItemsPanel>(page);
}

} // namespace jasper::battle_edits::views
