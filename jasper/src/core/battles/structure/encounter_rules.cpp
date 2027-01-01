/// @file
/// See encounter_rules.h.
#include "battles/structure/encounter_rules.h"

#include <algorithm>

#include "battles/logic/logic_owners.h"
#include "battles/pipelines.h"
#include "battles/previews/growth_values.h"
#include "battles/structure/field_actions.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/field_compiler.h"
#include "compilers/effects/effect_hooks.h"
#include "text.h"

namespace jasper::battle_edits::encounter_rules
{

namespace
{

constexpr const char* kKey = battles::field_compiler::kLead;
constexpr const char* kGlobal = effects::hooks::kGlobal;

const std::vector<std::string> kPipelines = {"encounter_rate", "encounter_level"};
const std::vector<std::string> kHooks = {effects::hooks::kEncounter, effects::hooks::kEncounterMade};

} // namespace

std::optional<std::string> rule(const BattleProject& project, const std::string& key)
{
   const json::Object* lead = project.data_of(kKey).child(kKey);
   return lead != nullptr ? text_in(*lead, key) : std::nullopt;
}

std::string describe(const BattleProject& project, const std::string& key)
{
   if (std::optional<std::string> text = rule(project, key))
   {
      return message("the first party member for which `", *text, "` holds");
   }

   return key == kWhen ? "the first party member that can battle (hit points above 0)" : "the lead";
}

void set_rule(const BattleProject& project, const std::string& key, const std::string& text)
{
   std::string given = trimmed(text);
   std::optional<std::string> before = project.problem_now();
   json::Object& data = project.live(kKey);

   if (!given.empty())
   {
      data.child_or_new(kKey).set(key, given);
   }
   else
   {
      json::Object* lead = data.edit_child(kKey);

      if (lead != nullptr)
      {
         lead->remove(key);
      }

      if (lead == nullptr || lead->empty())
      {
         data.remove(kKey);
      }
   }

   std::optional<std::string> after = project.problem_now();

   if (after && (!before || after->find(message(": ", kKey)) != std::string::npos))
   {
      throw DocumentError(*after);
   }
}

std::vector<HandlerUse> handlers(const BattleProject& project)
{
   std::vector<HandlerUse> found = step_effects::handlers_at(project, kHooks);
   std::ranges::stable_partition(found, [](const HandlerUse& use) { return use.kind == kGlobal; });
   return found;
}

std::vector<std::pair<std::string, bool>> pipelines_stated(const BattleProject& project)
{
   return mapped(kPipelines, [&](const std::string& name)
   {
      return std::pair(name, !pipelines::is_engine_default(project.ruleset(), name));
   });
}

std::string add_global_rule(BattleProject& project, const std::string& name, const std::string& label)
{
   std::string given = trimmed(name);

   if (given.empty())
   {
      deny("a global rule needs a name");
   }

   if (logic_owners::has(project, kGlobal, given))
   {
      deny("there is already a global rule ", json::repr(given));
   }

   json::Array handlers;
   handlers.add(json::Object{{"on", kHooks[0]}, {"body", json::Array()}});
   return logic_owners::add(project, kGlobal, given, std::nullopt, label, handlers);
}

std::optional<int> lead_preview(const BattleProject& project, const std::string& party, bool is_for_hooks)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compiled();
   std::vector<json::Object> records = field_actions::party_records(project, party);
   int lead = is_for_hooks && battle->field.hook_lead_rule != battles::kNone16 ? battle->field.hook_lead_rule
                                                                              : battle->field.lead_rule;

   if (lead == battles::kNone16)
   {
      return records.empty() ? std::nullopt : std::optional(0);
   }

   int found = place_of_first(records, [&](const json::Object& record)
   {
      growth_values::Moment moment = {battles::field_compiler::kLeadTrigger};
      return growth_values::holds(*battle, lead, growth_values::of(*battle, record, moment));
   });
   return found >= 0 ? std::optional(found) : std::nullopt;
}

} // namespace jasper::battle_edits::encounter_rules
