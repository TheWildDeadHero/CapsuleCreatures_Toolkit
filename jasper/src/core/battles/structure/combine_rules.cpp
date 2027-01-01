/// @file
/// See combine_rules.h.
#include "battles/structure/combine_rules.h"

#include <algorithm>
#include <set>

#include "battles/battle_kinds.h"
#include "battles/structure/combination.h"
#include "battles/structure/combine_words.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/combine_compiler.h"
#include "compilers/battles/combine_tables.h"
#include "text.h"

namespace jasper::battle_edits::combine_rules
{

namespace
{

using namespace combine_words;
using battles::CombineCompiler;
using battles::shown;
using combination::list;

constexpr const char* kTableInputs = "inputs";
constexpr const char* kTableValues = "values";
constexpr const char* kSpeciesFields = "species_fields";
constexpr size_t kCellLength = 3;
constexpr size_t kCellResult = 2;

const std::vector<std::string> kRuleKeys = {
   kWhen, kChance, kWeight, kRecipe, kResult, kTable, kPick, kExpression,
};
const std::vector<std::string> kPickWords = {kOrder, kChoose, kElse};

std::string free_table(const json::Object& method, const std::string& name, const std::optional<std::string>& current)
{
   std::string given = trimmed(name);
   const json::Object* tables = method.child(kTables);
   bool is_taken = given != current && tables != nullptr && tables->child(given) != nullptr;

   if (given.empty() || is_taken)
   {
      deny("a table needs a name of its own (got ", json::repr(given), ")");
   }

   return given;
}

const json::Object& rule_of(const json::Object& method, int index)
{
   std::vector<const json::Object*> all = rules(method);

   if (index < 0 || index >= count_of(all))
   {
      deny("rule ", index, ": ", method.text_or(kName, ""), " has rules 0 to ", count_of(all) - 1);
   }

   return *at(all, index);
}

/// The place in the list of results of a rule among those that are objects.
int place_in_results(const json::Object& method, int index)
{
   const json::Object* rule = at(rules(method), index);
   const json::Array& results = *method.array(kResults);
   return place_of_first(results, [&](const json::Value& one) { return one.object() == rule; });
}

const json::Array& recipe_of(const json::Object& rule)
{
   static const json::Array kNothing;
   return rule.array(kRecipe) != nullptr ? *rule.array(kRecipe) : kNothing;
}

/// A recipe as text. @param equals  what stands between a key and its value
std::string recipe_line(const json::Object& rule, const std::string& separator, const std::string& equals)
{
   return join(mapped(recipe_of(rule), [&](const json::Value& one)
   {
      const json::Object* match = one.object();
      return match == nullptr ? shown(one) : names_joined(match->keys(), [&](const std::string& key)
      {
         return key + equals + shown(match->get(key));
      });
   }), separator);
}

std::string pick_line(const json::Object& rule)
{
   json::Object pick = pick_of(rule);
   std::vector<std::string> parts;

   if (pick.contains(kWhere))
   {
      parts.push_back("where " + shown(pick.get(kWhere)));
   }

   for (const std::string& key : kPickWords)
   {
      if (pick.contains(key))
      {
         parts.push_back(key + " " + shown(pick.get(key)));
      }
   }

   return parts.empty() ? "" : " pick " + join(parts, ", ");
}

json::Object& edit_table(json::Object& method, const std::string& table)
{
   return *method.edit_child(kTables)->edit_child(table);
}

} // namespace

std::vector<std::string> pick_choices(bool offers)
{
   return kept(CombineCompiler::pick_choices(), [&](const std::string& one)
   {
      return offers || one != CombineCompiler::kEvery;
   });
}

// -- Tables -----------------------------------------------------------------------------------------------------------

const json::Object& table_of(const json::Object& method, const std::string& table)
{
   const json::Object* all = method.child(kTables);
   const json::Object* found = all != nullptr ? all->child(table) : nullptr;

   if (found == nullptr)
   {
      deny("no table ", json::repr(table), " in ", method.text_or(kName, ""), " (tables: ",
           or_none(mapped(tables(method), [](const auto& one) { return one.first; })), ")");
   }

   return *found;
}

std::vector<Cell> cells(const json::Object& table)
{
   const json::Array* all = table.array(kCells);
   std::vector<Cell> found;

   for (size_t i = 0; all != nullptr && i < all->size(); i++)
   {
      const json::Array* cell = (*all)[i].array();

      if (cell != nullptr && cell->size() == kCellLength)
      {
         found.push_back({(*cell)[0], (*cell)[1], (*cell)[kCellResult]});
      }
   }

   return found;
}

std::vector<std::string> key_values(const BattleProject& project, const std::string& key)
{
   if (key == battles::GroupValues::kType)
   {
      return battle_edits::names(project.battle().data(), battle_kinds::kTypes);
   }

   const json::Object* field = named(project.data_of(kSpeciesFields), kSpeciesFields, key);
   return field != nullptr ? field->texts(kTableValues) : std::vector<std::string>();
}

void add_table(const BattleProject& project, const std::string& method, const std::string& table,
               const std::string& key)
{
   std::string name = free_table(list().entry(project, method), table, std::nullopt);
   list().change_entry(project, method, [&](json::Object& one)
   {
      one.child_or_new(kTables).set(name, json::Object{{kKey, key}, {kCells, json::Array()}});
   });
}

void remove_table(const BattleProject& project, const std::string& method, const std::string& table)
{
   const json::Object& one = list().entry(project, method);
   table_of(one, table);
   std::vector<const json::Object*> all = rules(one);
   std::vector<std::string> used;

   for (size_t i = 0; i < all.size(); i++)
   {
      if (all[i]->get(kTable).is(table))
      {
         used.push_back(std::to_string(i));
      }
   }

   if (!used.empty())
   {
      deny("table ", json::repr(table), " is used by rule(s) ", join(used, ", "));
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      live.edit_child(kTables)->remove(table);
      drop_empty(live, kTables);
   });
}

