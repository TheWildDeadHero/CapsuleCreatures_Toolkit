/// @file
/// See stats.h.
#include "battles/structure/stats.h"

#include <algorithm>
#include <map>

#include "battles/battle_kinds.h"
#include "battles/follower.h"
#include "battles/logic/logic_references.h"
#include "battles/structure/formulas.h"
#include "battles/structure/guarded.h"
#include "battles/structure/named_list.h"
#include "battles/structure/record_transfer.h"
#include "battles/structure/stages.h"
#include "battles/structure/structure_words.h"
#include "battles/targets.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::stats
{

namespace
{

constexpr const char* kTraits = "traits";
constexpr const char* kBase = "base";
constexpr const char* kTraining = "training";
constexpr const char* kYields = "yields";
constexpr const char* kUp = "up";
constexpr const char* kDown = "down";

/// Flags some stat always has.
const std::vector<std::string> kExactlyOne = {kPool, kOrder};

/// Flags at most one stat has.
const std::vector<std::string> kSingle = {kPool, kOrder, kOdds};

bool is_on(const json::Value& value)
{
   return value.flag() != nullptr && *value.flag();
}

const json::Object& entry(const BattleProject& project, const std::string& name)
{
   const json::Object* found = named(project.data_of(kKey), kKey, name);

   if (found == nullptr)
   {
      deny("no stat ", json::repr(name), " (stats: ", or_none(names(project)), ")");
   }

   return *found;
}

json::Array& live(const BattleProject& project)
{
   return project.live(kKey).array_or_new(kKey);
}

json::Object& edit_entry(const BattleProject& project, const std::string& name)
{
   return *edit_named(project.live(kKey), kKey, name);
}

/// The gains of training by stat, or null.
json::Object* yields(const BattleProject& project)
{
   json::Object* training = project.live(kTraining).edit_child(kTraining);
   return training != nullptr ? training->edit_child(kYields) : nullptr;
}

/// Changes the base stats of every species and form.
void each_species(const BattleProject& project, const std::function<void(json::Array&)>& change)
{
   for (json::Object* one : edit_objects(project.live(battle_kinds::kSpecies), battle_kinds::kSpecies))
   {
      change(one->array_or_new(kBase));

      for (json::Object* form : edit_objects(*one, "forms"))
      {
         if (json::Array* row = form->edit_array(kBase))
         {
            change(*row);
         }
      }
   }
}

/// The stat another game finds by a key, other than one.
std::optional<std::string> transfer_holder(const BattleProject& project, const std::string& key,
                                           const std::optional<std::string>& current)
{
   for (const StatRow& row : rows(project))
   {
      if (row.name != current && row.transfer == key)
      {
         return row.name;
      }
   }

   return std::nullopt;
}

void check_formula(const BattleProject& project, const std::string& formula)
{
   std::vector<std::string> known = formulas::of_stats(project);

   if (!known.empty() && !contains(known, formula))
   {
      deny("no stat formula ", json::repr(formula), " in the ruleset (stat formulas: ", join(known, ", "), ")");
   }
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a stat name is a lower-case identifier (got ", json::repr(name), ")");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already a stat ", json::repr(given));
   }

   std::optional<std::string> holder = current ? std::nullopt : transfer_holder(project, given, std::nullopt);

   if (holder)
   {
      deny(json::repr(given), " is the transfer key of the stat ", json::repr(*holder),
           " (transfers find that stat by it): pick another name, or change ", json::repr(*holder),
           "'s transfer key first");
   }

   return given;
}

void set_stage(const BattleProject& project, const std::string& name, bool on)
{
   const json::Object* stage = stages::of_stat(project, name);

   if (on && stage == nullptr)
   {
      if (is_on(entry(project, name).get(kPool)))
      {
         deny(name, " is the pool stat, which has no stage");
      }

      stages::add(project, {.kind = stages::kStat, .stat = name, .at = stages::next_stat_index(project)},
                  project.targets());
   }
   else if (!on && stage != nullptr)
   {
      stages::remove(project, stages::name_of(*stage).value_or(""));
   }
}

} // namespace

const std::vector<std::string>& flags()
{
   static const std::vector<std::string> kFlags = {kPool, kOrder, kOdds, kStage, kTrait};
   return kFlags;
}

// -- Reading ----------------------------------------------------------------------------------------------------------

std::vector<std::string> names(const BattleProject& project)
{
   return battle_edits::names(project.data_of(kKey), kKey);
}

