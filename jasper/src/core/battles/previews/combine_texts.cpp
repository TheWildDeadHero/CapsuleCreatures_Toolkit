/// @file
/// See combine_texts.h.
#include "battles/previews/combine_texts.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/previews/combine_passing.h"
#include "battles/previews/combine_preview.h"
#include "battles/structure/combine_rules.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_compiler.h"

namespace jasper::battle_edits::combine_texts
{

namespace
{

using battles::CombineCompiler;

constexpr int kDecimal = 10;
constexpr const char* kFlagPrefix = "flag.";
constexpr const char* kVariablePrefix = "var.";

/// Who picks among several results.
enum class Chooser
{
   First,
   Player,
   Draw,
   Best,
};

Chooser chooser_of(const CombineOutcome& outcome)
{
   return static_cast<Chooser>(index_of(CombineCompiler::result_choosers(), outcome.chooser));
}

std::string offer_words(Chooser chooser)
{
   switch (chooser)
   {
   case Chooser::Player:
      return "the player picks one";
   case Chooser::Draw:
      return "a draw picks one";
   default:
      return "the highest weight";
   }
}

std::optional<std::string> group_name(const BattleProject& project, const battles::CombineMethod& method,
                                      std::optional<int> rule, std::optional<int> group)
{
   if (!rule || !group)
   {
      return std::nullopt;
   }

   std::string key = at(method.tables, at(method.rules, *rule).table).key;
   std::vector<std::string> names = combine_rules::key_values(project, key);
   return *group < count_of(names) ? at(names, *group) : message(*group);
}

std::string input_text(const json::Object& record, int64_t quantity)
{
   if (combine_values::is_item(record))
   {
      return message(std::max<int64_t>(quantity, 1), " ", json::words(record.get(combine_values::kItem)));
   }

   return message(json::words(record.get("species")), " Lv ", json::words(record.get("level", 1)));
}

std::string result_text(const std::optional<std::string>& species, const std::optional<std::string>& group)
{
   return species ? *species : "a random member of " + group.value_or("");
}

std::string option_text(const CombineOption& option, const CombineOutcome& outcome)
{
   std::vector<std::string> parts = {message("rule ", option.rule)};
   Chooser chooser = chooser_of(outcome);

   if (option.fee != 0)
   {
      parts.push_back(message("fee ", option.fee));
   }

   if (chooser == Chooser::Draw)
   {
      int64_t all = 0;

      for (const CombineOption& one : outcome.options)
      {
         all += one.weight;
      }

      parts.push_back(message("weight ", option.weight, " of ", all));
   }
   else if (chooser == Chooser::Best)
   {
      parts.push_back(message("weight ", option.weight));
   }

   if (option.by_chance)
   {
      parts.push_back("by chance");
   }

   return message(result_text(option.species, option.group_name), " (", join(parts, ", "), ")");
}

std::string offer_text(const CombineOutcome& outcome)
{
   if (outcome.options.size() <= 1 && outcome.species)
   {
      return {};
   }

   std::vector<std::string> shown =
      mapped(outcome.options, [&](const CombineOption& one) { return option_text(one, outcome); });
   return message("; ", offer_words(chooser_of(outcome)), " of ", outcome.options.size(), ": ", join(shown, ", "));
}

std::string list_text(const PassedList& list)
{
   return message(
      "; ", list.role, " (", list.chooser, " picks ", list.limit,
      "): ", names_joined(list.entries, [](const PassedEntry& one) { return message(one.name, " ", one.amount); }));
}

} // namespace

CombineOutcome preview(const BattleProject& project, const std::string& name,
                       const std::vector<json::Object>& records, const combine_values::State& state)
{
   BattleProject::Compiled compiled = project.compile();

   if (!compiled.battle)
   {
      deny("the battle data does not compile: ", compiled.problem.value_or(""));
   }

   try
   {
      const battles::BattleInfo& battle = *compiled.battle;
      const battles::CombineMethod& method = *combine_values::method_of(battle, name).second;
      CombineOutcome outcome = CombinePreview::of(battle, name, records, state);

      if (outcome.species)
      {
         CombinePassing passing(battle, method, index_of(battle.species_names(), *outcome.species), records);
         outcome.moves = passing.moves();
         outcome.lists = passing.lists(state);
      }

      outcome.group_name = group_name(project, method, outcome.rule, outcome.group);

      for (CombineOption& one : outcome.options)
      {
         one.group_name = group_name(project, method, one.rule, one.group);
      }

      return outcome;
   }
   catch (const ManifestError& problem)
   {
      deny(problem.what());
   }
}

std::string text_of(const CombineOutcome& outcome, const std::vector<json::Object>& records)
{
   std::vector<std::string> inputs;

   for (size_t i = 0; i < records.size(); i++)
   {
      inputs.push_back(input_text(records[i], i < outcome.quantities.size() ? outcome.quantities[i] : 0));
   }

   std::string head = join(inputs, " + ");

   if (outcome.status != CombineOutcome::kOk)
   {
      return message(head, " -> refused: ", outcome.status,
                     outcome.slot ? message(" (slot ", *outcome.slot, ")") : std::string());
   }

   bool offers = chooser_of(outcome) != Chooser::First;
   std::string result = offers ? "not known yet" : "only by chance";
   std::string unsure;

   if (outcome.species || outcome.rule)
   {
      result = result_text(outcome.species, outcome.group_name);
   }

   if (offers)
   {
      unsure = offer_text(outcome);
   }
   else if (!outcome.chances.empty())
   {
      unsure = message("; by chance rule ", names_joined(outcome.chances, [](int one) { return message(one); }),
                       " instead");
   }

   std::string lists;

   for (const PassedList& one : outcome.lists)
   {
      lists += one.entries.empty() ? std::string() : list_text(one);
   }

   return message(head, " -> ", result, " (level ", outcome.level,
                  outcome.rule ? message(", rule ", *outcome.rule) : std::string(), ", odds ", outcome.odds,
                  outcome.fee != 0 ? message(", fee ", outcome.fee) : std::string(), ")",
                  outcome.moves.empty() ? std::string() : "; moves " + join(outcome.moves, ", "), lists, unsure);
}

combine_values::State read_state(const std::string& text)
{
   combine_values::State state;

   for (const std::string& part : split(text, ','))
   {
      std::string pair = trimmed(part);

      if (pair.empty())
      {
         continue;
      }

      size_t at = pair.find('=');
      std::string name = trimmed(pair.substr(0, at));
      std::string value = at == std::string::npos ? std::string() : trimmed(pair.substr(at + 1));

      if (name.empty() || value.empty())
      {
         deny(json::repr(pair), ": NAME=VALUE");
      }

      std::optional<int64_t> number = whole_number(value, kDecimal);

      if (!name.starts_with(kFlagPrefix) && !name.starts_with(kVariablePrefix))
      {
         state.context.set(name, number ? json::Value(*number) : json::Value(value));
         continue;
      }

      if (!number)
      {
         deny(name, ": a number");
      }

      state.game[name] = *number;
   }

   return state;
}

} // namespace jasper::battle_edits::combine_texts
