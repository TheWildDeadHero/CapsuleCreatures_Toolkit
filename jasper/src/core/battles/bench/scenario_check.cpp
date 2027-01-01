/// @file
/// See scenario_check.h.
#include "battles/bench/scenario_check.h"

#include <algorithm>

#include "battles/bench/scenario_files.h"
#include "battles/bench/scenario_shape.h"
#include "battles/bench/scenario_words.h"
#include "battles/logic/logic_names.h"
#include "battles/structure/passive_slots.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"

namespace jasper::battle_edits::scenario_check
{

namespace
{

using namespace scenario_words;
using battles::BattleInfo;
using battles::quote;

constexpr const char* kResources = "resources";
constexpr const char* kVolatiles = "volatiles";
constexpr const char* kStages = "stages";
constexpr const char* kProfiles = "ai_profiles";
constexpr const char* kCounters = "counters";
constexpr const char* kBag = "bag";
constexpr const char* kItems = "items";
constexpr const char* kStatus = "status";
constexpr const char* kMemberSlot = "passive_slot";

/// Checks a scenario against the compiled battle, as the bench does it.
class NameCheck
{
public:
   explicit NameCheck(const BattleInfo& battle) : battle_(battle)
   {
   }

   std::vector<std::string> check(const json::Object& scenario)
   {
      std::vector<const json::Object*> parties = scenario.objects(kParties);
      std::vector<std::string> items = battle_.names[kItems];

      for (size_t i = 0; i < parties.size(); i++)
      {
         const json::Object* bag = parties[i]->child(kBag);
         std::string where = message(kParties, "[", i, "].");

         for (const std::string& name : without(bag != nullptr ? bag->keys() : std::vector<std::string>(), items))
         {
            problems_.push_back(message(where, kBag, ".", name, ": unknown item ", quote(name)));
         }

         std::vector<const json::Object*> members = parties[i]->objects(kMembers);

         for (size_t m = 0; m < members.size(); m++)
         {
            check_resources(message(where, kMembers, "[", m, "]"), *members[m], true);
         }
      }

      std::vector<const json::Object*> pokes = scenario.objects(kPokes);

      for (size_t i = 0; i < pokes.size(); i++)
      {
         check_poke(message(kPokes, "[", i, "]"), *pokes[i]);
      }

      return std::move(problems_);
   }

private:
   void check_poke(const std::string& where, const json::Object& poke)
   {
      check_resources(where, poke, false);

      for (const auto& [key, list] : {std::pair{kStatus, "statuses"}, std::pair{kItem, kItems}})
      {
         const std::string* name = poke.text(key);

         if (name != nullptr && !contains(battle_.names[list], *name))
         {
            problems_.push_back(message(where, ".", key, ": unknown ", key, " ", quote(*name)));
         }
      }

      std::vector<std::string> volatiles = battle_.names[kVolatiles];
      std::vector<std::string> given = poke.texts(kVolatiles);

      for (size_t i = 0; i < given.size(); i++)
      {
         if (!contains(volatiles, given[i]))
         {
            problems_.push_back(message(where, ".", kVolatiles, "[", i, "]: unknown volatile ", quote(given[i])));
         }
      }

      if (const json::Object* counters = poke.child(kCounters))
      {
         for (const std::string& name : counters->keys())
         {
            int found = index_of(volatiles, name);

            if (found < 0)
            {
               problems_.push_back(message(where, ".", kCounters, ".", name, ": unknown volatile ", quote(name)));
            }
            else if (at(battle_.volatiles, found).counter == battles::kNone8)
            {
               problems_.push_back(message(where, ".", kCounters, ".", name, ": the volatile ", name,
                                           " has no counter"));
            }
         }
      }

      if (const json::Object* stages = poke.child(kStages))
      {
         check_stages(message(where, ".", kStages, "."), *stages);
      }
   }

   void check_stages(const std::string& where, const json::Object& given)
   {
      std::vector<std::string> names = mapped(battle_.stages, &battles::StageInfo::name);

      for (const auto& [name, value] : given)
      {
         int found = index_of(names, name);

         if (found < 0)
         {
            problems_.push_back(message(where, name, ": unknown stage ", quote(name), " (", battles::listed(names),
                                        ")"));
            continue;
         }

         const Bounds& range = at(battle_.stages, found).scale.range;

         if (value.integer() != nullptr && (*value.integer() < range.low || *value.integer() > range.high))
         {
            problems_.push_back(message(where, name, ": ", range.low, " to ", range.high, " (the stage's range)"));
         }
      }
   }