void rename_table(const BattleProject& project, const std::string& method, const std::string& old,
                  const std::string& name)
{
   const json::Object& one = list().entry(project, method);
   table_of(one, old);
   std::string now = free_table(one, name, old);
   list().change_entry(project, method, [&](json::Object& live)
   {
      rename_key(*live.edit_child(kTables), old, now);

      for (json::Object* rule : edit_rules(live))
      {
         if (rule->get(kTable).is(old))
         {
            rule->set(kTable, now);
         }
      }
   });
}

void set_table(const BattleProject& project, const std::string& method, const std::string& table,
               const TableChange& change)
{
   table_of(list().entry(project, method), table);
   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Object& given = edit_table(live, table);

      if (change.key)
      {
         given.set(kKey, *change.key);
      }

      if (change.is_symmetric)
      {
         put(given, kSymmetric, *change.is_symmetric ? json::Value() : json::Value(false));
      }

      if (change.inputs)
      {
         json::Array inputs;
         inputs.add(change.inputs->first);
         inputs.add(change.inputs->second);
         bool is_usual = *change.inputs == std::pair(int64_t{0}, int64_t{1});
         put(given, kTableInputs, is_usual ? json::Value() : json::Value(std::move(inputs)));
      }
   });
}

void set_cell(const BattleProject& project, const std::string& method, const std::string& table, const Cell& cell)
{
   bool is_symmetric = !(table_of(list().entry(project, method), table).get(kSymmetric) == json::Value(false));
   auto is_it = [&](const json::Value& one)
   {
      const json::Array* old = one.array();

      if (old == nullptr || old->size() != kCellLength)
      {
         return false;
      }

      return ((*old)[0] == cell.row && (*old)[1] == cell.column) ||
             (is_symmetric && (*old)[0] == cell.column && (*old)[1] == cell.row);
   };
   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Array& all = edit_table(live, table).array_or_new(kCells);
      std::erase_if(all.edit_all(), is_it);

      if (cell.result.is_null())
      {
         return;
      }

      if (static_cast<int>(all.size()) >= battles::combine_tables::kMaxCells)
      {
         deny("a table holds at most ", battles::combine_tables::kMaxCells, " cells");
      }

      json::Array made;
      made.add(cell.row);
      made.add(cell.column);
      made.add(cell.result);
      all.add(std::move(made));
   });
}

// -- Rules ------------------------------------------------------------------------------------------------------------

std::string kind_of(const json::Object& rule)
{
   for (const std::string& kind : CombineCompiler::rule_kinds())
   {
      if (rule.contains(kind))
      {
         return kind;
      }
   }

   return "";
}

void add(const BattleProject& project, const std::string& method, const json::Object& rule, std::optional<int> at)
{
   if (count_of(rules(list().entry(project, method))) >= CombineCompiler::kMaxRules)
   {
      deny("at most ", CombineCompiler::kMaxRules, " rules");
   }

   if (kind_of(rule).empty())
   {
      deny("a rule is one of ", join(CombineCompiler::rule_kinds(), ", "));
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      insert_entry(live.array_or_new(kResults), rule, at);
   });
}

void remove(const BattleProject& project, const std::string& method, int index)
{
   const json::Object& one = list().entry(project, method);
   rule_of(one, index);

   if (rules(one).size() == 1)
   {
      deny("a method needs a result rule");
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      int place = place_in_results(live, index);
      live.edit_array(kResults)->remove_at(static_cast<size_t>(place));
   });
}

