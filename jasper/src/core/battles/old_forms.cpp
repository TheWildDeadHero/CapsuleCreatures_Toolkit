/// @file
/// See old_forms.h.
#include "battles/old_forms.h"

#include <algorithm>
#include <map>
#include <set>

#include "text.h"

namespace jasper::battle_edits::old_forms
{

namespace
{

constexpr const char* kStages = "stages";
constexpr const char* kStageNames = "stage_names";
constexpr const char* kChart = "chart";
constexpr const char* kTiers = "tiers";
constexpr const char* kRules = "rules";
constexpr const char* kStats = "stats";
constexpr const char* kStat = "stat";
constexpr const char* kCritical = "crit";
constexpr const char* kStatFlag = "stage";
constexpr const char* kEvasion = "evasion";
constexpr const char* kAccuracy = "accuracy";
constexpr const char* kTable = "table";
constexpr const char* kRange = "range";
constexpr const char* kKind = "kind";
constexpr int64_t kTypesPerSpecies = 2;
constexpr int64_t kHighestCritical = 4;
constexpr int64_t kHighestStage = 6;

struct OldTable
{
   const char* key;    ///< In the rules.
   const char* kind;   ///< The kind of stage it was for.
};

constexpr OldTable kTables[] = {{"stat_stages", kStat}, {"accuracy_stages", kAccuracy}, {"crit_odds", kCritical}};

struct FixedStage
{
   const char* name;
   const char* kind;
};

constexpr FixedStage kFixedStages[] = {{kAccuracy, kAccuracy}, {kEvasion, kEvasion}, {"critical", kCritical}};

/// A tier, and the multiplier it was.
struct OldTier
{
   double multiplier;       ///< Negative for a word.
   const char* name;
   int64_t q8;              ///< 0 for a decisive one.
   const char* decisive;
};

constexpr double kWord = -1;
constexpr OldTier kOldTiers[] = {
   {0.0, "none", 0, "zero"}, {0.25, "quarter", 64, nullptr}, {0.5, "half", 128, nullptr},
   {1.0, "normal", 256, nullptr}, {2.0, "twice", 512, nullptr}, {4.0, "quad", 1024, nullptr}, {kWord, "ko", 0, "ko"},
};

const json::Object* rules(const BattleProject& project)
{
   return project.data_of(kRules).child(kRules);
}

bool has_stages(const BattleProject& project)
{
   const json::Object* given = rules(project);
   return project.battle().data().contains(kStageNames) || project.structure().data().contains(kStageNames) ||
          std::ranges::any_of(kTables, [&](const OldTable& one)
          {
             return given != nullptr && given->contains(one.key);
          }) ||
          std::ranges::any_of(project.data_of(kStats).objects(kStats), [](const json::Object* one)
          {
             return one->contains(kStatFlag);
          });
}

bool has_chart(const BattleProject& project)
{
   const json::Object* chart = project.data_of(kChart).child(kChart);
   return chart != nullptr && !chart->contains(kTiers);
}

bool is_number(const json::Value& value, double number)
{
   if (value.integer() != nullptr)
   {
      return static_cast<double>(*value.integer()) == number;
   }

   if (value.decimal() != nullptr)
   {
      return *value.decimal() == number;
   }

   return value == json::Value(number == 1) && (number == 0 || number == 1);
}

json::Value tier_of(const json::Value& value)
{
   auto found = std::ranges::find_if(kOldTiers, [&](const OldTier& one)
   {
      return one.multiplier == kWord ? value.is(one.decisive) : is_number(value, one.multiplier);
   });
   return found != std::end(kOldTiers) ? json::Value(found->name) : value;
}

json::Array range_of(const std::string& kind)
{
   json::Array range;
   range.add(kind == kCritical ? 0 : -kHighestStage);
   range.add(kind == kCritical ? kHighestCritical : kHighestStage);
   return range;
}

std::string kind_of(const json::Value& entry)
{
   const json::Object* one = entry.object();
   return one != nullptr ? one->text_or(kKind, one->contains(kStat) && !one->contains(kKind) ? kStat : "") : "";
}

void migrate_stages(const BattleProject& project)
{
   // The merged data shows the structure's own names first where both have some.
   json::Object merged = project.merged();
   json::Object names = merged.child(kStageNames) != nullptr ? *merged.child(kStageNames) : json::Object();
   project.battle().edit_data().remove(kStageNames);
   project.structure().edit_data().remove(kStageNames);
   std::map<std::string, json::Value> given;

   for (const OldTable& table : kTables)
   {
      json::Object* holder = project.live(kRules).edit_child(kRules);

      if (holder != nullptr)
      {
         given[table.kind] = holder->array(table.key) != nullptr ? holder->get(table.key) : json::Value();
         holder->remove(table.key);
      }
   }

   const json::Array* stated = project.data_of(kStages).array(kStages);
   json::Array made = stated != nullptr ? *stated : json::Array();
   std::set<std::string> kinds;

   for (const json::Value& one : made)
   {
      kinds.insert(kind_of(one));
   }

   for (const FixedStage& stage : kFixedStages)
   {
      if (!kinds.contains(stage.kind))
      {
         json::Object entry = {{kName, stage.name}, {kKind, stage.kind}};
         put(entry, kLabel, text_in(names, stage.name));
         entry.set(kRange, range_of(stage.kind));
         put(entry, kTable, std::string(stage.kind) == kEvasion ? json::Value() : given[stage.kind]);
         made.add(std::move(entry));
      }
   }

   for (json::Object* stat : edit_objects(project.live(kStats), kStats))
   {
      bool is_staged = stat->get(kStatFlag, !(stat->get("pool") == json::Value(true))) == json::Value(true);
      json::Value name = stat->get(kName);
      stat->remove(kStatFlag);
      bool is_there = std::ranges::any_of(made, [&](const json::Value& one)
      {
         return one.object() != nullptr && one.object()->get(kStat) == name;
      });

      if (is_staged && !is_there)
      {
         json::Object entry = {{kStat, name}, {kRange, range_of(kStat)}};
         put(entry, kTable, given[kStat]);
         made.add(std::move(entry));
      }
   }

   project.live(kStages).set(kStages, std::move(made));
}

json::Object tier(const OldTier& one)
{
   static const std::map<std::string, std::string> kMessages = {{"zero", "no_effect"}};
   json::Object made = {{kName, one.name}};

   if (one.decisive == nullptr)
   {
      made.set("q8", one.q8);
      return made;
   }

   made.set("decisive", one.decisive);
   auto said = kMessages.find(one.decisive);
   put(made, "message", said != kMessages.end() ? json::Value(said->second) : json::Value());
   return made;
}

void migrate_chart(const BattleProject& project)
{
   json::Object old = *project.data_of(kChart).child(kChart);
   json::Object matchups;
   json::Array tiers;

   for (const std::string& attacker : old.keys())
   {
      json::Object kept;

      if (const json::Object* row = old.child(attacker))
      {
         for (const std::string& defender : row->keys())
         {
            if (!is_number(row->get(defender), 1))
            {
               kept.set(defender, tier_of(row->get(defender)));
            }
         }
      }

      if (!kept.empty())
      {
         matchups.set(attacker, std::move(kept));
      }
   }

   for (const OldTier& one : kOldTiers)
   {
      tiers.add(tier(one));
   }

   project.live(kChart).set(kChart, json::Object
   {
      {kTiers, std::move(tiers)}, {"combine", "exponent"},
      {"messages", json::Object{{"above", "super_effective"}, {"below", "not_very_effective"}}},
      {"types_per_species", kTypesPerSpecies}, {"matchups", std::move(matchups)},
   });
}

} // namespace

bool are_used(const BattleProject& project)
{
   return has_stages(project) || has_chart(project);
}

std::vector<std::string> migrate(const BattleProject& project)
{
   std::vector<std::string> changed;

   if (has_stages(project))
   {
      migrate_stages(project);
      changed.emplace_back(kStages);
   }

   if (has_chart(project))
   {
      migrate_chart(project);
      changed.emplace_back(kChart);
   }

   return changed;
}

} // namespace jasper::battle_edits::old_forms
