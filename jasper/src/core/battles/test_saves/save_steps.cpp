/// @file
/// See save_steps.h.
#include "battles/test_saves/save_steps.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/structure/step_effects.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/field_compiler.h"
#include "documents/document.h"

namespace jasper::battle_edits::save_steps
{

namespace
{

constexpr const char* kCounters = "step_counters";

/// The counters as the save lists them.
std::vector<std::pair<std::string, int64_t>> listed(const Document& save)
{
   std::vector<std::pair<std::string, int64_t>> found;

   if (const json::Object* counters = save.data().child(kCounters))
   {
      for (const auto& [name, steps] : *counters)
      {
         if (steps.integer() != nullptr)
         {
            found.emplace_back(name, *steps.integer());
         }
      }
   }

   return found;
}

} // namespace

std::map<std::string, int64_t> of(const Document& save)
{
   std::vector<std::pair<std::string, int64_t>> all = listed(save);
   return {all.begin(), all.end()};
}

std::map<std::string, int64_t> variables(const Document& save)
{
   std::map<std::string, int64_t> found;

   for (const auto& [name, steps] : listed(save))
   {
      found[battles::field_compiler::kStepVariable + name] = steps;
   }

   return found;
}

void set(Document& save, const BattleProject& project, const std::string& name, int64_t steps)
{
   std::vector<StepEffectRow> rows = step_effects::rows(project);
   auto row = std::ranges::find(rows, name, &StepEffectRow::name);

   if (row == rows.end())
   {
      deny("no step effect ", battles::quote(name), " (step effects: ",
           battles::listed(mapped(rows, &StepEffectRow::name)), ")");
   }

   int64_t most = std::max<int64_t>(row->every, 1) - 1;

   if (steps < 0 || steps > most)
   {
      deny(name, " counts 0 to ", most, " steps (got ", steps, ")");
   }

   json::Object& counters = save.edit_data().child_or_new(kCounters);
   put(counters, name, steps == 0 ? json::Value() : json::Value(steps));

   if (counters.empty())
   {
      save.edit_data().remove(kCounters);
   }
}

std::vector<std::string> problems(const Document& save, const BattleProject& project)
{
   std::vector<StepEffectRow> rows = step_effects::rows(project);
   std::vector<std::string> found;

   for (const auto& [name, steps] : listed(save))
   {
      auto row = std::ranges::find(rows, name, &StepEffectRow::name);

      if (row == rows.end())
      {
         found.push_back("step counter of an unknown step effect " + battles::quote(name));
      }
      else if (int64_t most = std::max<int64_t>(row->every, 1) - 1; steps < 0 || steps > most)
      {
         found.push_back(message("step counter ", name, ": ", steps, " (0-", most, ")"));
      }
   }

   return found;
}

} // namespace jasper::battle_edits::save_steps
