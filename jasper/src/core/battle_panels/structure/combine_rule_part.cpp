/// @file
/// The rules that say what comes out of a combination.
#include <utility>

#include "battle_panels/fields.h"
#include "battle_panels/structure/combine_parts.h"
#include "battles/battle_kinds.h"
#include "battles/entry_tools.h"
#include "battles/structure/combine_rules.h"
#include "battles/structure/combine_words.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "text.h"

namespace jasper::battle_edits::views
{

namespace
{

using battles::CombineCompiler;

constexpr const char* kSet = "Combination rule";
constexpr const char* kAddRecipe = "Add recipe";
constexpr int64_t kUsualOutOf = 100;

} // namespace

CombineRulePart::CombineRulePart(BattlePanel& panel) : panel_(panel), rows_(panel, "combination rules")
{
}

Node CombineRulePart::node(const BattleProject& battle, const std::string& method, const json::Object& given)
{
   std::vector<const json::Object*> rules = combine_words::rules(given);
   std::vector<std::string> tables = mapped(combine_words::tables(given), [](const auto& one) { return one.first; });
   RowActions actions;
   actions.remove = [this, method](int row)
   {
      panel_.edit("Remove combination rule", [&] { combine_rules::remove(panel_.project(), method, row); });
   };
   actions.move = [this, method](int row, int by)
   {
      panel_.edit("Move combination rule", [&] { combine_rules::move(panel_.project(), method, row, by); });
   };
   actions.more = [this, method, tables](std::optional<int> row) { return adders(method, tables, row); };

   Rows rows;

   for (const json::Object* rule : rules)
   {
      rows.push_back({{std::to_string(rows.size())}, {combine_rules::describe(*rule)}});
   }

   Node table = rows_.node({{.title = "#"}, {.title = "Rule"}}, std::move(rows), actions);
   std::optional<int> now = rows_.picked(count_of(rules));
   std::optional<Node> shown;

   if (now)
   {
      shown = form(battle, method, *now, *at(rules, *now), combination::offers_results(given));
   }

   return nodes::column({
      nodes::row({fields::choice("Results", CombineCompiler::result_choosers(), combination::chooser_of(given),
                                 [this, method](const std::string& who)
      {
         panel_.edit(kSet, [&] { combination::set_result_chooser(panel_.project(), method, who); });
      }).with({.tip = "first: the first rule that matches gives the result; player: a menu of every match; random: a "
                      "draw by weight; best: the highest weight"})}),
      table,
      shown,
   });
}

std::vector<Node> CombineRulePart::adders(const std::string& method, const std::vector<std::string>& tables,
                                          std::optional<int> after)
{
   return {
      nodes::button("Recipe", [this, method, after] { add_recipe(method, after); })
         .with({.tip = "Inputs (species, any, FIELD=VALUE, type=TYPE, item=ITEM, when=CONDITION) give a species"}),
      nodes::button("Table", [this, method, tables, after]
      {
         panel_.ask_one("Add table rule", "Table", tables, [this, method, after](const std::string& table)
         {
            add(method, after, {{combine_rules::kTable, table}});
         });
      }).with({.tip = "A table's group, a member picked", .enabled = !tables.empty()}),
      nodes::button("Expression", [this, method, after]
      {
         panel_.ask_name("Add expression rule", "", [this, method, after](const std::string& text)
         {
            add(method, after, {{combine_rules::kExpression, text}});
         }, "Species (e.g. first.species)");
      }).with({.tip = "A species index expression"}),
   };
}

void CombineRulePart::add(const std::string& method, std::optional<int> after, const json::Object& rule)
{
   std::optional<int> place = after ? std::optional(*after + 1) : std::nullopt;

   if (panel_.edit("Add combination rule", [&] { combine_rules::add(panel_.project(), method, rule, place); }) && place)
   {
      rows_.pick(*place);
      panel_.refresh();
   }
}

void CombineRulePart::add_recipe(const std::string& method, std::optional<int> after)
{
   panel_.ask_value(kAddRecipe,
                    "Inputs (comma separated: species, any, FIELD=VALUE, type=TYPE, item=ITEM or when=CONDITION)", "",
                    [this, method, after](const std::string& text)
   {
      panel_.try_change(kAddRecipe, [&]
      {
         json::Array recipe = combine_rules::read_recipe(text);
         panel_.ask_one(kAddRecipe, "Gives", names(panel_.project().battle().data(), battle_kinds::kSpecies),
                        [this, method, after, recipe](const std::string& species)
         {
            add(method, after, {{combine_words::kRecipe, recipe}, {combine_words::kResult, species}});
         });
      });
   });
}

Node CombineRulePart::form(const BattleProject& battle, const std::string& method, int index, const json::Object& rule,
                           bool offers) const
{
   auto set = [this, method, index](const char* part)
   {
      return [this, method, index, part](const auto& value)
      {
         panel_.edit(kSet, [&]
         {
            combine_rules::set(panel_.project(), method, index, {{part, json::Value(value)}});
         });
      };
   };
   std::string kind = combine_rules::kind_of(rule);
   std::vector<Node> parts;

   if (kind == combine_words::kRecipe)
   {
      parts.push_back(nodes::text("Recipe", combine_rules::recipe_text(rule),
                                  [this, method, index](const std::string& text)
      {
         panel_.edit(kSet, [&]
         {
            combine_rules::set(panel_.project(), method, index,
                               {{combine_words::kRecipe, combine_rules::read_recipe(text)}});
         });
      }));
      parts.push_back(nodes::row({fields::choice("Gives", names(battle.battle().data(), battle_kinds::kSpecies),
                                                 text_in(rule, combine_words::kResult), set(combine_words::kResult))}));
   }
   else if (kind == combine_rules::kExpression)
   {
      parts.push_back(fields::expression("Species", rule.get(combine_rules::kExpression),
                                         set(combine_rules::kExpression)));
   }

   parts.push_back(fields::expression("When", rule.get(combine_words::kWhen), set(combine_words::kWhen))
                      .with({.tip = "Empty: always"}));
   parts.push_back(chance(method, index, rule));

   if (offers)
   {
      parts.push_back(fields::expression("Weight", rule.get(combine_rules::kWeight),
                                         [this, method, index](const std::string& text)
      {
         panel_.edit(kSet, [&] { combine_rules::set_weight(panel_.project(), method, index, text); });
      }).with({.tip = "How much the rule counts when a draw or the highest weight picks (empty: 1; 0: it is left out). "
                      "E.g. 3, result.level"}));
   }

   if (kind == combine_rules::kTable)
   {
      parts.push_back(pick(method, index, rule, offers));
   }

   return nodes::column(parts);
}

Node CombineRulePart::chance(const std::string& method, int index, const json::Object& rule) const
{
   const json::Object* given = rule.child(combine_rules::kChance);
   int64_t out_of = given != nullptr ? given->integer(combine_rules::kOutOf, kUsualOutOf) : kUsualOutOf;
   json::Value value = given != nullptr ? given->get(combine_words::kValue) : json::Value();
   auto set = [this, method, index](const std::string& text, int64_t most)
   {
      panel_.edit(kSet, [&] { combine_rules::set_chance(panel_.project(), method, index, text, most); });
   };
   return nodes::column({
      fields::expression("Chance", value, [set, out_of](const std::string& text) { set(text, out_of); })
         .with({.tip = "Empty: always"}),
      nodes::row({nodes::number("Out of", out_of, 1, battles::kU16Max,
                                [set, text = fields::shown(value)](int64_t most) { set(text, most); })
                     .with({.enabled = given != nullptr})}),
   });
}

Node CombineRulePart::pick(const std::string& method, int index, const json::Object& rule, bool offers) const
{
   json::Object now = combine_rules::pick_of(rule);
   std::vector<std::string> choices = combine_rules::pick_choices(offers);
   const std::vector<std::string>& others = CombineCompiler::pick_else();
   auto change = [this, method, index, now](const char* key, const std::string& usual = "")
   {
      return [this, method, index, now, key, usual](const std::string& text)
      {
         json::Object made = now;
         bool is_usual = trimmed(text).empty() || text == usual;
         put(made, key, is_usual ? json::Value() : json::Value(trimmed(text)));
         panel_.edit(kSet, [&]
         {
            combine_rules::set(panel_.project(), method, index,
                               {{combine_words::kPick, made.empty() ? json::Value() : json::Value(made)}});
         });
      };
   };
   return nodes::column({
      fields::expression("Pick where", now.get(combine_rules::kWhere), change(combine_rules::kWhere))
         .with({.tip = "Empty: any member"}),
      fields::row({
         nodes::text("Pick order", fields::shown(now.get(combine_words::kOrder)), change(combine_words::kOrder))
            .with({.tip = message("Empty: the ", CombineCompiler::kIndex, " order")}),
         fields::choice("Pick", choices, now.text_or(combine_rules::kChoose, choices.front()),
                        change(combine_rules::kChoose, choices.front())),
         fields::choice("Else", others, now.text_or(combine_rules::kElse, others.front()),
                        change(combine_rules::kElse, others.front())),
      }),
   });
}

} // namespace jasper::battle_edits::views
