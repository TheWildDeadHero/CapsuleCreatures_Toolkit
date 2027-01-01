/// @file
/// See transforms_part.h.
#include "battle_panels/content/transforms_part.h"

#include <algorithm>

#include "battle_panels/fields.h"
#include "battles/battle_kinds.h"
#include "battles/content/growth_edits.h"
#include "battles/structure/level_rules.h"
#include "collections.h"
#include "compilers/battles/when_scope.h"
#include "json/json_text.h"
#include "numbers.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

constexpr const char* kSetLabel = "Set transformation";
constexpr const char* kLevel = "level";
constexpr const char* kFirstWhen = "level >= 2";

enum Column
{
   kIntoColumn = 1,
   kWhenColumn,
   kTriggersColumn,
   kItemColumn,
   kAlsoColumn,
};

/// Roles and their numbers: "friendship=220 stat_training.attack=4".
json::Object assignments(const std::string& text)
{
   json::Object roles;

   for (const std::string& word : split(replaced(trimmed(text), "\t", " "), ' '))
   {
      if (word.empty())
      {
         continue;
      }

      std::vector<std::string> parts = split(word, '=');
      std::optional<int64_t> value = parts.size() == kPairSize ? fields::typed(parts.back()) : std::nullopt;

      if (!value)
      {
         deny("roles: ROLE=NUMBER or ROLE.STAT=NUMBER (got ", json::repr(word), ")");
      }

      auto [role, stat] = split_once(parts.front(), '.');

      if (stat.empty())
      {
         roles.set(role, *value);
      }
      else
      {
         roles.child_or_new(role).set(stat, *value);
      }
   }

   return roles;
}

} // namespace

Node trigger_checks(const std::optional<std::vector<std::string>>& on,
                    const std::function<void(const json::Value&)>& set)
{
   std::vector<std::string> given = on.value_or(std::vector<std::string>{});
   std::vector<Node> parts = {nodes::label("On (none: from the condition)")};

   for (const std::string& name : battles::WhenScope::triggers())
   {
      parts.push_back(nodes::check(name, contains(given, name), [name, given, set](bool is_on)
      {
         std::vector<std::string> wanted = kept(battles::WhenScope::triggers(), [&](const std::string& one)
         {
            return one == name ? is_on : contains(given, one);
         });
         set(wanted.empty() ? json::Value() : json::Value(json::Array::of(wanted)));
      }));
   }

   return fields::row(parts);
}

TransformsPart::TransformsPart(BattlePanel& panel)
   : panel_(panel), rules_(panel, "transformations"), trigger_(battles::WhenScope::triggers().front())
{
}

Node TransformsPart::node(const BattleProject& battle, const std::string& species)
{
   std::vector<TransformRow> rows = growth_edits::transforms(battle, species);
   std::vector<std::string> all = battle.names(battle_kinds::kSpecies);
   std::vector<std::string> or_none = {fields::kNone};
   append(or_none, all);

   RowActions actions;
   actions.commit = [this, species](int row, int column, const std::string& text)
   {
      change(species, row, column, text);
   };
   actions.tick = [this, species](int row, int, bool is_on) { set(species, row, growth_edits::kTakesItem, is_on); };
   actions.add = [this, species, all]
   {
      constexpr const char* kLabel = "Add transformation";
      panel_.ask_one(kLabel, "Becomes", all, [this, species](const std::string& into)
      {
         auto add = [this, species, into](const std::string& when)
         {
            panel_.edit(kLabel, [&]
            {
               growth_edits::add_transform(panel_.project(), species, {.into = into, .when = when});
            });
         };
         panel_.ask_value(kLabel, "When", kFirstWhen, add);
      });
   };
   actions.remove = [this, species](int row)
   {
      panel_.edit("Remove transformation",
                  [&] { growth_edits::remove_transform(panel_.project(), species, row); });
   };
   actions.move = [this, species](int row, int by)
   {
      panel_.edit("Move transformation", [&] { growth_edits::move_transform(panel_.project(), species, row, by); });
   };

   Node table = rules_.node(
      {{.title = "#"},
       {.title = "Becomes", .options = all},
       {.title = "When", .is_text = true,
        .tip = "For example level >= 16, item == fire_stone, time_of_day == night"},
       {.title = "Looked at on"},
       {.title = "Uses up the item"},
       {.title = "Also", .options = or_none}},
      mapped(rows, [](const TransformRow& one)
      {
         return Cells{{std::to_string(one.index)}, {one.into}, {one.when}, {join(one.triggers, ", ")},
                      box(one.takes_item), {one.also.value_or(fields::kNone)}};
      }), actions);

   std::optional<int> now = rules_.picked(count_of(rows));
   std::optional<Node> triggers;

   if (now)
   {
      triggers = trigger_checks(at(rows, *now).on, [this, species, index = at(rows, *now).index](
                                                      const json::Value& wanted)
      {
         set(species, index, growth_edits::kOn, wanted);
      });
   }

   return nodes::column({table, triggers, trial(battle, species)});
}

