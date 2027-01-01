/// @file
/// See battle_entries.h.
#include "battles/battle_entries.h"

#include <array>

#include "battles/battle_kinds.h"
#include "battles/battle_references.h"
#include "battles/bench/scenario_files.h"
#include "battles/blank_battle.h"
#include "battles/structure/categories.h"
#include "battles/structure/chart.h"
#include "battles/structure/guarded.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::battle_entries
{

namespace
{

constexpr const char* kType = "type";
constexpr const char* kCategory = "category";
constexpr const char* kBase = "base";
constexpr const char* kAi = "ai";
constexpr const char* kResources = "resources";
constexpr const char* kPercent = "pct";
constexpr const char* kGrowth = "growth";
constexpr int kFirstCopy = 2;
constexpr std::array kTypeTables = {categories::kTypeKey, categories::kHitKey};
constexpr std::array kTraitStats = {"up", "down"};

std::string filled(const std::string& name)
{
   if (!is_filled(name))
   {
      deny("names can't be empty");
   }

   return trimmed(name);
}

/// The name of the first entry of a list, or that of a new battle.
std::string first(const BattleProject& project, const std::string& kind)
{
   std::vector<std::string> all = project.names(kind);

   if (!all.empty())
   {
      return all[0];
   }

   json::Object blank = kind == battle_kinds::kTypes ? blank_battle::battle() : blank_battle::structure();
   return battle_edits::names(blank, kind).at(0);
}

/// What a new entry starts with in this battle.
json::Object started(const BattleProject& project, const std::string& kind)
{
   json::Object made = battle_kinds::new_entry(kind);

   if (kind == battle_kinds::kMoves)
   {
      made.set(kType, first(project, battle_kinds::kTypes));
      made.set(kCategory, first(project, battle_kinds::kCategories));

      if (categories::by_type(project) != nullptr)
      {
         made.remove(kCategory);   // Each type names the category of its moves.
      }

      for (const std::string& field : move_base_fields(project))
      {
         made.set(field, battle_kinds::kNewResourceBase);
      }
   }
   else if (kind == battle_kinds::kSpecies)
   {
      std::vector<std::string> growth = project.growth_names();
      json::Array types;
      json::Array base;
      types.add(first(project, battle_kinds::kTypes));

      for (size_t i = 0; i < battle_edits::names(project.data_of("stats"), "stats").size(); i++)
      {
         base.add(battle_kinds::kNewBaseStat);
      }

      json::Object blank = blank_battle::structure();
      made.set(battle_kinds::kTypes, std::move(types));
      made.set(kGrowth, growth.empty() ? blank.child(kGrowth)->keys().at(0) : growth[0]);
      made.set(kBase, std::move(base));
   }
   else if (kind == battle_kinds::kParties)
   {
      std::vector<const json::Object*> parties = project.data_of(kind).objects(kind);

      if (!parties.empty() && parties[0]->text(kAi) != nullptr)
      {
         made.set(kAi, *parties[0]->text(kAi));
      }
   }

   return made;
}

void check_free(const BattleProject& project, const std::string& kind, const std::string& name)
{
   if (contains(project.names(battle_kinds::of(kind).key), name))
   {
      deny("there is already a ", battle_kinds::singular(kind), " ", json::repr(name));
   }
}

} // namespace

const json::Object& entry(const BattleProject& project, const std::string& kind, const std::string& name)
{
   const json::Object* found = named(project.data_of(battle_kinds::of(kind).key), kind, name);

   if (found == nullptr)
   {
      deny("no ", battle_kinds::singular(kind), " ", json::repr(name));
   }

   return *found;
}

json::Object& edit_entry(const BattleProject& project, const std::string& kind, const std::string& name)
{
   json::Object* found = edit_named(project.live(battle_kinds::of(kind).key), kind, name);

   if (found == nullptr)
   {
      deny("no ", battle_kinds::singular(kind), " ", json::repr(name));
   }

   return *found;
}

json::Array& entries(const BattleProject& project, const std::string& kind)
{
   return project.live(battle_kinds::of(kind).key).array_or_new(kind);
}

std::string unique_name(const BattleProject& project, const std::string& kind, const std::string& wanted)
{
   std::vector<std::string> all = project.names(kind);
   std::string name = wanted;

   for (int number = kFirstCopy; contains(all, name); number++)
   {
      name = message(wanted, " ", number);
   }

   return name;
}

std::vector<std::string> move_base_fields(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Object* one : project.data_of(kResources).objects(kResources))
   {
      if (one->get("scope").is("move") && one->text(kBase) != nullptr)
      {
         found.push_back(*one->text(kBase));
      }
   }

   return found;
}

