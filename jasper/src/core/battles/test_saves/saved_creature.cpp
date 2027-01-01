/// @file
/// See saved_creature.h.
#include "battles/test_saves/saved_creature.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/previews/record_codec.h"
#include "battles/structure/nurseries.h"
#include "battles/structure/record.h"
#include "compilers/battles/checks.h"

namespace jasper::battle_edits::saved_creature
{

namespace
{

constexpr const char* kSpeciesKey = "species_key";
constexpr const char* kCounter = "counter";

} // namespace

int64_t most_level(const BattleProject& project)
{
   std::shared_ptr<const battles::BattleInfo> battle = project.compile().battle;
   return battle ? record_codec::highest(battle->transfer, battles::RecordLayout::number_of(kLevel)) : kNewLevel;
}

int64_t most_steps(const BattleProject& project)
{
   const json::Object* eggs = nurseries::eggs(project);
   const std::string* role = eggs != nullptr ? eggs->text(kCounter) : nullptr;
   return role != nullptr && contains(nurseries::role_choices(project), *role) ? record::role_max(project, *role) : 0;
}

void check_species(const BattleProject& project, const std::string& species)
{
   if (!contains(project.names(kSpecies), species))
   {
      deny("no species ", battles::quote(species));
   }
}

void set_hatch(const BattleProject& project, json::Object& creature, std::optional<int64_t> steps)
{
   if (!steps)
   {
      creature.remove(kHatch);
      return;
   }

   if (nurseries::eggs(project) == nullptr)
   {
      deny("the structure states no eggs");
   }

   creature.set(kHatch, limited(*steps, 0, most_steps(project), "hatch counter"));
}

std::vector<std::string> problems(const BattleProject& project, const json::Object& creature,
                                  const std::string& where)
{
   std::vector<std::string> found;
   const std::string* species = creature.text(kSpecies);
   int64_t level = creature.integer(kLevel, 0);

   if (species == nullptr || !contains(project.names(kSpecies), *species))
   {
      found.push_back(message(where, ": unknown species ", json::repr(creature.get(kSpecies))));
   }

   if (level < 1 || level > battles::kU8Max)
   {
      found.push_back(message(where, ": level ", json::repr(creature.get(kLevel))));
   }

   if (!creature.contains(kHatch))
   {
      return found;
   }

   if (nurseries::eggs(project) == nullptr)
   {
      found.push_back(where + ": an egg, but the structure states no eggs");
      return found;
   }

   int64_t most = most_steps(project);
   int64_t steps = creature.integer(kHatch, -1);

   if (steps < 0 || steps > most)
   {
      found.push_back(message(where, ": hatch counter ", json::repr(creature.get(kHatch)), " (0-", most, ")"));
   }

   return found;
}

Bytes record(const battles::BattleInfo& battle, const json::Object& creature, int64_t missing_level)
{
   std::string species = creature.text_or(kSpecies, "");
   auto found = std::ranges::find(battle.species, species, &battles::SpeciesInfo::name);

   if (found == battle.species.end())
   {
      deny(species, ": ", battles::quote(species));
   }

   json::Object values = {{kSpeciesKey, int64_t{found->key}}, {kLevel, creature.integer(kLevel, missing_level)}};

   if (const int64_t* steps = creature.get(kHatch).integer())
   {
      if (!battle.combine.eggs)
      {
         deny(species, ": the structure has no eggs section");
      }

      const battles::EggInfo& eggs = *battle.combine.eggs;
      values.set(eggs.role_name, 1);
      values.set(eggs.counter_name, std::clamp<int64_t>(*steps, 0, eggs.counter_max));
   }

   try
   {
      return record_codec::pack(battle.transfer, values);
   }
   catch (const DocumentError& error)
   {
      deny(species, ": ", error.what());
   }
}

int64_t limited(int64_t value, int64_t lowest, int64_t highest, const std::string& what)
{
   if (value < lowest || value > highest)
   {
      deny(what, ": ", lowest, " to ", highest, " (got ", value, ")");
   }

   return value;
}

int64_t slot_of(const json::Object& creature)
{
   return creature.integer(kSlot, -1);
}

std::vector<const json::Object*> in_order(std::vector<const json::Object*> creatures)
{
   std::ranges::stable_sort(creatures, {}, [](const json::Object* one) { return slot_of(*one); });
   return creatures;
}

} // namespace jasper::battle_edits::saved_creature