void TransformsPart::set(const std::string& species, int row, const std::string& field,
                         const json::Value& value) const
{
   panel_.edit(kSetLabel, [&] { growth_edits::set_transform(panel_.project(), species, row, field, value); });
}

void TransformsPart::change(const std::string& species, int row, int column, const std::string& text) const
{
   switch (column)
   {
   case kIntoColumn:
      set(species, row, growth_edits::kInto, text);
      break;

   case kWhenColumn:
      set(species, row, growth_edits::kWhen, trimmed(text));
      break;

   case kAlsoColumn:
      set(species, row, growth_edits::kAlso, text == fields::kNone ? json::Value() : json::Value(text));
      break;

   default:
      break;
   }
}

Node TransformsPart::trial(const BattleProject& battle, const std::string& species)
{
   int64_t most = level_rules::most(battle);
   std::vector<std::string> items = battle.names(battle_kinds::kItems);
   level_ = std::min(level_, most);
   item_ = item_ && contains(items, *item_) ? item_ : std::nullopt;

   std::vector<Node> controls = {
      fields::choice("on", battles::WhenScope::triggers(), trigger_, panel_.keeps(trigger_)),
      fields::optional_choice("item", items, item_, panel_.keeps(item_)),
      nodes::number(kLevel, level_, 1, most, panel_.keeps(level_)),
   };

   for (const ContextRow& row : transformation::contexts(battle))
   {
      controls.push_back(context_field(row));
   }

   controls.push_back(nodes::text("other roles", other_roles_, panel_.keeps(other_roles_))
                         .with({.tip = "For example friendship=220 stat_training.attack=4"}));
   return fields::group("Preview", {
      fields::row(controls),
      nodes::label(result(battle, species)).with({.key = "result"}),
   });
}

Node TransformsPart::context_field(const ContextRow& row)
{
   auto give = [this, name = row.name](const json::Value& value)
   {
      context_.set(name, value);
      panel_.refresh();
   };

   if (row.values.empty())
   {
      return nodes::number(row.name, context_.integer(row.name, row.usual), row.low, row.high,
                           [give](int64_t value) { give(value); });
   }

   const std::string* given = context_.text(row.name);
   bool is_usual_there = row.usual >= 0 && row.usual < static_cast<int64_t>(row.values.size());
   std::optional<std::string> now = is_usual_there ? std::optional(row.values[static_cast<size_t>(row.usual)])
                                                   : std::nullopt;
   return fields::choice(row.name, row.values, given != nullptr && contains(row.values, *given) ? *given : now,
                         [give](const std::string& value) { give(value); });
}

std::string TransformsPart::result(const BattleProject& battle, const std::string& species) const
{
   try
   {
      json::Object roles = assignments(other_roles_);

      if (!roles.contains(kLevel))
      {
         roles.set(kLevel, level_);
      }

      json::Object given;

      for (const ContextRow& row : transformation::contexts(battle))
      {
         if (context_.contains(row.name))
         {
            given.set(row.name, context_.get(row.name));
         }
      }

      auto [change, found] = growth_edits::preview(battle, species, roles,
                                                   {.trigger = trigger_, .item = item_, .context = given});
      std::string lines = message(species, " ", GrowthChange::text_of(change));

      for (const RuleRow& one : found)
      {
         lines += message("\n", one.owner, ": ", one.when, one.holds ? " holds" : " does not hold",
                          one.listens ? "" : message(" (not looked at on ", trigger_, ")"));
      }

      return lines;
   }
   catch (const StudioError& error)
   {
      return message("(", error.what(), ")");
   }
}

} // namespace jasper::battle_edits::views
