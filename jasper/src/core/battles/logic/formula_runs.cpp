/// @file
/// See formula_runs.h.
#include "battles/logic/formula_runs.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/structure/formulas.h"
#include "compilers/manifests.h"
#include "compilers/rulesets/ruleset_compiler.h"
#include "json/json_text.h"
#include "text.h"

namespace jasper::battle_edits::formula_runs
{

namespace
{

Ruleset compiled(const BattleProject& project)
{
   const Document& ruleset = project.ruleset();
   return ruleset_compiler::load(manifests::strip(ruleset.data()), ruleset.path().filename().string());
}

} // namespace

Report report(const BattleProject& project)
{
   try
   {
      Ruleset rules = compiled(project);
      Report found;

      for (const OrderedMap<Formula>* table : {&rules.formulas, &rules.stat_formulas})
      {
         for (const auto& [name, formula] : *table)
         {
            found.formulas.push_back(formula);
         }
      }

      return found;
   }
   catch (const ManifestError& error)
   {
      return {.problem = error.what()};
   }
}

std::optional<std::string> named_in(const std::optional<std::string>& problem, std::vector<std::string> names)
{
   if (!problem)
   {
      return std::nullopt;
   }

   // The longest first, as a name may begin with another one.
   std::ranges::stable_sort(names, [](const std::string& a, const std::string& b) { return a.size() > b.size(); });

   auto found = std::ranges::find_if(names, [&](const std::string& name)
   {
      return problem->find(": " + name + ":") != std::string::npos ||
             problem->find("formulas." + name) != std::string::npos;
   });

   return found != names.end() ? std::optional(*found) : std::nullopt;
}

std::vector<std::pair<std::string, std::optional<Bounds>>> inputs_of(const BattleProject& project,
                                                                     const std::string& name)
{
   const json::Object* ranges = project.ruleset().data().child("inputs");
   std::vector<std::pair<std::string, std::optional<Bounds>>> found;

   for (const std::string& input : formulas::inputs_of(project, name))
   {
      auto pair = ranges != nullptr ? pair_of(ranges->get(input)) : std::nullopt;
      found.emplace_back(input, pair ? std::optional(Bounds{pair->first, pair->second}) : std::nullopt);
   }

   return found;
}

int64_t run(const BattleProject& project, const std::string& name, const Values& values)
{
   try
   {
      Ruleset rules = compiled(project);
      const Formula* formula = rules.formulas.find(name);
      formula = formula != nullptr ? formula : rules.stat_formulas.find(name);

      if (formula == nullptr)
      {
         deny("unknown formula ", json::repr(name));
      }

      std::vector<std::string> missing;

      for (const std::string& input : formula->inputs)
      {
         if (!values.contains(input))
         {
            missing.push_back(input);
         }
      }

      if (!missing.empty())
      {
         deny(name, " needs ", join(missing, ", "));
      }

      return formula->run(values);
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }
}

} // namespace jasper::battle_edits::formula_runs
