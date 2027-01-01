/// @file
/// See save_nursery.h.
#include "battles/test_saves/save_nursery.h"

#include <algorithm>
#include <set>

#include "battles/entry_tools.h"
#include "battles/structure/nurseries.h"
#include "battles/test_saves/save_boxes.h"
#include "battles/test_saves/saved_creature.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "documents/document.h"

namespace jasper::battle_edits::save_nursery
{

namespace
{

using namespace saved_creature;

constexpr const char* kHeld = "nursery";
constexpr const char* kHome = "nursery";         ///< A held creature's nursery.
constexpr const char* kResult = "nursery_result";
constexpr const char* kResults = "nursery_results";

/// The name a nursery goes by: the first one's when none is stated, or nothing when it has no name.
Name home(const BattleProject& project, const Name& stated)
{
   if (stated)
   {
      return stated;
   }

   std::vector<std::string> names = nurseries::names(project);
   return names.empty() ? std::nullopt : std::optional(names.front());
}

Name stated_home(const json::Object& creature)
{
   return text_in(creature, kHome);
}

std::string called(const Name& stated)
{
   return stated ? "nursery " + *stated : "nursery";
}

void need(const BattleProject& project, const Name& name)
{
   if (nurseries::find(project, name) == nullptr)
   {
      deny("the structure states no nursery", name ? " " + battles::quote(*name) : "");
   }
}

/// The results that wait, each with the nursery's name as the save states it.
std::vector<std::pair<Name, const json::Object*>> results(const Document& save)
{
   std::vector<std::pair<Name, const json::Object*>> found;

   if (const json::Object* single = save.data().child(kResult))
   {
      found.emplace_back(std::nullopt, single);
   }

   if (const json::Object* named = save.data().child(kResults))
   {
      for (const auto& [name, value] : *named)
      {
         if (value.object() != nullptr)
         {
            found.emplace_back(name, value.object());
         }
      }
   }

   return found;
}

/// The place in the list of the creature in a slot, or -1.
int place_in_slot(const Document& save, const BattleProject& project, const Name& name, int64_t slot)
{
   const json::Array* list = save.data().array(kHeld);

   if (list == nullptr)
   {
      return -1;
   }

   return place_of_first(*list, [&](const json::Value& value)
   {
      const json::Object* one = value.object();
      return one != nullptr && one->get(kSlot) == json::Value(slot) &&
             home(project, stated_home(*one)) == home(project, name);
   });
}

void drop_result(Document& save, const BattleProject& project, const Name& name)
{
   if (home(project, std::nullopt) == home(project, name))
   {
      save.edit_data().remove(kResult);
   }

   if (json::Object* named = save.edit_data().edit_child(kResults))
   {
      named->remove(home(project, name).value_or(""));

      if (named->empty())
      {
         save.edit_data().remove(kResults);
      }
   }
}

using SeenSlots = std::set<std::pair<Name, int64_t>>;

std::vector<std::string> held_problems(const BattleProject& project, const json::Object& one, SeenSlots& seen)
{
   Name place = home(project, stated_home(one));
   std::string what = called(stated_home(one));
   std::string where = message(what, " slot ", battles::shown(one.get(kSlot)));
   int64_t count = slots(project, place);
   int64_t slot = slot_of(one);
   std::vector<std::string> found;

   if (place && !contains(nurseries::names(project), *place))
   {
      found.push_back(message(what, ": the structure states no nursery ", battles::quote(*place)));
   }

   bool is_new = seen.insert({place, slot}).second;

   if (slot < 0 || slot >= count)
   {
      found.push_back(message(what, ": slot ", json::repr(one.get(kSlot)), " (the nursery has ", count, " slots)"));
   }
   else if (!is_new)
   {
      found.push_back(message(what, ": slot ", slot, " twice"));
   }

   append(found, saved_creature::problems(project, one, where));
   int64_t gained = one.contains(kGained) ? one.integer(kGained, -1) : 0;

   if (gained < 0 || gained > UINT32_MAX)
   {
      found.push_back(message(where, ": experience gained ", json::repr(one.get(kGained))));
   }

   return found;
}

/// A nursery's number in the compiled battle.
int number_of(const battles::BattleInfo& battle, const Name& stated)
{
   if (!stated)
   {
      return 0;
   }

   int place = place_of_first(battle.combine.nurseries, [&](const battles::NurseryInfo& one)
   {
      return one.name == *stated;
   });

   if (place < 0)
   {
      deny("the test save's nursery ", battles::quote(*stated), ": the structure states none of that name");
   }

   return place;
}

} // namespace

int64_t slots(const BattleProject& project, const Name& name)
{
   std::optional<NurseryRow> row = nurseries::row(project, name);
   return row ? row->slots : 0;
}

std::vector<const json::Object*> held(const Document& save, const BattleProject& project, const Name& name)
{
   return kept(in_order(save.data().objects(kHeld)), [&](const json::Object* one)
   {
      return home(project, stated_home(*one)) == home(project, name);
   });
}

const json::Object* result(const Document& save, const BattleProject& project, const Name& name)
{
   for (const auto& [stated, one] : results(save))
   {
      if (home(project, stated) == home(project, name))
      {
         return one;
      }
   }

   return nullptr;
}

void put(Document& save, const BattleProject& project, const Name& name, int64_t slot, const LeftCreature& creature)
{
   need(project, name);
   limited(slot, 0, slots(project, name) - 1, "nursery slot");
   check_species(project, creature.species);
   limited(creature.level, 1, battles::kU8Max, "level");
   limited(creature.gained, 0, UINT32_MAX, "experience gained");

   if (place_in_slot(save, project, name, slot) >= 0)
   {
      take(save, project, name, slot);
   }

   json::Object made;
   battle_edits::put(made, kHome, nurseries::is_named(project) ? home(project, name) : std::nullopt);
   made.set(kSlot, slot);
   made.set(kSpecies, creature.species);
   made.set(kLevel, creature.level);
   battle_edits::put(made, kGained, creature.gained > 0 ? json::Value(creature.gained) : json::Value());
   save.edit_data().array_or_new(kHeld).add(std::move(made));
}

void take(Document& save, const BattleProject& project, const Name& name, int64_t slot)
{
   int place = place_in_slot(save, project, name, slot);

   if (place < 0)
   {
      deny("nursery slot ", slot, " is empty");
   }

   json::Array* list = save.edit_data().edit_array(kHeld);
   list->remove_at(static_cast<size_t>(place));

   if (list->empty())
   {
      save.edit_data().remove(kHeld);
   }
}

void set_result(Document& save, const BattleProject& project, const Name& name,
                const std::optional<std::string>& species, std::optional<int64_t> hatch)
{
   json::Object made;

   if (species)
   {
      need(project, name);
      check_species(project, *species);
      made = {{kSpecies, *species}, {kLevel, 1}};
      set_hatch(project, made, hatch);
   }

   drop_result(save, project, name);

   if (!species)
   {
      return;
   }

   if (nurseries::is_named(project))
   {
      save.edit_data().child_or_new(kResults).set(*home(project, name), std::move(made));
   }
   else
   {
      save.edit_data().set(kResult, std::move(made));
   }
}

std::vector<std::string> problems(const Document& save, const BattleProject& project)
{
   std::vector<std::string> found;
   std::vector<const json::Object*> held = in_order(save.data().objects(kHeld));
   std::vector<std::pair<Name, const json::Object*>> waiting = results(save);

   if (!(held.empty() && waiting.empty()) && nurseries::find(project) == nullptr)
   {
      found.push_back("nursery records, but the structure states no nursery");
   }

   SeenSlots seen;

   for (const json::Object* one : held)
   {
      append(found, held_problems(project, *one, seen));
   }

   std::set<Name> homes;

   for (const auto& [name, one] : waiting)
   {
      Name place = home(project, name);
      std::string what = called(name) + " result";
      bool is_new = homes.insert(place).second;

      if (place && !contains(nurseries::names(project), *place))
      {
         found.push_back(message(what, ": the structure states no nursery ", battles::quote(*place)));
      }
      else if (!is_new)
      {
         found.push_back(what + ": twice");
      }

      append(found, saved_creature::problems(project, *one, what));
   }

   for (const json::Object* one : save_boxes::of(save))
   {
      if (one->contains(kHatch))
      {
         append(found, saved_creature::problems(project, *one,
                                                message("boxes: slot ", battles::shown(one->get(kSlot)))));
      }
   }

   return found;
}

std::map<int, NurseryRecords> records(const Document& save, const battles::BattleInfo& battle)
{
   std::map<int, NurseryRecords> made;

   for (const json::Object* one : in_order(save.data().objects(kHeld)))
   {
      made[number_of(battle, stated_home(*one))].held[slot_of(*one)] = {
         one->integer(kLevel, 0), one->integer(kGained, 0), record(battle, *one, 1)};
   }

   for (const auto& [name, one] : results(save))
   {
      made[number_of(battle, name)].result = record(battle, *one, 1);
   }

   return made;
}

} // namespace jasper::battle_edits::save_nursery
