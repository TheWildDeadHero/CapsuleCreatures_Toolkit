/// @file
/// See ai_rules_part.h.
#include "battle_panels/logic/ai_rules_part.h"

#include <utility>
#include <vector>

#include "battle_panels/fields.h"
#include "collections.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kDefaultMark = " (default)";

std::string numbers_of(const AiRuleRow& rule)
{
   std::vector<std::string> parts;

   for (const auto& [key, value] : rule.numbers)
   {
      if (value)
      {
         parts.push_back(message(key, " ", *value, contains(rule.stated, key) ? "" : kDefaultMark));
      }
   }

   std::string numbers = join(parts, ", ");
   return !rule.item ? numbers : numbers.empty() ? *rule.item : message(*rule.item, "; ", numbers);
}

std::optional<int64_t> number_of(const AiRuleRow& rule, const std::string& key)
{
   for (const auto& [name, value] : rule.numbers)
   {
      if (name == key && contains(rule.stated, key))
      {
         return value;
      }
   }

   return std::nullopt;
}

/// What a kind of rule takes.
std::vector<battles::AiArgument> arguments_of(const std::string& list, const std::string& kind)
{
   for (const auto& [name, arguments] : ai_edits::kinds_of(list))
   {
      if (name == kind)
      {
         return arguments;
      }
   }

   return {};
}

} // namespace

AiRulesPart::AiRulesPart(BattlePanel& panel, std::string list, std::string title)
   : panel_(panel), list_(std::move(list)), title_(std::move(title)), rows_(panel, title_)
{
}

Node AiRulesPart::node(const BattleProject& battle, const std::string& profile)
{
   std::vector<AiRuleRow> rules = ai_edits::rules(battle, profile, list_);
   std::vector<std::string> kinds = mapped(ai_edits::kinds_of(list_), [](const auto& one) { return one.first; });
   kind_ = contains(kinds, kind_) ? kind_ : kinds.front();

   RowActions actions;
   actions.remove = [this, profile](int row)
   {
      panel_.edit("Remove AI rule", [&] { ai_edits::remove_rule(panel_.project(), {profile, list_, row}); });
   };
   actions.move = [this, profile](int row, int by)
   {
      panel_.edit("Move AI rule", [&] { ai_edits::move_rule(panel_.project(), {profile, list_, row}, by); });
   };
   actions.more = [this, kinds, profile](std::optional<int> row)
   {
      return std::vector<Node>
      {
         nodes::choice("", kinds, kind_, panel_.keeps(kind_)).with({.key = list_ + " kind"}),
         nodes::button("Add", [this, profile, row] { add(profile, row); })
            .with({.key = "add " + list_, .tip = "Add the rule after the selected one"}),
      };
   };

   std::optional<int> now = rows_.picked(count_of(rules));
   return fields::group(title_, {
      rows_.node({{.title = "#"}, {.title = "Rule"}, {.title = "Numbers"}}, mapped(rules, [](const AiRuleRow& one)
      {
         return Cells{{.text = std::to_string(one.index)}, {.text = one.rule}, {.text = numbers_of(one)}};
      }), actions),
      now ? std::optional(form(battle, profile, at(rules, *now))) : std::nullopt,
   });
}

void AiRulesPart::add(const std::string& profile, std::optional<int> now)
{
   int place = now ? *now + 1 : 0;
   bool is_done = panel_.edit("Add AI rule", [&]
   {
      ai_edits::add_rule(panel_.project(), profile, list_, kind_, std::nullopt, place);
   });

   if (is_done)
   {
      rows_.pick(place);
      panel_.refresh();
   }
}

Node AiRulesPart::form(const BattleProject& battle, const std::string& profile, const AiRuleRow& rule) const
{
   std::vector<Node> made;
   ai_edits::RulePlace place = {profile, list_, rule.index};

   if (list_ == ai_edits::kItems)
   {
      made.push_back(fields::choice("item", ai_edits::item_choices(battle), rule.item,
                                    [this, place](const std::string& item)
      {
         panel_.edit("Set AI rule item", [&]
         {
            ai_edits::set_item(panel_.project(), place.profile, place.index, item);
         });
      }));
   }

   for (const battles::AiArgument& one : arguments_of(list_, rule.rule))
   {
      made.push_back(fields::optional_number(one.key, number_of(rule, one.key),
                                             {.least = one.lowest, .most = one.highest},
                                             [this, place, key = one.key](const std::optional<int64_t>& value)
      {
         panel_.edit("Set AI rule", [&] { ai_edits::set_number(panel_.project(), place, key, value); });
      }).with({.tip = message(one.lowest, " to ", one.highest, "; ",
                              one.usual ? message("empty: the engine's default ", *one.usual)
                                        : std::string("empty: not used"))}));
   }

   return fields::row(made);
}

} // namespace jasper::battle_edits::views