std::vector<StatRow> rows(const BattleProject& project)
{
   std::map<std::string, int> staged;

   for (const StageRow& row : stages::rows(project))
   {
      if (row.stat)
      {
         staged[*row.stat] = row.index;
      }
   }

   std::vector<StatRow> found;

   for (const json::Object* one : project.data_of(kKey).objects(kKey))
   {
      std::string name = one->text_or(kName, "");
      const std::string* formula = one->text(kFormula);
      const std::string* shorter = note(*one, kShort);
      bool pool = is_on(one->get(kPool));
      auto stage = staged.find(name);
      found.push_back({count_of(found), name, one->text_or(kLabel, name),
                       formula != nullptr ? std::optional(*formula) : std::nullopt, pool, is_on(one->get(kOrder)),
                       is_on(one->get(kOdds)), is_on(one->get(kTrait, !pool)), one->text_or(kTransfer, name),
                       shorter != nullptr ? std::optional(*shorter) : std::nullopt,
                       stage != staged.end() ? std::optional(stage->second) : std::nullopt});
   }

   return found;
}

int most(const std::vector<std::string>& targets)
{
   return targets::least(targets::or_usual(targets), &battles::PlatformLimits::max_stats);
}

std::vector<std::string> damage_stats(const BattleProject& project)
{
   std::vector<std::string> found;

   for (const json::Object* one : project.data_of(kKey).objects(kKey))
   {
      if (!is_on(one->get(kPool)) && has_name(*one))
      {
         found.push_back(*one->text(kName));
      }
   }

   return found;
}

std::optional<std::string> pool_stat(const BattleProject& project)
{
   for (const json::Object* one : project.data_of(kKey).objects(kKey))
   {
      if (is_on(one->get(kPool)))
      {
         return has_name(*one) ? std::optional(*one->text(kName)) : std::nullopt;
      }
   }

   return std::nullopt;
}

std::vector<std::string> limit_problems(const BattleProject& project, const std::vector<std::string>& targets)
{
   int stat_count = count_of(rows(project));
   int stage_count = count_of(stages::rows(project));
   std::vector<std::string> found;

   for (const std::string& target : targets)
   {
      if (stat_count > most({target}))
      {
         found.push_back(message(target, ": ", stat_count, " stats, the engine takes at most ", most({target})));
      }

      if (stage_count > stages::most({target}))
      {
         found.push_back(message(target, ": ", stage_count, " stages, the engine takes at most ",
                                 stages::most({target})));
      }
   }

   return found;
}

std::vector<std::string> follow(const BattleProject& project, const std::string& old, const NewName& name)
{
   struct Place
   {
      const char* list;
      const char* kind;
      std::vector<const char*> keys;
   };
   static const std::vector<Place> kPlaces = {
      {"categories", "category", {"offense", "defense"}}, {kTraits, "trait", {kUp, kDown}},
      {"resources", "resource", {"stat"}},
   };
   Follower follower(old, name);

   for (const Place& place : kPlaces)
   {
      for (json::Object* one : edit_objects(project.live(place.list), place.list))
      {
         for (const char* key : place.keys)
         {
            follower.follow(one, key, message(place.kind, " ", battles::shown(one->get(kName))));
         }
      }
   }

   const json::Object* stage = stages::of_stat(project, old);
   bool has_stage = stage != nullptr && stages::name_of(*stage) == old;
   std::vector<std::string> lists = has_stage ? std::vector<std::string>{kKey, stages::kKey}
                                              : std::vector<std::string>{kKey};
   append(follower.found, structure_words::follow_stat(project.live(), old, name));
   append(follower.found, logic_references::per_owner(logic_references::follow(project, lists, old, name)));
   return follower.found;
}

// -- Changes ----------------------------------------------------------------------------------------------------------

void add(const BattleProject& project, const NewStat& wanted, const std::vector<std::string>& targets)
{
   std::string name = check_name(project, wanted.name, std::nullopt);
   const json::Array* list = project.data_of(kKey).array(kKey);

   if (list != nullptr && static_cast<int>(list->size()) >= most(targets))
   {
      deny("at most ", most(targets), " stats on ", join(targets::or_usual(targets), ", "));
   }

   std::optional<std::string> formula = wanted.formula;

   if (formula)
   {
      check_formula(project, *formula);
   }
   else
   {
      std::vector<StatRow> before = rows(project);
      int model = place_of_first(before, [](const StatRow& row) { return !row.pool; });
      formula = before.empty() ? std::nullopt : at(before, std::max(model, 0)).formula;

      if (!formula)
      {
         deny("name the stat's formula (a stat formula of the ruleset)");
      }
   }

   bool has_label = wanted.label && is_filled(*wanted.label);
   json::Object one = {{kName, name}, {kLabel, has_label ? trimmed(*wanted.label) : name}, {kFormula, *formula}};
   int place = insert_entry(live(project), std::move(one), wanted.at);
   each_species(project, [&](json::Array& row) { insert_entry(row, battle_kinds::kNewBaseStat, place); });
   stages::add(project, {.kind = stages::kStat, .stat = name, .at = stages::next_stat_index(project)}, targets);
}

