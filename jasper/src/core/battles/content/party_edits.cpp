/// @file
/// See party_edits.h.
#include "battles/content/party_edits.h"

#include "battles/battle_entries.h"
#include "battles/battle_kinds.h"
#include "battles/structure/level_rules.h"
#include "battles/structure/record.h"
#include "collections.h"
#include "compilers/battles/party_compiler.h"

namespace jasper::battle_edits::party_edits
{

namespace
{

using battle_kinds::kParties;

size_t count_in(const json::Object& entry, const char* key)
{
   const json::Array* list = entry.array(key);
   return list != nullptr ? list->size() : 0;
}

} // namespace

int add(const BattleProject& project, const std::string& party, const std::string& species, int64_t level)
{
   if (!contains(project.names(battle_kinds::kSpecies), species))
   {
      deny("no species ", json::repr(species));
   }

   size_t count = count_in(battle_entries::entry(project, kParties, party), kMembers);
   int64_t most = record::party_size(project);

   if (static_cast<int64_t>(count) >= most)
   {
      deny("a party has at most ", most, " members (the record layout's party_size)");
   }

   level_rules::check(project, level);
   json::Object& live = battle_entries::edit_entry(project, kParties, party);
   live.array_or_new(kMembers).add(json::Object{{kSpecies, species}, {kLevel, level}});
   return static_cast<int>(count);
}

void remove(const BattleProject& project, const std::string& party, int index)
{
   if (index < 0 || static_cast<size_t>(index) >= count_in(battle_entries::entry(project, kParties, party), kMembers))
   {
      deny(party, " has no member ", index);
   }

   battle_entries::edit_entry(project, kParties, party).edit_array(kMembers)->remove_at(static_cast<size_t>(index));
}

void attach(const BattleProject& project, const std::string& party, const std::string& presenter)
{
   battle_entries::entry(project, battle_kinds::kPresenters, presenter);
   const json::Object& one = battle_entries::entry(project, kParties, party);

   if (contains(one.texts(kPresenters), presenter))
   {
      deny(party, " already shows ", presenter);
   }

   if (count_in(one, kPresenters) >= battles::party_compiler::kMaxPresenters)
   {
      deny("a party shows at most ", battles::party_compiler::kMaxPresenters, " presenters");
   }

   battle_entries::edit_entry(project, kParties, party).array_or_new(kPresenters).add(presenter);
}

void detach(const BattleProject& project, const std::string& party, const std::string& presenter)
{
   if (!contains(battle_entries::entry(project, kParties, party).texts(kPresenters), presenter))
   {
      deny(party, " does not show ", presenter);
   }

   json::Array& shown = *battle_entries::edit_entry(project, kParties, party).edit_array(kPresenters);
   shown.remove_at(static_cast<size_t>(place_of(shown, presenter)));
}

} // namespace jasper::battle_edits::party_edits
