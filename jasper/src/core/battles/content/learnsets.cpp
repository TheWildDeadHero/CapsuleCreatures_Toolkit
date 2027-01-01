/// @file
/// See learnsets.h.
#include "battles/content/learnsets.h"

#include <algorithm>

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/level_rules.h"
#include "collections.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::learnsets
{

namespace
{

using battle_kinds::kSpecies;

void check_move(const BattleProject& project, const std::string& move)
{
   if (!contains(project.names(battle_kinds::kMoves), move))
   {
      deny("no move ", json::repr(move));
   }
}

/// An entry's two parts, or null for what isn't one.
const json::Array* row_of(const json::Value& entry)
{
   return entry.array() != nullptr && entry.array()->size() == battles::kPair ? entry.array() : nullptr;
}

int64_t level_of(const json::Value& entry)
{
   const json::Array* row = row_of(entry);
   return row != nullptr && (*row)[0].integer() != nullptr ? *(*row)[0].integer() : 0;
}

} // namespace

std::vector<std::pair<int64_t, std::string>> of(const json::Object& species)
{
   std::vector<std::pair<int64_t, std::string>> found;

   if (const json::Array* list = species.array(kKey))
   {
      for (const json::Value& entry : *list)
      {
         const json::Array* row = row_of(entry);

         if (row != nullptr && (*row)[0].integer() != nullptr && (*row)[1].text() != nullptr)
         {
            found.emplace_back(*(*row)[0].integer(), *(*row)[1].text());
         }
      }
   }

   return found;
}

std::optional<std::vector<std::string>> teachable(const BattleProject& project, const std::string& species)
{
   const json::Object& one = battle_entries::entry(project, kSpecies, species);
   return one.array(kTeachable) != nullptr ? std::optional(one.texts(kTeachable)) : std::nullopt;
}

void learn(const BattleProject& project, const std::string& species, int64_t level, const std::string& move)
{
   check_move(project, move);
   level_rules::check(project, level);

   if (std::ranges::count(of(battle_entries::entry(project, kSpecies, species)), std::pair(level, move)) > 0)
   {
      deny(species, " already learns ", move, " at ", level);
   }

   json::Array& list = battle_entries::edit_entry(project, kSpecies, species).array_or_new(kKey);
   std::vector<json::Value> entries(list.begin(), list.end());
   json::Array made;
   made.add(level);
   made.add(move);
   entries.push_back(std::move(made));
   std::ranges::stable_sort(entries, {}, level_of);
   json::Array sorted;

   for (json::Value& entry : entries)
   {
      sorted.add(std::move(entry));
   }

   list = std::move(sorted);
}

int forget(const BattleProject& project, const std::string& species, const std::string& move,
           std::optional<int64_t> level)
{
   battle_entries::entry(project, kSpecies, species);
   json::Array* list = battle_entries::edit_entry(project, kSpecies, species).edit_array(kKey);
   int count = 0;

   for (size_t i = list != nullptr ? list->size() : 0; i > 0; i--)
   {
      const json::Array* row = row_of((*list)[i - 1]);

      if (row != nullptr && (*row)[1].is(move) && (!level || (*row)[0] == json::Value(*level)))
      {
         list->remove_at(i - 1);
         count++;
      }
   }

   return count;
}

void set_teachable(const BattleProject& project, const std::string& species, const std::string& move, bool is_on)
{
   check_move(project, move);
   std::vector<std::string> given = battle_entries::entry(project, kSpecies, species).texts(kTeachable);

   if (is_on == contains(given, move))
   {
      return;
   }

   if (is_on)
   {
      given.push_back(move);
   }
   else
   {
      given = without(given, {move});
   }

   put(battle_entries::edit_entry(project, kSpecies, species), kTeachable,
       given.empty() ? json::Value() : json::Value(json::Array::of(given)));
}

} // namespace jasper::battle_edits::learnsets
