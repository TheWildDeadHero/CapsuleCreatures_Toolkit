/// @file
/// See logic_catalog.h.
#include "battles/logic/logic_catalog.h"

#include <algorithm>
#include <map>

#include "battles/entry_tools.h"
#include "battles/logic/logic_names.h"
#include "battles/logic/logic_owners.h"
#include "battles/pipelines.h"
#include "collections.h"
#include "compilers/battles/logic_sources.h"
#include "compilers/effects/effect_actions.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"

namespace jasper::battle_edits
{

namespace
{

constexpr const char* kMore = "...";
constexpr const char* kOdds = "odds";

/// The operands of odds() that are creatures, and the place of the first.
constexpr int kFirstCreature = 2;

const std::vector<std::string>& odds_creatures()
{
   static const std::vector<std::string> kCreatures = {"user", "target"};
   return kCreatures;
}

/// How a function is shown.
struct FunctionText
{
   std::vector<std::string> operands;   ///< kMore for any number of further ones.
   std::string text;
};

const std::map<std::string, FunctionText>& function_texts()
{
   static const std::map<std::string, FunctionText> kTexts = {
      {"min", {{"a", "b"}, "the smaller of a and b"}},
      {"max", {{"a", "b"}, "the larger of a and b"}},
      {"clamp", {{"v", "lo", "hi"}, "v kept within [lo, hi]"}},
      {"abs", {{"v"}, "v without its sign"}},
      {"pick", {{"i", "a", "b", kMore}, "the i-th of the values after it (from 0)"}},
      {"scale", {{"v", "q8"}, "v times q8 / 256"}},
      {"chance", {{"n", "m"}, "true n times in m (draws a random number unless certain)"}},
      {"between", {{"lo", "hi"}, "a random number from lo to hi"}},
      {"rand", {{"n"}, "a random number from 0 to n - 1"}},
      {"is_foe", {{"a", "b"}, "whether battler b is a foe of battler a"}},
      {"is_ally", {{"a", "b"}, "whether battler b is an ally of battler a"}},
      {kOdds, {{"n", "m", "by", "on"}, "true n times in m as the ruleset's effect_odds pipeline scales them, by "
                                       "battler `by` on battler `on` (default user on target; the pipeline reads the "
                                       "odds stat of both); without the pipeline: the plain odds, as chance()"}},
   };
   return kTexts;
}

FunctionChoice function_choice(const std::string& name, const effects::Arity& arity)
{
   const auto& [operands, text] = function_texts().at(name);
   std::vector<std::string> needed;
   std::vector<std::string> optional;

   for (const std::string& operand : operands)
   {
      bool is_needed = operand != kMore && static_cast<int>(needed.size()) < arity.least;
      (is_needed ? needed : optional).push_back(operand);
   }

   std::string rest = optional.empty() ? std::string() : "[, " + join(optional, ", ") + "]";
   return {.name = name, .least = arity.least, .most = arity.most,
           .signature = name + "(" + join(needed, ", ") + rest + ")", .text = text};
}

/// The kinds of owners of a battle that can have a hook, sorted.
std::vector<std::string> owners_of(const effects::HookSpec& hook)
{
   std::vector<std::string> owners;

   for (const std::string& kind : logic_owners::kinds())
   {
      bool runs = kind != effects::hooks::kGlobal ||
                  contains(battles::LogicSources::global_hooks(), hook.name);

      if (runs && contains(hook.owners, kind))
      {
         owners.push_back(kind);
      }
   }

   std::ranges::sort(owners);
   return owners;
}

} // namespace

bool HookChoice::is_phase() const
{
   return contains(effects::hooks::move_phases(), hook->name);
}

bool HookChoice::can_repeat() const
{
   return contains(effects::hooks::per_foe_hooks(), hook->name);
}

std::string HookChoice::text() const
{
   std::vector<std::string> results = hook->results;
   std::ranges::sort(results);
   std::string value = hook->value ? message(hook->value->low, "..", hook->value->high)
                                   : message(logic_catalog::kNoValue, " (no modify)");
   std::vector<std::string> lines = {
      hook->binds,
      "value: " + value,
      "verdicts: " + logic_catalog::listed(results),
      "engine draws: " + (hook->draws.empty() ? std::string("none") : hook->draws),
      std::string("may yield / ask: ") + (yields ? "yes" : "no"),
   };

   if (can_repeat())
   {
      lines.emplace_back("per_foe: runs once per foe");
   }

   lines.push_back("held by: " + join(owners, ", "));
   return join(lines, "\n");
}

std::string PointChoice::text() const
{
   std::string ends = range.size() > 1 ? json::words(range[0]) + ".." + json::words(range[1])
                                       : std::string(logic_catalog::kNoValue);
   return message("point ", number, ": modifies the ruleset value, pure code\nholder: ", holder, "\nsources: ",
                  logic_catalog::listed(sources), "\nrange: ", ends, "\ndraws: none (pure)\nmay yield / ask: no");
}

namespace logic_catalog
{

const std::vector<FunctionChoice>& functions()
{
   static const std::vector<FunctionChoice> kFunctions = []
   {
      std::vector<FunctionChoice> made;

      for (const auto& [name, arity] : effects::functions())
      {
         made.push_back(function_choice(name, arity));
      }

      std::ranges::sort(made, {}, &FunctionChoice::name);
      return made;
   }();
   return kFunctions;
}

const std::vector<ReadSubject>& subjects()
{
   static const std::vector<ReadSubject> kSubjects = []
   {
      std::vector<ReadSubject> made;

      for (const std::string& battler : effects::battlers())
      {
         made.push_back({battler, &effects::battler_refs()});
      }

      made.push_back({"move", &effects::move_refs()});
      made.push_back({"field", &effects::field_refs()});
      made.push_back({"side(holder)", &effects::side_refs()});
      made.push_back({"side(other)", &effects::side_refs()});
      made.push_back({"(global)", &effects::global_refs()});
      return made;
   }();
   return kSubjects;
}

std::vector<HookChoice> hooks(const std::optional<std::string>& kind)
{
   std::vector<HookChoice> found;

   for (const effects::HookSpec& hook : effects::hooks::all())
   {
      std::vector<std::string> owners = owners_of(hook);

      if (!owners.empty() && (!kind || contains(owners, *kind)))
      {
         found.push_back({.hook = &hook, .owners = std::move(owners),
                          .yields = contains(effects::hooks::yield_phases(), hook.name)});
      }
   }

   return found;
}

std::vector<PointChoice> points(const BattleProject& project)
{
   std::vector<PointChoice> found;

   for (const std::string& name : pipelines::point_names(project.ruleset()))
   {
      const json::Object& point = pipelines::point(project.ruleset(), name);
      const json::Array* range = point.array(pipelines::kRange);
      found.push_back({.name = name,
                       .number = static_cast<int>(found.size()),
                       .holder = point.text_or(pipelines::kHolder, odds_creatures()[0]),
                       .sources = point.texts(pipelines::kSources),
                       .range = range != nullptr ? *range : json::Array()});
   }

   return found;
}

std::string call(const std::string& name, int count)
{
   auto function = std::ranges::find(functions(), name, &FunctionChoice::name);

   if (function == functions().end())
   {
      deny("unknown function ", json::repr(name), " (functions: ",
           join(mapped(functions(), [](const FunctionChoice& one) { return one.name; }), ", "), ")");
   }

   std::vector<std::string> values(static_cast<size_t>(std::clamp(count, function->least, function->most)), "1");

   if (name == kOdds)
   {
      values[1] = "2";

      for (size_t i = kFirstCreature; i < values.size(); i++)
      {
         values[i] = odds_creatures()[(i - kFirstCreature) % odds_creatures().size()];
      }
   }

   return name + "(" + join(values, ", ") + ")";
}

std::vector<std::string> words(const BattleProject& project)
{
   std::set<std::string> found = context_words();
   found.insert({"and", "or", "not", "true", "false"});

   for (const auto& [name, arity] : effects::functions())
   {
      found.insert(name);
   }

   for (const ReadSubject& subject : subjects())
   {
      if (subject.name.find('(') == std::string::npos)
      {
         for (const auto& [field, spec] : *subject.fields)
         {
            found.insert(subject.name + "." + field);
         }
      }
   }

   for (const auto& [key, list] : logic_names::lists(project))
   {
      for (const std::string& name : list)
      {
         if (is_plain_identifier(name))
         {
            found.insert(name);
         }
      }
   }

   return {found.begin(), found.end()};
}

const std::set<std::string>& context_words()
{
   static const std::set<std::string> kWords = []
   {
      std::set<std::string> found(effects::battlers().begin(), effects::battlers().end());

      for (const auto& [name, spec] : effects::global_refs())
      {
         found.insert(name);
      }

      found.insert({"field", "side", effects::kNone});
      return found;
   }();
   return kWords;
}

const std::set<std::string>& mode_words()
{
   static const std::set<std::string> kWords = []
   {
      std::set<std::string> found(effects::battler_sets().begin(), effects::battler_sets().end());
      found.insert(effects::ask_kinds().begin(), effects::ask_kinds().end());

      for (const auto& [name, action] : effects::actions())
      {
         for (const effects::ActionPart& part : action.parts)
         {
            found.insert(part.choices.begin(), part.choices.end());
         }
      }

      found.insert({effects::hooks::kPerFoe, "true", "false", "announce", "at", "about", "value", "heal"});
      return found;
   }();
   return kWords;
}

std::vector<std::string> arguments(const NameLists& names, const std::string& argument)
{
   auto list_of = [&](const std::string& key)
   {
      const std::vector<std::string>* list = names.find(key);
      return list != nullptr ? *list : std::vector<std::string>();
   };

   if (argument == "index")
   {
      return {"0", "1"};
   }

   if (argument != "has")
   {
      return list_of(argument);
   }

   std::vector<std::string> found;

   for (const auto& [kind, list] : effects::has_lists())
   {
      append(found, list_of(list));
   }

   return distinct(found);
}

std::string listed(const std::vector<std::string>& names)
{
   return names.empty() ? std::string(kNoValue) : join(names, ", ");
}

} // namespace logic_catalog

} // namespace jasper::battle_edits