std::string add(const BattleProject& project, const std::string& kind, const NewEntry& wanted)
{
   std::string name = filled(wanted.name);

   if (wanted.is_unique)
   {
      name = unique_name(project, kind, name);
   }
   else
   {
      check_free(project, kind, name);
   }

   json::Object made = wanted.copy_of ? entry(project, kind, *wanted.copy_of) : started(project, kind);
   made.set(kName, name);
   entries(project, kind).add(std::move(made));

   if (kind == battle_kinds::kTypes)
   {
      categories::type_added(project, name);
   }

   return name;
}

int rename(const BattleProject& project, const std::string& kind, const std::string& old, const std::string& name)
{
   std::string now = filled(name);

   if (now == old)
   {
      return 0;
   }

   check_free(project, kind, now);
   entry(project, kind, old);
   int count = count_of(battle_references::follow(project, kind, old, now));

   if (!battle_kinds::of(kind).is_logic)
   {
      count += count_of(scenario_files::follow(project, kind, old, now, "Rename " + battle_kinds::singular(kind)));
   }

   edit_entry(project, kind, old).set(kName, now);
   return count;
}

void remove(const BattleProject& project, const std::string& kind, const std::string& name)
{
   entry(project, kind, name);
   std::vector<std::string> users = battle_references::follow(project, kind, name);
   std::string what = battle_kinds::singular(kind) + " " + json::repr(name);

   if (kind == battle_kinds::kTypes)
   {
      users = without(users, {chart::kKey, categories::kTypeKey, categories::kHitKey});
   }

   if (!users.empty())
   {
      deny(what, " is still used by: ", users_text(users));
   }

   std::optional<std::string> before = ruleset_problem(project);

   if (kind == battle_kinds::kTypes)
   {
      chart::drop_type(project, name);

      for (const char* table : kTypeTables)
      {
         if (project.data_of(table).child(table) != nullptr)
         {
            project.live(table).edit_child(table)->remove(name);
         }
      }
   }

   json::Array& list = entries(project, kind);
   list.remove_at(static_cast<size_t>(place_of_named(list, name)));
   check_ruleset_kept(project, what, before);
}

bool move(const BattleProject& project, const std::string& kind, const std::string& name, int by)
{
   entry(project, kind, name);
   json::Array& list = entries(project, kind);
   std::optional<std::string> first = list[0].object() != nullptr ? text_in(*list[0].object(), kName) : std::nullopt;

   if (!move_entry(list, place_of_named(list, name), by))
   {
      return false;
   }

   if (kind == battle_kinds::kCategories)
   {
      categories::keep_default(project, first);
   }

   return true;
}

void set(const BattleProject& project, const std::string& kind, const std::string& name, const std::string& key,
         const json::Value& value)
{
   if (key == kName)
   {
      deny("use rename to change a name");
   }

   entry(project, kind, name);
   json::Object& one = edit_entry(project, kind, name);
   put(one, key, value);
   bool has_stats = one.contains(kTraitStats[0]) || one.contains(kTraitStats[1]);

   if (kind == battle_kinds::kTraits && has_stats && !one.contains(kPercent))
   {
      json::Array percents;

      for (size_t i = 0; i < kTraitStats.size(); i++)
      {
         percents.add(battles::kPercent);
      }

      one.set(kPercent, std::move(percents));
   }
}

} // namespace jasper::battle_edits::battle_entries
