/// @file
/// See logic_names.h.
#include "battles/logic/logic_names.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/structure/combination.h"
#include "battles/structure/contexts.h"
#include "battles/structure/record.h"
#include "battles/structure/stages.h"
#include "compilers/battles/battle_context.h"
#include "compilers/battles/battle_messages.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/condition_compiler.h"
#include "compilers/battles/growth_compiler.h"
#include "compilers/battles/method_records.h"
#include "compilers/battles/record_layout.h"
#include "compilers/rulesets/pipeline_contracts.h"
#include "text.h"

namespace jasper::battle_edits::logic_names
{

namespace
{

constexpr const char* kTexts = "texts";
constexpr const char* kTurns = "turns";
constexpr const char* kCounter = "counter";
constexpr const char* kWord = "word";
constexpr const char* kStatuses = "statuses";
constexpr const char* kWeathers = "weathers";
constexpr const char* kVolatiles = "volatiles";
constexpr const char* kSideConditions = "side_conditions";
constexpr const char* kFieldConditions = "field_conditions";
constexpr const char* kMessages = "messages";
constexpr const char* kPoints = "points";
constexpr const char* kCombineSlots = "combine_slots";
constexpr const char* kCombineItems = "combine_items";

/// The lists that are plain lists of named entries.
constexpr const char* kPlain[] = {
   "types", "categories", kStatuses, kWeathers, "moves", "items", "passives", "species", "resources", "stats",
   kVolatiles, kSideConditions, kFieldConditions, "species_fields", "delayed_hits", "ai_profiles",
   "field_effects", "step_effects", "combine_methods",
};

using battles::method_records::SlotRoles;

bool has_counter(const json::Object& entry)
{
   return battles::is_true(entry.get(kCounter)) || entry.array("duration") != nullptr || entry.contains("chain");
}

std::vector<std::string> keys_of(const json::Object* object)
{
   return object != nullptr ? object->keys() : std::vector<std::string>();
}

json::Object child_or_empty(const json::Object& data, std::string_view key)
{
   const json::Object* child = data.child(key);
   return child != nullptr ? *child : json::Object();
}

/// A combination's slots by their roles, and by their method and role.
SlotRoles all_roles(const std::vector<battles::MethodRecord>& methods, bool items)
{
   SlotRoles roles = battles::method_records::slot_roles(methods, items);
   SlotRoles qualified = battles::method_records::qualified_roles(methods, items);
   roles.insert(roles.end(), qualified.begin(), qualified.end());
   return roles;
}

json::Array slots(const SlotRoles& roles)
{
   json::Array made;

   for (const auto& [name, input] : roles)
   {
      made.add(json::Object{{kName, name}, {"input", input ? json::Value(*input) : json::Value()}});
   }

   return made;
}

json::Array role_entries(const BattleProject& project)
{
   json::Array made;
   std::optional<battles::RecordLayout> layout = record::compile(project).layout;

   if (!layout)
   {
      return made;
   }

   for (const auto& [name, id] : layout->ids)
   {
      json::Object role = {{kName, name}, {"id", id}};

      if (layout->find_unstored(name))
      {
         role.set("stored", false);
      }

      made.add(std::move(role));
   }

   return made;
}

/// The texts a condition of a list can have; null when it can have any.
const std::vector<std::string>* known_texts(std::string_view list)
{
   return list == kStatuses ? &battles::condition_compiler::status_texts()
          : list == kWeathers ? &battles::condition_compiler::weather_texts() : nullptr;
}

void add_conditions(json::Object& lists, const json::Object& data)
{
   constexpr int64_t kLongest = UINT8_MAX;
   int next = 0;

   for (const char* key : {kStatuses, kWeathers, kVolatiles, kSideConditions, kFieldConditions})
   {
      const std::vector<std::string>* known = known_texts(key);
      json::Array conditions;

      for (const json::Object* one : data.objects(key))
      {
         if (!has_name(*one))
         {
            continue;
         }

         json::Object texts;

         for (const auto& [slot, value] : child_or_empty(*one, kTexts))
         {
            if (!value.is_null() && (known == nullptr || contains(*known, slot)))
            {
               texts.set(slot, next++);
            }
         }

         json::Object made = {{kName, one->get(kName)}, {kTexts, texts}};

         if (std::string_view(key) == kVolatiles)
         {
            made.set(kCounter, has_counter(*one));
            made.set(kWord, battles::is_true(one->get(kWord)));
         }
         else if (std::string_view(key) != kStatuses)
         {
            made.set(kTurns, std::clamp(one->integer(kTurns, 0), int64_t{0}, kLongest));
         }

         conditions.add(std::move(made));
      }

      lists.set(key, std::move(conditions));
   }
}

} // namespace

NameLists lists(const BattleProject& project)
{
   json::Object data = project.merged();
   NameLists lists;

   for (const char* key : kPlain)
   {
      lists.add(key, names(data, key));
   }

   std::vector<std::string> counters;
   std::vector<std::string> words;

   for (const json::Object* one : data.objects(kVolatiles))
   {
      if (const std::string* name = one->text(kName))
      {
         if (has_counter(*one))
         {
            counters.push_back(*name);
         }

         if (battles::is_true(one->get(kWord)))
         {
            words.push_back(*name);
         }
      }
   }

   std::vector<std::string> messages;

   for (const std::string& one : battles::battle_messages::declared_messages(child_or_empty(data, kMessages)))
   {
      if (one != battles::battle_messages::kAbsent)
      {
         messages.push_back(one);
      }
   }

   lists.set("stages", stages::names(data));
   lists.set("counters", std::move(counters));
   lists.set("words", std::move(words));
   lists.set("move_flags", data.texts("move_flags"));
   lists.set(kTexts, keys_of(data.child(kTexts)));
   lists.set("tags", data.texts("tags"));
   lists.set("cues", data.texts("cues"));
   lists.set(kMessages, std::move(messages));
   lists.set(kPoints, keys_of(project.ruleset().data().child(kPoints)));
   lists.set("roles", record::role_names(project));

   std::vector<battles::MethodRecord> methods = combination::records(data);
   std::vector<std::string> creatures;
   std::vector<std::string> items;

   for (const auto& [name, input] : battles::method_records::slot_roles(methods, false))
   {
      creatures.push_back(name);
   }

   for (const auto& [name, input] : all_roles(methods, true))
   {
      if (input)
      {
         items.push_back(name);
      }
   }

   lists.set(kCombineSlots, std::move(creatures));
   lists.set(kCombineItems, std::move(items));
   json::Array species;

   for (const json::Object* one : data.objects("species"))
   {
      species.add(*one);
   }

   lists.set("forms", battles::GrowthCompiler::form_names(species));

   for (const auto& [key, most] : battles::battle_context::lists())
   {
      lists.set(key, contexts::names(project, key));
   }

   return lists;
}

effects::Catalog catalog(const BattleProject& project)
{
   json::Object data = project.merged();
   NameLists all = lists(project);
   json::Object given;

   for (const auto& [key, list] : all)
   {
      if (contains(effects::Catalog::lists(), key))
      {
         given.set(key, json::Array::of(list));
      }
   }

   std::vector<battles::MethodRecord> methods = combination::records(data);
   given.set(kCombineSlots, slots(all_roles(methods, false)));
   given.set(kCombineItems, slots(all_roles(methods, true)));
   given.set(kMessages, json::Array::of(battles::battle_messages::declared_messages(child_or_empty(data, kMessages))));
   given.set("roles", role_entries(project));
   json::Array points;

   for (const std::string& name : all.at(kPoints))
   {
      const Bounds& range = pipeline_contracts::kPointValueRange;
      points.add(json::Object{{kName, name}, {"range", json::Array{range.low, range.high}}});
   }

   given.set(kPoints, std::move(points));
   add_conditions(given, data);
   return effects::Catalog(given);
}

} // namespace jasper::battle_edits::logic_names