   /// @param is_record  whether the values are a member's own, which last between battles
   void check_resources(const std::string& where, const json::Object& from, bool is_record)
   {
      const json::Object* given = from.child(kResources);

      if (given == nullptr)
      {
         return;
      }

      std::vector<std::string> names = mapped(battle_.resources, &battles::ResourceInfo::name);

      for (const auto& [name, value] : *given)
      {
         std::string place = message(where, ".", kResources, ".", name);
         int found = index_of(names, name);

         if (found < 0)
         {
            problems_.push_back(message(place, ": unknown resource ", quote(name), " (", battles::listed(names),
                                        ")"));
            continue;
         }

         const battles::ResourceInfo& resource = at(battle_.resources, found);
         const json::Array* slots = value.array();

         if (resource.of_moves != (slots != nullptr))
         {
            problems_.push_back(message(place, ": ",
                                        resource.of_moves ? "a list, one value per move slot" : "a number"));
         }
         else if (slots != nullptr && std::ranges::any_of(*slots, [](const json::Value& one)
         {
            return one.integer() != nullptr && *one.integer() > battles::kU8Max;
         }))
         {
            problems_.push_back(message(place, ": 0 to ", battles::kU8Max, " (a move pool is 8 bits)"));
         }

         if (is_record && !resource.persist_name)
         {
            problems_.push_back(place +
                                ": refilled every battle (no persist role); poke it with pokes[].resources");
         }
      }
   }

   const BattleInfo& battle_;
   std::vector<std::string> problems_;
};

/// Adds the names that the open data doesn't have, where nothing else was said about the place.
void add_unknown_names(std::vector<std::string>& found, const json::Object& scenario, const BattleProject& project)
{
   static const std::vector<std::string> kOfStructure = {kResources, kVolatiles, kStages, kProfiles};
   NameLists lists = logic_names::lists(project);

   for (const ScenarioName& one : scenario_files::names_in(scenario))
   {
      std::vector<std::string> known;

      if (!contains(kOfStructure, one.list))
      {
         known = project.names(one.list);
      }
      else if (lists.contains(one.list))
      {
         known = lists.at(one.list);
      }

      bool is_told = std::ranges::any_of(found, [&](const std::string& problem)
      {
         return problem == one.where || problem.starts_with(one.where + ".") || problem.starts_with(one.where + ":");
      });

      if (!contains(known, one.name) && !is_told)
      {
         int list = place_of_first(scenario_files::lists(), [&](const auto& pair) { return pair.first == one.list; });
         found.push_back(message(one.where, ": unknown ", at(scenario_files::lists(), list).second, " ",
                                 quote(one.name)));
      }
   }
}

void add_slot_problems(std::vector<std::string>& found, const json::Object& scenario, const BattleProject& project)
{
   std::vector<std::string> names = passive_slots::names(project);
   int top = count_of(names) - 1;
   const json::Array* parties = scenario.array(kParties);

   for (size_t i = 0; parties != nullptr && i < parties->size(); i++)
   {
      const json::Object* party = (*parties)[i].object();
      const json::Array* members = party != nullptr ? party->array(kMembers) : nullptr;

      for (size_t m = 0; members != nullptr && m < members->size(); m++)
      {
         const json::Object* member = (*members)[m].object();
         const int64_t* slot = member != nullptr ? member->get(kMemberSlot).integer() : nullptr;

         if (slot != nullptr && (*slot < 0 || *slot > top))
         {
            found.push_back(message(kParties, "[", i, "].", kMembers, "[", m, "].", kMemberSlot, ": 0 to ", top,
                                    " (the passive slots ", join(names, ", "), ")"));
         }
      }
   }
}

} // namespace

std::vector<std::string> problems(const json::Object& scenario, const BattleProject* project)
{
   std::vector<std::string> found = ScenarioShape::problems(scenario);

   if (!found.empty() || project == nullptr)
   {
      return found;
   }

   if (std::shared_ptr<const BattleInfo> battle = project->compile().battle)
   {
      found = NameCheck(*battle).check(scenario);
   }

   add_unknown_names(found, scenario, *project);
   add_slot_problems(found, scenario, *project);
   return found;
}

} // namespace jasper::battle_edits::scenario_check
