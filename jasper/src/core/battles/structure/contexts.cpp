/// @file
/// See contexts.h.
#include "battles/structure/contexts.h"

#include <algorithm>

#include "battles/logic/logic_references.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "collections.h"
#include "compilers/battles/battle_context.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::contexts
{

namespace
{

using namespace battles::battle_context;

constexpr const char* kTransformation = "transformation";
constexpr const char* kTimeOfDay = "time_of_day";
constexpr const char* kValues = "values";
constexpr size_t kShown = 5;

using WorldNames = std::vector<std::pair<std::string, std::vector<std::string>>>;

void check_list(const std::string& key)
{
   if (std::ranges::none_of(lists(), [&](const auto& list) { return list.first == key; }))
   {
      deny("no battle context list ", json::repr(key), " (lists: ",
           names_joined(lists(), [](const auto& list) { return list.first; }), ")");
   }
}

const json::Object& given_in(const BattleProject& project)
{
   static const json::Object kNothing;
   const json::Object* found = project.data_of(kKey).child(kKey);
   return found != nullptr ? *found : kNothing;
}

std::vector<std::string> shown_entries(const json::Array& list)
{
   return mapped(list, battles::shown);
}

/// The times of day a transformation can ask the clock for.
std::vector<std::string> clock_periods(const BattleProject& project)
{
   const json::Object* section = project.data_of(kTransformation).child(kTransformation);

   if (section != nullptr)
   {
      for (const json::Object* one : section->objects("context_values"))
      {
         if (one->get(kName).is(kTimeOfDay) && one->array(kValues) != nullptr)
         {
            return shown_entries(*one->array(kValues));
         }
      }
   }

   return {};
}

std::vector<std::string> follow(const BattleProject& project, const std::string& key, const std::string& old,
                                const NewName& name, const std::string& label)
{
   std::vector<std::string> found = logic_references::follow(project, {key}, old, name, label);

   if (project.plugins())
   {
      append(found, project.plugins()(key, old, name, label));
   }

   return found;
}

WorldNames of_world(const json::Object& world)
{
   std::vector<std::string> methods;

   for (const json::Object* one : world.objects(kEncounterMethods))
   {
      if (one->contains(kName))
      {
         methods.push_back(battles::shown(one->get(kName)));
      }
   }

   return {{kEncounterMethods, methods}, {kMapKinds, world.texts(kMapKinds)}};
}

} // namespace

const std::vector<std::pair<std::string, std::string>>& reads()
{
   static const std::vector<std::pair<std::string, std::string>> kReads = {
      {kEncounterMethods, "field.encounter_method"}, {kMapKinds, "field.map_kind"},
      {kBattleKinds, "field.battle_kind"}, {kTimesOfDay, "field.time_of_day"},
   };
   return kReads;
}

std::vector<std::string> names(const BattleProject& project, const std::string& key)
{
   check_list(key);
   const json::Object& given = given_in(project);

   if (key == kTimesOfDay && !given.contains(key))
   {
      return clock_periods(project);
   }

   const json::Array* list = given.array(key);
   return list != nullptr ? shown_entries(*list) : std::vector<std::string>();
}

bool is_given(const BattleProject& project, const std::string& key)
{
   check_list(key);
   return given_in(project).contains(key);
}

std::vector<std::string> uses(const BattleProject& project, const std::string& key, const std::string& name)
{
   check_list(key);
   return follow(project, key, name, std::nullopt, "");
}

std::vector<std::string> set_names(const BattleProject& project, const std::string& key,
                                   const std::optional<std::vector<std::string>>& values)
{
   std::vector<std::string> before = names(project, key);
   std::vector<std::string> after = values ? *values : key == kTimesOfDay ? clock_periods(project)
                                                                          : std::vector<std::string>();
   std::optional<std::pair<std::string, std::string>> pair = renamed(before, after);

   for (const std::string& removed : without(before, after))
   {
      if (pair && pair->first == removed)
      {
         continue;
      }

      if (std::vector<std::string> found = logic_references::per_owner(uses(project, key, removed)); !found.empty())
      {
         found.resize(std::min(found.size(), kShown));
         deny(key, " ", json::repr(removed), " is still used by: ", join(found, ", "),
              " (rename it in its place instead, or change what uses it first)");
      }
   }

   std::vector<std::string> followed;
   guarded(project, [&]
   {
      if (pair)
      {
         followed = follow(project, key, pair->first, pair->second, message("Rename ", key, " ", pair->first));
      }

      json::Object section = given_in(project);
      put(section, key, values ? json::Value(json::Array::of(*values)) : json::Value());
      put(project.live(kKey), kKey, section.empty() ? json::Value() : json::Value(std::move(section)));
   });
   return followed;
}

std::vector<std::string> rename(const BattleProject& project, const std::string& key, const std::string& old,
                                const std::string& name)
{
   std::vector<std::string> now = names(project, key);
   std::string given = trimmed(name);

   if (!contains(now, old))
   {
      deny(key, " has no ", json::repr(old), " (names: ", or_none(now), ")");
   }

   if (given.empty())
   {
      deny("names can't be empty");
   }

   if (given == old)
   {
      return {};
   }

   if (contains(now, given))
   {
      deny(key, " already has ", json::repr(given));
   }

   return set_names(project, key, mapped(now, [&](const std::string& one) { return one == old ? given : one; }));
}

std::vector<std::string> take_from(const BattleProject& project, const json::Object& world)
{
   std::vector<std::string> changed;

   for (const auto& [key, wanted] : of_world(world))
   {
      json::Value given = wanted.empty() ? json::Value() : json::Value(json::Array::of(wanted));

      if (!(given == given_in(project).get(key)))
      {
         set_names(project, key, wanted.empty() ? std::nullopt : std::optional(wanted));
         changed.push_back(key);
      }
   }

   return changed;
}

std::vector<std::string> differences(const BattleProject& project, const json::Object& world)
{
   std::vector<std::string> found;

   for (const auto& [key, wanted] : of_world(world))
   {
      std::vector<std::string> have = names(project, key);

      if (!have.empty() && have != wanted)
      {
         found.push_back(message(key, ": ", join(have, ", "), " (the world's: ", or_none(wanted), ")"));
      }
   }

   return found;
}

std::optional<std::pair<std::string, std::string>> renamed(const std::vector<std::string>& before,
                                                           const std::vector<std::string>& after)
{
   std::optional<std::pair<std::string, std::string>> changed;

   if (before.size() != after.size())
   {
      return std::nullopt;
   }

   for (size_t i = 0; i < before.size(); i++)
   {
      if (before[i] != after[i])
      {
         if (changed)
         {
            return std::nullopt;
         }

         changed = {before[i], after[i]};
      }
   }

   bool is_rename = changed && !contains(after, changed->first) && !contains(before, changed->second);
   return is_rename ? changed : std::nullopt;
}

} // namespace jasper::battle_edits::contexts