void remove(const BattleProject& project, const std::string& name)
{
   const json::Object& one = entry(project, name);

   for (const std::string& flag : kExactlyOne)
   {
      if (is_on(one.get(flag)))
      {
         deny(name, " is the ", flag, " stat: make another stat the ", flag, " stat first");
      }
   }

   std::vector<std::string> found = kept(follow(project, name), [](const std::string& user)
   {
      return !user.starts_with("trait ");   // A trait just loses it.
   });

   if (!found.empty())
   {
      deny("stat ", json::repr(name), " is still used by: ", users_text(found));
   }

   std::optional<std::string> before = ruleset_problem(project);

   for (json::Object* trait : edit_objects(project.live(kTraits), kTraits))
   {
      for (const char* key : {kUp, kDown})
      {
         if (trait->get(key).is(name))
         {
            trait->remove(key);
         }
      }
   }

   auto place = static_cast<size_t>(place_of_named(live(project), name));
   each_species(project, [&](json::Array& row)
   {
      if (place < row.size())
      {
         row.remove_at(place);
      }
   });

   if (json::Object* gains = yields(project))
   {
      gains->remove(name);
   }

   stages::drop_stat(project, name);
   record_transfer::drop_stat(project, name);
   live(project).remove_at(place);
   check_ruleset_kept(project, "stat " + json::repr(name), before);
}

void move(const BattleProject& project, const std::string& name, int by)
{
   entry(project, name);
   int from = place_of_named(live(project), name);

   if (move_entry(live(project), from, by))
   {
      each_species(project, [&](json::Array& row) { move_entry(row, from, by); });
   }
}

int rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   entry(project, old);
   std::string now = check_name(project, name, old);

   if (now == old)
   {
      return 0;
   }

   int count = count_of(follow(project, old, now));
   edit_entry(project, old).set(kName, now);

   if (json::Object* gains = yields(project); gains != nullptr && gains->contains(old))
   {
      rename_key(*gains, old, now);
      count++;
   }

   stages::rename_stat(project, old, now);
   record_transfer::rename_stat(project, old, now);

   // Transfers find the stat by its former name, unless it takes that name back.
   json::Object& one = edit_entry(project, now);
   std::string transfer = one.text_or(kTransfer, old);
   put(one, kTransfer, transfer == now ? json::Value() : json::Value(transfer));
   return count;
}

void set_flag(const BattleProject& project, const std::string& name, const std::string& flag, bool on)
{
   const json::Object& one = entry(project, name);

   if (flag == kStage)
   {
      set_stage(project, name, on);
      return;
   }

   if (flag == kPool && on && stages::of_stat(project, name) != nullptr)
   {
      deny(name, " has a stage, and the pool stat has none: take its stage off first");
   }

   if (!on && contains(kExactlyOne, flag) && is_on(one.get(flag)))
   {
      deny(name, " is the ", flag, " stat: set ", flag, " on another stat instead");
   }

   if (on && contains(kSingle, flag))
   {
      for (json::Object* other : edit_objects(project.live(kKey), kKey))
      {
         other->remove(flag);
      }
   }

   put(edit_entry(project, name), flag, flag == kOdds && !on ? json::Value() : json::Value(on));
}

void set_text(const BattleProject& project, const std::string& name, const std::string& key,
              const std::optional<std::string>& value)
{
   entry(project, name);

   if (value && !is_filled(*value))
   {
      deny(key, ": a non-empty text");
   }

   std::optional<std::string> given = value ? std::optional(trimmed(*value)) : std::nullopt;

   if (key == kFormula)
   {
      if (!given)
      {
         deny("a stat always names its formula");
      }

      check_formula(project, *given);
   }

   if (key == kTransfer)
   {
      if (std::optional<std::string> holder = transfer_holder(project, given.value_or(name), name))
      {
         deny("the transfer key ", json::repr(given.value_or(name)), " is the stat ", json::repr(*holder),
              "'s already (each stat needs its own key)");
      }
   }

   if (key == kShort)
   {
      set_note(edit_entry(project, name), kShort, given);
   }
   else
   {
      put(edit_entry(project, name), key, given);
   }
}

} // namespace jasper::battle_edits::stats
