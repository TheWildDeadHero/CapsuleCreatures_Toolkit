/// @file
/// See formulas.h.
#include "battles/structure/formulas.h"

#include <regex>

#include "battles/battle_kinds.h"
#include "battles/expressions.h"
#include "battles/structure/named_list.h"
#include "battles/structure/script_mentions.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "text.h"

namespace jasper::battle_edits::formulas
{

namespace
{

constexpr const char* kOfStats = "stat_formulas";
constexpr const char* kOthers = "formulas";
constexpr const char* kRange = "range";
constexpr const char* kArguments = "args";
constexpr const char* kPipelines = "pipelines";

/// A section of the ruleset; empty without one.
const json::Object& section(const BattleProject& project, const char* key)
{
   static const json::Object kNothing;
   const json::Object* found = project.ruleset().data().child(key);
   return found != nullptr ? *found : kNothing;
}

std::string text_at(const json::Object& one, const char* key)
{
   return battles::shown(one.get(key, ""));
}

} // namespace

std::vector<std::string> of_stats(const BattleProject& project)
{
   return section(project, kOfStats).keys();
}

std::vector<std::string> named(const BattleProject& project)
{
   const json::Object& formulas = section(project, kOthers);
   return kept(formulas.keys(), [&](const std::string& name)
   {
      const json::Object* one = formulas.child(name);
      return one != nullptr && one->contains(kArguments);
   });
}

std::optional<std::vector<std::string>> arguments_of(const BattleProject& project, const std::string& name)
{
   const json::Object* one = section(project, kOthers).child(name);

   if (one == nullptr)
   {
      return std::nullopt;
   }

   if (const json::Array* list = one->array(kArguments))
   {
      return list->texts();
   }

   const json::Object* ranges = one->child(kArguments);
   return ranges != nullptr ? std::optional(ranges->keys()) : std::nullopt;
}

std::vector<std::string> all(const BattleProject& project)
{
   std::vector<std::string> found = mapped(pipeline_contracts::formula_slots(),
                                           [](const auto& slot) { return slot.first; });
   append(found, named(project));
   append(found, of_stats(project));
   return found;
}

std::vector<std::string> inputs_of(const BattleProject& project, const std::string& name)
{
   if (const std::vector<std::string>* slot = pipeline_contracts::slot_inputs(name))
   {
      return *slot;
   }

   if (contains(named(project), name))
   {
      return arguments_of(project, name).value_or(std::vector<std::string>());
   }

   return contains(of_stats(project), name) ? pipeline_contracts::stat_inputs() : std::vector<std::string>();
}

json::Object entry(const BattleProject& project, const std::string& name)
{
   const json::Object* found = section(project, contains(of_stats(project), name) ? kOfStats : kOthers).child(name);
   return found != nullptr ? *found : json::Object();
}

void set(const BattleProject& project, const std::string& name, const Change& change)
{
   for (const std::string& argument : change.arguments.value_or(std::vector<std::string>()))
   {
      if (std::optional<std::string> problem = expressions::name_problem(argument))
      {
         deny(name, ": ", *problem);
      }
   }

   bool of_stat = contains(of_stats(project), name);
   bool is_named = !of_stat && pipeline_contracts::slot_inputs(name) == nullptr;

   if (change.arguments && !is_named)
   {
      deny(name, ": only a named formula takes arguments (its inputs are the engine's)");
   }

   if (is_named && !battles::is_identifier(name))
   {
      deny(json::repr(name), ": a formula name is a lower-case identifier");
   }

   json::Object& formulas = project.ruleset().edit_data().child_or_new(of_stat ? kOfStats : kOthers);

   if (!formulas.contains(name))
   {
      formulas.set(name, json::Object{{kExpression, "0"}, {kRange, json::Array({0, 0})}});
   }

   json::Object& formula = formulas.child_or_new(name);

   if (change.arguments)
   {
      formula.set(kArguments, json::Array::of(*change.arguments));
   }
   else if (is_named && !formula.contains(kArguments))
   {
      formula.set(kArguments, json::Array());
   }

   if (change.expression)
   {
      formula.set(kExpression, *change.expression);
   }

   constexpr size_t kBounds = 2;
   json::Array range = formula.array(kRange) != nullptr ? *formula.array(kRange) : json::Array({0, 0});

   while (range.size() < kBounds)
   {
      range.add(0);
   }

   if (change.low)
   {
      range.edit(0) = *change.low;
   }

   if (change.high)
   {
      range.edit(1) = *change.high;
   }

   formula.set(kRange, std::move(range));
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   std::regex call("\\b" + script_mentions::pattern_of(name) + "\\s*\\(");
   std::vector<std::string> found;

   for (const auto& [pipeline, value] : section(project, kPipelines))
   {
      int number = 0;

      for (const json::Value& step : value.array() != nullptr ? *value.array() : json::Array())
      {
         if (step.object() != nullptr &&
             std::regex_search(text_at(*step.object(), kExpression) + " " + text_at(*step.object(), "span"), call))
         {
            found.push_back(message("pipeline ", pipeline, " step ", number));
         }

         number++;
      }
   }

   for (const auto& [other, value] : section(project, kOthers))
   {
      if (other != name && value.object() != nullptr &&
          std::regex_search(text_at(*value.object(), kExpression), call))
      {
         found.push_back("formula " + other);
      }
   }

   for (const json::Object* one : project.data_of("resources").objects("resources"))
   {
      for (const char* key : {"max", "regen"})
      {
         if (one->get(key).is(name))
         {
            found.push_back(message("resource ", battles::shown(one->get(kName)), " ", key));
         }
      }
   }

   for (const json::Object* one : project.data_of(battle_kinds::kMoves).objects(battle_kinds::kMoves))
   {
      const json::Object* costs = one->child("cost");

      for (const auto& [resource, cost] : costs != nullptr ? *costs : json::Object())
      {
         if (cost.is(name))
         {
            found.push_back(message("move ", battles::shown(one->get(kName)), " cost ", resource));
         }
      }
   }

   const json::Object* training = project.data_of("training").child("training");

   if (training != nullptr && training->get("gain").is(name))
   {
      found.push_back("training gain");
   }

   return found;
}

void remove(const BattleProject& project, const std::string& name)
{
   if (!contains(named(project), name))
   {
      deny("no named formula ", json::repr(name), " (named formulas: ", or_none(named(project)), ")");
   }

   if (std::vector<std::string> found = users(project, name); !found.empty())
   {
      found.resize(std::min(found.size(), kShownUsers));
      deny("formula ", json::repr(name), " is still called by: ", join(found, ", "));
   }

   project.ruleset().edit_data().edit_child(kOthers)->remove(name);
}

} // namespace jasper::battle_edits::formulas
