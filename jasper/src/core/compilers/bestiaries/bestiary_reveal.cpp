/// @file
/// See bestiary_reveal.h.
#include "compilers/bestiaries/bestiary_reveal.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "json/json_text.h"
#include "ordered_map.h"

namespace jasper::bestiaries
{

namespace
{

constexpr size_t kMaxConditions = 255;
constexpr int kMaxLevel = 255;
constexpr const char* kResearchKey = "research";

/// The numbers of what rules may show.
using Subjects = OrderedMap<int>;

bool holds(const RevealTest& test, const EntryProgress& progress)
{
   if (test.kind == kSeen)
   {
      return progress.is_seen || progress.is_caught;
   }

   if (test.kind == kCaught)
   {
      return progress.is_caught;
   }

   return (test.kind == kResearchLevel ? progress.research_level : count_in(progress.counters, test.parameter)) >=
          test.least;
}

RevealTest research_test(const json::Value& value, const std::vector<Function>& functions, const std::string& where)
{
   const json::Object& condition = check_keys(value, kResearchLevel, where);
   const Function* research = function_of(functions, kResearch);

   if (research == nullptr)
   {
      refuse(where,
             ": research_level asks the research function's level, but the manifest declares no research function");
   }

   json::Value named = condition.get(kResearchKey, research->name);

   if (!named.is(research->name))
   {
      refuse(where, ": research names the research function (", json::repr(research->name), "), got ",
             json::repr(named));
   }

   return {kResearchLevel, 0, integer(condition.get(kResearchLevel), 0, kMaxLevel, where + " research_level")};
}

RevealTest read_test(const json::Value& value, const std::vector<Function>& functions,
                     const std::vector<Parameter>& parameters, const std::string& where)
{
   if (value.text() != nullptr && contains(condition_words(), *value.text()))
   {
      return {*value.text()};
   }

   if (value.object() == nullptr)
   {
      refuse(where, ": \"seen\", \"caught\", {\"param\": counter, \"at_least\": N} or {\"research_level\": N}, got ",
             json::repr(value));
   }

   if (value.object()->contains(kResearchLevel))
   {
      return research_test(value, functions, where);
   }

   const json::Object& condition = check_keys(value, kAtLeast, where);
   int counter = counter_number(parameters, condition.get(kParam));

   if (counter < 0)
   {
      refuse(where, ": param names a save number parameter (a counter: ", listed(counter_names(parameters)),
             "), got ", json::repr(condition.get(kParam)));
   }

   return {kAtLeast, counter, integer(condition.get(kAtLeast), INT32_MIN, INT32_MAX, where + " at_least")};
}

RevealRule read_rule(const json::Value& value, const Subjects& subjects, const std::vector<Function>& functions,
                     const std::vector<Parameter>& parameters, const std::string& where)
{
   const json::Object& rule = check_keys(value, "reveal_rule", where);
   const json::Array* names = rule.array(kParams);

   if (names == nullptr || names->empty() || !are_unique_texts(*names))
   {
      refuse(where, ": params lists the parameters and functions it shows, each once");
   }

   RevealRule made;

   for (const std::string& name : names->texts())
   {
      const int* subject = subjects.find(name);

      if (subject == nullptr)
      {
         refuse(where, ": unknown parameter or function ", json::repr(name), " (", listed(subjects.names()), ")");
      }

      made.subjects.push_back(*subject);
   }

   const json::Value& when = rule.get(kWhen);

   if (when.is_null())
   {
      refuse(where, ": needs a when: \"seen\", \"caught\", {\"param\": counter, \"at_least\": N} or a list of them "
                    "(all must hold)");
   }

   json::Array conditions = when.array() != nullptr ? *when.array() : json::Array{when};

   if (conditions.empty() || conditions.size() > kMaxConditions)
   {
      refuse(where, ": when lists 1 to ", kMaxConditions, " conditions");
   }

   for (size_t i = 0; i < conditions.size(); i++)
   {
      made.tests.push_back(read_test(conditions[i], functions, parameters, message(where, " when[", i, "]")));
   }

   return made;
}

} // namespace

bool Reveal::shows(int subject, const EntryProgress& progress) const
{
   bool is_named = false;

   for (const RevealRule& rule : rules)
   {
      if (std::ranges::find(rule.subjects, subject) == rule.subjects.end())
      {
         continue;
      }

      if (std::ranges::all_of(rule.tests, [&](const RevealTest& test) { return holds(test, progress); }))
      {
         return true;
      }

      is_named = true;
   }

   return !is_named;
}

Reveal Reveal::read(const Function& function, const std::vector<Function>& functions,
                    const std::vector<Parameter>& parameters, const std::string& where)
{
   std::string here = message(where, ": function ", json::repr(function.name), " rules");
   const json::Array* listed = function.source.array(kRules);

   if (listed == nullptr)
   {
      refuse(here, ": a list of {\"params\": [names], \"when\": ...}");
   }

   Subjects subjects;

   for (int i = 0; i < count_of(parameters); i++)
   {
      subjects.set(at(parameters, i).name, i);
   }

   for (int i = 0; i < count_of(functions); i++)
   {
      if (at(functions, i).kind != kReveal)
      {
         subjects.set(at(functions, i).name, kFunctionSubject + i);
      }
   }

   Reveal made = {.name = function.name, .rules = {}};
   size_t shown = 0;
   size_t tested = 0;

   for (size_t i = 0; i < listed->size(); i++)
   {
      made.rules.push_back(read_rule((*listed)[i], subjects, functions, parameters, message(here, "[", i, "]")));
      shown += made.rules.back().subjects.size();
      tested += made.rules.back().subjects.size() * made.rules.back().tests.size();
   }

   if (shown > kMaxRecords || tested > kMaxRecords)
   {
      refuse(here, ": too many rules (at most ", kMaxRecords, " rule records and conditions)");
   }

   return made;
}

} // namespace jasper::bestiaries
