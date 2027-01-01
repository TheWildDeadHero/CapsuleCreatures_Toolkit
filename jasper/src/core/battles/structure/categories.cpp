/// @file
/// See categories.h.
#include "battles/structure/categories.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/named_list.h"
#include "battles/structure/stats.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "text.h"

namespace jasper::battle_edits::categories
{

namespace
{

using battle_kinds::kMoves;
using battle_kinds::kTypes;

constexpr const char* kType = "type";

std::vector<const json::Object*> all(const BattleProject& project)
{
   return project.data_of(kKey).objects(kKey);
}

std::vector<const json::Object*> moves(const BattleProject& project)
{
   return project.data_of(kMoves).objects(kMoves);
}

std::vector<json::Object*> edit_moves(const BattleProject& project)
{
   return edit_objects(project.live(kMoves), kMoves);
}

std::vector<std::string> type_names(const BattleProject& project)
{
   return battle_edits::names(project.data_of(kTypes), kTypes);
}

std::optional<std::string> first_name(const BattleProject& project)
{
   std::vector<const json::Object*> listed = all(project);
   return listed.empty() ? std::nullopt : text_in(*listed.front(), kName);
}

void check_damaging(const std::vector<std::string>& usable, const std::string& category)
{
   if (!contains(usable, category))
   {
      deny(json::repr(category), " is not a damaging category (", join(usable, ", "), ")");
   }
}

std::vector<std::string> usable_categories(const BattleProject& project, const std::optional<std::string>& usual)
{
   std::vector<std::string> usable = damaging(project);

   if (usable.empty())
   {
      deny("no damaging category (one with offense and defense) for the types to name");
   }

   check_damaging(usable, usual.value_or(usable[0]));
   return usable;
}

std::vector<std::string> check_type(const BattleProject& project, const std::string& type,
                                    const std::string& category)
{
   if (!contains(type_names(project), type))
   {
      deny("no type ", json::repr(type));
   }

   std::vector<std::string> usable = damaging(project);
   check_damaging(usable, category);
   return usable;
}

/// Gives each type the category most of its damaging moves have.
json::Object majority(const BattleProject& project, const std::vector<std::string>& usable,
                      const std::optional<std::string>& usual)
{
   json::Object rule;

   for (const std::string& type : type_names(project))
   {
      std::vector<int> counts(usable.size());

      for (const json::Object* move : moves(project))
      {
         std::optional<std::string> taken = move->get(kType).is(type) ? of(project, *move) : std::nullopt;
         auto place = taken ? std::ranges::find(usable, *taken) : usable.end();

         if (place != usable.end())
         {
            counts[static_cast<size_t>(place - usable.begin())]++;
         }
      }

      auto most = std::ranges::max_element(counts);
      rule.set(type, *most > 0 ? usable[static_cast<size_t>(most - counts.begin())] : usual.value_or(usable[0]));
   }

   return rule;
}

/// Puts a table right after the categories.
void place(const BattleProject& project, const json::Object& rule, const std::string& key)
{
   json::Object& data = project.live(key);
   data.remove(key);
   json::Object made;

   for (const std::string& name : data.keys())
   {
      made.set(name, data.get(name));

      if (name == kKey)
      {
         made.set(key, rule);
      }
   }

   made.set(key, rule);
   data = std::move(made);
}

void check_stats(const BattleProject& project, const CategoryStats& stats)
{
   if (stats.offense.has_value() != stats.defense.has_value())
   {
      deny("a damaging category names both offense and defense (neither: non-damaging)");
   }

   std::vector<std::string> usable = stats::damage_stats(project);

   for (const auto& [what, stat] : {std::pair(kOffense, stats.offense), std::pair(kDefense, stats.defense)})
   {
      if (stat && !contains(usable, *stat))
      {
         deny(what, " is a stat other than the pool stat (", join(usable, ", "), "; got ", json::repr(*stat), ")");
      }
   }
}

/// A table's entry to change.
json::Object& edit_table(const BattleProject& project, const std::string& key)
{
   return *project.live(key).edit_child(key);
}

} // namespace

const std::vector<std::string>& modes()
{
   static const std::vector<std::string> kModes = {kByMove, kByType};
   return kModes;
}

std::string mode(const BattleProject& project)
{
   return by_type(project) == nullptr ? kByMove : kByType;
}

std::vector<std::string> names(const BattleProject& project)
{
   return battle_edits::names(project.data_of(kKey), kKey);
}

const json::Object* by_type(const BattleProject& project)
{
   return project.data_of(kTypeKey).child(kTypeKey);
}

const json::Object* hit_table(const BattleProject& project)
{
   return project.data_of(kHitKey).child(kHitKey);
}

std::vector<std::string> damaging(const BattleProject& project)
{
   std::vector<const json::Object*> listed = all(project);
   std::vector<battles::StatInfo> stats;
   json::Array entries;

   for (const json::Object* one : project.data_of(stats::kKey).objects(stats::kKey))
   {
      battles::StatInfo stat = {};
      stat.name = one->text_or(kName, "");
      stat.pool = one->get(stats::kPool) == json::Value(true);
      stats.push_back(std::move(stat));
   }

   for (const json::Object* one : listed)
   {
      entries.add(*one);
   }

   try
   {
      std::vector<battles::CategoryInfo> made = battles::stat_compiler::compile_categories(
         entries, stats, project.structure().path().filename().string());
      std::vector<std::string> found;

      for (size_t i = 0; i < made.size(); i++)
      {
         if (made[i].is_damaging())
         {
            found.push_back(listed[i]->text_or(kName, ""));
         }
      }

      return found;
   }
   catch (const ManifestError& error)
   {
      throw DocumentError(error.what());
   }
}

std::optional<std::string> of(const BattleProject& project, const json::Object& move)
{
   if (move.contains(kCategory))
   {
      return text_in(move, kCategory);
   }

   const json::Object* rule = by_type(project);
   const std::string* type = move.text(kType);

   if (rule != nullptr && type != nullptr && rule->contains(*type))
   {
      return text_in(*rule, *type);
   }

   return first_name(project);
}

std::vector<CategoryRow> rows(const BattleProject& project)
{
   static const json::Object kNothing;
   std::vector<std::optional<std::string>> taken = mapped(moves(project), [&](const json::Object* move)
   {
      return of(project, *move);
   });
   const json::Object* rules = project.data_of("rules").child("rules");
   const json::Object* self_hit = rules != nullptr ? rules->child("self_hit") : nullptr;
   std::optional<std::string> hits_self = self_hit != nullptr ? text_in(*self_hit, kCategory) : std::nullopt;
   const json::Object& rule = by_type(project) != nullptr ? *by_type(project) : kNothing;
   std::vector<CategoryRow> found;

   for (const json::Object* one : all(project))
   {
      std::optional<std::string> name = text_in(*one, kName);
      found.push_back({count_of(found), name.value_or(""), text_in(*one, kOffense), text_in(*one, kDefense),
                       one->contains(kOffense), static_cast<int>(std::ranges::count(taken, name)),
                       name && hits_self == name,
                       kept(rule.keys(), [&](const std::string& type) { return text_in(rule, type) == name; })});
   }

   return found;
}

std::vector<TypeCategoryRow> type_rows(const BattleProject& project)
{
   const json::Object* rule = by_type(project);

   if (rule == nullptr)
   {
      return {};
   }

   std::vector<std::string> counted = damaging(project);
   return mapped(type_names(project), [&](const std::string& type)
   {
      auto count = std::ranges::count_if(moves(project), [&](const json::Object* move)
      {
         std::optional<std::string> taken = move->get(kType).is(type) ? of(project, *move) : std::nullopt;
         return taken && contains(counted, *taken);
      });
      return TypeCategoryRow{type, text_in(*rule, type), static_cast<int>(count)};
   });
}

std::vector<TypeCategoryRow> hit_rows(const BattleProject& project)
{
   const json::Object* rule = hit_table(project);

   if (rule == nullptr)
   {
      return {};
   }

   return mapped(type_names(project), [&](const std::string& type)
   {
      return TypeCategoryRow{type, text_in(*rule, type), 0};
   });
}

// -- Changes ----------------------------------------------------------------------------------------------------------

int set_mode(const BattleProject& project, const std::string& wanted, const std::optional<std::string>& usual)
{
   asked::choice(wanted, modes(), "mode");

   if (wanted == mode(project))
   {
      return 0;
   }

   if (wanted == kByMove)
   {
      std::optional<std::string> first = first_name(project);

      for (json::Object* move : edit_moves(project))
      {
         std::optional<std::string> taken = of(project, *move);

         if (!move->contains(kCategory) && taken != first)
         {
            move->set(kCategory, taken ? json::Value(*taken) : json::Value());
         }
      }

      project.live(kTypeKey).remove(kTypeKey);
      return 0;
   }

   std::vector<std::string> usable = usable_categories(project, usual);
   json::Object rule = majority(project, usable, usual);
   project.live(kHitKey).remove(kHitKey);
   int changed = 0;

   for (json::Object* move : edit_moves(project))
   {
      std::optional<std::string> taken = of(project, *move);

      if (taken && contains(usable, *taken))
      {
         const std::string* type = move->text(kType);
         changed += type != nullptr && text_in(rule, *type) == taken ? 0 : 1;
         move->remove(kCategory);
      }
      else
      {
         // A status move names its category: none would take its type's.
         move->set(kCategory, taken ? json::Value(*taken) : json::Value());
      }
   }

   place(project, rule, kTypeKey);
   return changed;
}

int set_type(const BattleProject& project, const std::string& type, const std::string& category)
{
   if (by_type(project) == nullptr)
   {
      deny("moves name their category: switch to the ", kByType, " mode first");
   }

   std::vector<std::string> usable = check_type(project, type, category);
   edit_table(project, kTypeKey).set(type, category);
   int changed = 0;

   for (json::Object* move : edit_moves(project))
   {
      std::optional<std::string> own = move->get(kType).is(type) ? text_in(*move, kCategory) : std::nullopt;

      if (own && contains(usable, *own))
      {
         changed += own == category ? 0 : 1;
         move->remove(kCategory);
      }
   }

   return changed;
}

void type_added(const BattleProject& project, const std::string& type)
{
   for (const char* key : {kTypeKey, kHitKey})
   {
      const json::Object* rule = project.data_of(key).child(key);

      if (rule != nullptr && !rule->contains(type))
      {
         std::vector<std::string> usable = damaging(project);

         if (!usable.empty())
         {
            edit_table(project, key).set(type, usable[0]);
         }
      }
   }
}

void set_hit(const BattleProject& project, bool on, const std::optional<std::string>& usual)
{
   if (!on)
   {
      project.live(kHitKey).remove(kHitKey);
      return;
   }

   if (hit_table(project) != nullptr)
   {
      return;
   }

   if (mode(project) == kByType)
   {
      deny(kTypeKey, " already gives the hit types' categories (the category comes from the type)");
   }

   place(project, majority(project, usable_categories(project, usual), usual), kHitKey);
}

void set_hit_type(const BattleProject& project, const std::string& type, const std::string& category)
{
   if (hit_table(project) == nullptr)
   {
      deny("the structure gives no hit types' categories: turn them on first");
   }

   check_type(project, type, category);
   edit_table(project, kHitKey).set(type, category);
}

void add(const BattleProject& project, const std::string& name, const CategoryStats& stats, std::optional<int> at)
{
   if (!is_filled(name))
   {
      deny("names can't be empty");
   }

   std::string given = trimmed(name);

   if (contains(names(project), given))
   {
      deny("there is already a category ", json::repr(given));
   }

   if (count_of(all(project)) >= kMost)
   {
      deny("at most ", kMost, " categories (the engine's limit)");
   }

   check_stats(project, stats);
   json::Object made = {{kName, given}};
   put(made, kOffense, stats.offense);
   put(made, kDefense, stats.defense);
   insert_entry(project.live(kKey).array_or_new(kKey), made, at);
}

void set_damage(const BattleProject& project, const std::string& name, const CategoryStats& stats)
{
   battle_entries::entry(project, kKey, name);
   check_stats(project, stats);

   for (const char* key : {kTypeKey, kHitKey})
   {
      const json::Object* rule = project.data_of(key).child(key);
      std::vector<std::string> users;

      if (rule != nullptr)
      {
         users = kept(rule->keys(), [&](const std::string& type) { return rule->get(type).is(name); });
      }

      if (!stats.offense && !users.empty())
      {
         deny("category ", json::repr(name), " is the damaging category of type(s) ", join(users, ", "), " (", key,
              ")");
      }
   }

   json::Object& one = battle_entries::edit_entry(project, kKey, name);
   put(one, kOffense, stats.offense);
   put(one, kDefense, stats.defense);
}

void remove(const BattleProject& project, const std::string& name)
{
   std::vector<CategoryRow> listed = rows(project);
   auto row = std::ranges::find(listed, name, &CategoryRow::name);

   if (row != listed.end() && row->index == 0 && row->moves > 0)
   {
      deny("category ", json::repr(name), " is the first: ", row->moves,
           " move(s) take it (by name or by default)");
   }

   battle_entries::remove(project, kKey, name);
}

void keep_default(const BattleProject& project, const std::optional<std::string>& first)
{
   if (mode(project) != kByMove || !first || all(project).empty() || first_name(project) == first)
   {
      return;
   }

   for (json::Object* move : edit_moves(project))
   {
      if (!move->contains(kCategory))
      {
         move->set(kCategory, *first);
      }
   }
}

} // namespace jasper::battle_edits::categories