void move(const BattleProject& project, const std::string& method, int index, int by)
{
   const json::Object& one = list().entry(project, method);
   rule_of(one, index);

   if (index + by >= 0 && index + by < count_of(rules(one)))
   {
      list().change_entry(project, method, [&](json::Object& live)
      {
         int place = place_in_results(live, index);
         move_entry(*live.edit_array(kResults), place, by);
      });
   }
}

void set(const BattleProject& project, const std::string& method, int index,
         const std::vector<std::pair<std::string, json::Value>>& parts)
{
   rule_of(list().entry(project, method), index);
   std::set<std::string> unknown;

   for (const auto& [key, value] : parts)
   {
      if (!contains(kRuleKeys, key))
      {
         unknown.insert(key);
      }
   }

   if (!unknown.empty())
   {
      deny("unknown rule part(s) ", join(std::vector<std::string>(unknown.begin(), unknown.end()), ", "));
   }

   list().change_entry(project, method, [&](json::Object& live)
   {
      json::Object& rule = *at(edit_rules(live), index);

      for (const auto& [key, value] : parts)
      {
         put(rule, key, value.is("") ? json::Value() : value);
      }
   });
}

void set_chance(const BattleProject& project, const std::string& method, int index, const std::string& value,
                std::optional<int64_t> out_of)
{
   json::Value chance;

   if (is_filled(value))
   {
      json::Object made = {{kValue, trimmed(value)}};
      put(made, kOutOf, out_of == CombineCompiler::kDefaultOutOf ? std::nullopt : out_of);
      chance = std::move(made);
   }

   set(project, method, index, {{kChance, chance}});
}

void set_weight(const BattleProject& project, const std::string& method, int index, const std::string& value)
{
   set(project, method, index, {{kWeight, weight_of(value)}});
}

// -- As text ----------------------------------------------------------------------------------------------------------

json::Value weight_of(const std::string& text)
{
   json::Value value = asked::expression(text);
   return value == json::Value(1) ? json::Value() : value;
}

std::string chance_text(const json::Object& rule)
{
   const json::Object* chance = rule.child(kChance);
   return chance == nullptr ? "" : shown(chance->get(kValue)) + " in " +
                                      shown(chance->get(kOutOf, CombineCompiler::kDefaultOutOf));
}

json::Array read_recipe(const std::string& text)
{
   std::vector<std::string> parts(1);
   int depth = 0;

   for (char letter : text)
   {
      depth += letter == '(' ? 1 : letter == ')' ? -1 : 0;

      if (letter == ',' && depth == 0)
      {
         parts.emplace_back();
      }
      else
      {
         parts.back() += letter;
      }
   }

   json::Array made;

   for (const std::string& part : parts)
   {
      std::string given = trimmed(part);
      size_t equals = given.find('=');

      if (given.empty())
      {
         continue;
      }

      if (equals == std::string::npos)
      {
         made.add(given);
      }
      else
      {
         made.add(json::Object{{trimmed(given.substr(0, equals)),
                                asked::number_or_name(trimmed(given.substr(equals + 1)))}});
      }
   }

   return made;
}

std::string recipe_text(const json::Object& rule)
{
   return recipe_line(rule, ", ", "=");
}

std::string describe(const json::Object& rule)
{
   std::string when = rule.text(kWhen) != nullptr ? " when " + *rule.text(kWhen) : "";
   std::string chance = chance_text(rule);
   when += chance.empty() ? "" : " chance " + chance;
   when += rule.contains(kWeight) ? " weight " + shown(rule.get(kWeight)) : "";
   std::string kind = kind_of(rule);

   if (kind == kRecipe)
   {
      return message("recipe ", recipe_line(rule, " + ", " "), " -> ", shown(rule.get(kResult)), when);
   }

   if (kind == kTable)
   {
      return message("table ", shown(rule.get(kTable)), pick_line(rule), when);
   }

   return kind == kExpression ? message("expression ", shown(rule.get(kExpression)), when) : "";
}

json::Object pick_of(const json::Object& rule)
{
   const json::Value& pick = rule.get(kPick);

   if (pick.text() != nullptr)
   {
      return {{kWhere, pick}};
   }

   return pick.object() != nullptr ? *pick.object() : json::Object();
}

void drop_empty(json::Object& holder, const std::string& key)
{
   const json::Value& value = holder.get(key);

   if ((value.array() != nullptr && value.array()->empty()) ||
       (value.object() != nullptr && value.object()->empty()))
   {
      holder.remove(key);
   }
}

} // namespace jasper::battle_edits::combine_rules
