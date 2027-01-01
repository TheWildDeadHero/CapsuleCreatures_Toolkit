/// @file
/// See passive_slots.h.
#include "battles/structure/passive_slots.h"

#include <algorithm>
#include <functional>

#include "battles/battle_kinds.h"
#include "battles/bench/scenario_files.h"
#include "battles/structure/guarded.h"
#include "battles/structure/record.h"
#include "battles/targets.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "compilers/battles/species_compiler.h"
#include "text.h"

namespace jasper::battle_edits::passive_slots
{

namespace
{

constexpr const char* kRolled = "rolled";
constexpr const char* kPassives = "passives";
constexpr const char* kMember = "passive";
constexpr const char* kMembers = "members";
constexpr const char* kSelector = "passive_selector";
constexpr const char* kUsual = "passive";

int limit(const BattleProject& project)
{
   return targets::least(project.targets(), &battles::PlatformLimits::max_passive_slots);
}

/// The place of a slot; throws DocumentError without it.
int needed(const BattleProject& project, const std::string& name)
{
   std::vector<std::string> all = names(project);
   int place = index_of(all, name);

   if (place < 0)
   {
      deny("no passive slot ", json::repr(name), " (slots: ", join(all, ", "), ")");
   }

   return place;
}

std::string check_name(const BattleProject& project, const std::string& name,
                       const std::optional<std::string>& current = std::nullopt)
{
   std::string given = trimmed(name);

   if (!battles::is_identifier(given))
   {
      deny("a passive slot's name is a lower-case identifier (got ", json::repr(name), ")");
   }

   if (given != current && contains(names(project), given))
   {
      deny("there is already a passive slot ", json::repr(given));
   }

   return given;
}

void change(const BattleProject& project, const std::function<void()>& change)
{
   guarded(project, change, [&]
   {
      battles::species_compiler::compile_slots(project.structure().data().get(kKey), limit(project), "structure");
   });
}

json::Array& live(const BattleProject& project)
{
   json::Object& data = project.structure().edit_data();

   if (data.array(kKey) == nullptr)
   {
      json::Array made;
      made.add(json::Object{{kName, kUsual}, {kRolled, true}});
      data.set(kKey, std::move(made));
   }

   return *data.edit_array(kKey);
}

/// Changes the list of passives of each creature that has one, then takes the empty places at its end away.
void each_species(const BattleProject& project, const std::function<void(json::Array&)>& change)
{
   for (json::Object* one : edit_objects(project.battle().edit_data(), battle_kinds::kSpecies))
   {
      if (json::Array* list = one->edit_array(kPassives))
      {
         change(*list);
      }
   }
}

void trim(json::Array& passives)
{
   while (!passives.empty() && passives[passives.size() - 1].is_null())
   {
      passives.remove_at(passives.size() - 1);
   }
}

void each_member(const BattleProject& project, const std::function<void(json::Object&)>& change)
{
   for (json::Object* party : edit_objects(project.battle().edit_data(), battle_kinds::kParties))
   {
      for (json::Object* member : edit_objects(*party, kMembers))
      {
         change(*member);
      }
   }
}

/// The slot a member has, by name or number.
std::optional<int> slot_of(const json::Object& member, const std::vector<std::string>& names)
{
   json::Value given = member.get(kMember, 0);

   if (given.text() != nullptr)
   {
      int place = index_of(names, *given.text());
      return place >= 0 ? std::optional(place) : std::nullopt;
   }

   bool is_there = given.integer() != nullptr && *given.integer() >= 0 && *given.integer() < count_of(names);
   return is_there ? std::optional(static_cast<int>(*given.integer())) : std::nullopt;
}

/// Moves the numbers of slots in the parties and the scenarios. @param moved  the new number, or nothing
void follow(const BattleProject& project, const std::function<std::optional<int>(int)>& moved,
            const std::string& label)
{
   std::vector<std::string> all = names(project);
   each_member(project, [&](json::Object& member)
   {
      if (const int64_t* number = member.get(kMember).integer())
      {
         std::optional<int> slot = moved(static_cast<int>(*number));
         put(member, kMember, slot);
      }
      else if (member.text(kMember) != nullptr && !contains(all, *member.text(kMember)))
      {
         member.remove(kMember);
      }
   });
   scenario_files::follow_slots(project, moved, label);
}

} // namespace

bool is_stated(const BattleProject& project)
{
   return project.structure().data().contains(kKey);
}

std::vector<std::string> names(const BattleProject& project)
{
   const json::Object& data = project.structure().data();
   return data.array(kKey) == nullptr ? std::vector<std::string>{kUsual} : battle_edits::names(data, kKey);
}

std::vector<PassiveSlotRow> rows(const BattleProject& project)
{
   std::vector<std::string> all = names(project);
   std::vector<int> species(all.size());
   std::vector<int> members(all.size());

   for (const json::Object* one : project.battle().data().objects(battle_kinds::kSpecies))
   {
      const json::Array* list = one->array(kPassives);

      for (size_t i = 0; list != nullptr && i < std::min(list->size(), all.size()); i++)
      {
         species[i] += (*list)[i].is_null() ? 0 : 1;
      }
   }

   for (const json::Object* party : project.battle().data().objects(battle_kinds::kParties))
   {
      for (const json::Object* member : party->objects(kMembers))
      {
         if (std::optional<int> slot = slot_of(*member, all))
         {
            members[static_cast<size_t>(*slot)]++;
         }
      }
   }

   std::vector<PassiveSlotRow> found;

   for (size_t i = 0; i < all.size(); i++)
   {
      const json::Object* given = named(project.structure().data(), kKey, all[i]);
      bool is_rolled = given == nullptr || !(given->get(kRolled) == json::Value(false));
      found.push_back({static_cast<int>(i), all[i], is_rolled, species[i], members[i]});
   }

   return found;
}

std::optional<int64_t> selector_max(const BattleProject& project)
{
   return contains(record::role_names(project), kSelector) ? std::optional(record::role_max(project, kSelector))
                                                           : std::nullopt;
}

std::vector<std::string> users(const BattleProject& project, const std::string& name)
{
   auto place = static_cast<size_t>(needed(project, name));
   std::vector<std::string> all = names(project);
   std::vector<std::string> found;

   for (const json::Object* one : project.battle().data().objects(battle_kinds::kSpecies))
   {
      const json::Array* list = one->array(kPassives);

      if (list != nullptr && list->size() > place && !(*list)[place].is_null())
      {
         found.push_back("species " + battles::shown(one->get(kName)));
      }
   }

   for (const json::Object* party : project.battle().data().objects(battle_kinds::kParties))
   {
      std::vector<const json::Object*> members = party->objects(kMembers);

      for (size_t i = 0; i < members.size(); i++)
      {
         if (members[i]->contains(kMember) && slot_of(*members[i], all) == static_cast<int>(place))
         {
            found.push_back(message("party ", battles::shown(party->get(kName)), " member ", i));
         }
      }
   }

   return found;
}

void add(const BattleProject& project, const std::string& name, bool is_rolled, std::optional<int> at)
{
   std::string given = check_name(project, name);
   int count = count_of(names(project));
   int most = limit(project);

   if (count >= most)
   {
      deny("at most ", most, " passive slots (the engine's limit on every target)");
   }

   int place = std::clamp(at.value_or(count), 0, count);
   change(project, [&]
   {
      json::Object entry = {{kName, given}};
      put(entry, kRolled, is_rolled ? json::Value() : json::Value(false));
      each_species(project, [&](json::Array& list)
      {
         if (static_cast<int>(list.size()) > place)
         {
            insert_entry(list, {}, place);
            trim(list);
         }
      });
      follow(project, [&](int slot) { return slot >= place ? slot + 1 : slot; }, "Add passive slot");
      insert_entry(live(project), entry, place);
   });
}

std::vector<std::string> remove(const BattleProject& project, const std::string& name)
{
   int place = needed(project, name);

   if (names(project).size() <= 1)
   {
      deny("a structure has at least one passive slot");
   }

   std::vector<std::string> lost = users(project, name);
   change(project, [&]
   {
      each_species(project, [&](json::Array& list)
      {
         if (static_cast<int>(list.size()) > place)
         {
            list.remove_at(static_cast<size_t>(place));
            trim(list);
         }
      });
      json::Array& list = live(project);
      list.remove_at(static_cast<size_t>(place_of_named(list, name)));
      auto moved = [&](int slot)
      {
         return slot == place ? std::nullopt : std::optional(slot > place ? slot - 1 : slot);
      };
      follow(project, moved, "Remove passive slot");
   });
   return lost;
}

void rename(const BattleProject& project, const std::string& old, const std::string& name)
{
   needed(project, old);
   std::string now = check_name(project, name, old);

   if (now == old)
   {
      return;
   }

   change(project, [&]
   {
      each_member(project, [&](json::Object& member)
      {
         if (member.get(kMember).is(old))
         {
            member.set(kMember, now);
         }
      });
      json::Array& list = live(project);
      edit_object_at(list, place_of_named(list, old))->set(kName, now);
   });
}

void move(const BattleProject& project, const std::string& name, int by)
{
   int from = needed(project, name);
   int to = from + by;

   if (to < 0 || to >= count_of(names(project)))
   {
      return;
   }

   auto swap = [&](json::Array& list)
   {
      std::vector<json::Value>& all = list.edit_all();
      std::swap(all[static_cast<size_t>(from)], all[static_cast<size_t>(to)]);
   };
   change(project, [&]
   {
      each_species(project, [&](json::Array& list)
      {
         while (static_cast<int>(list.size()) <= std::max(from, to))
         {
            list.add({});
         }

         swap(list);
         trim(list);
      });
      swap(live(project));
      follow(project, [&](int slot) { return slot == from ? to : slot == to ? from : slot; }, "Move passive slot");
   });
}

void set_rolled(const BattleProject& project, const std::string& name, bool is_rolled)
{
   int place = needed(project, name);
   change(project, [&]
   {
      put(*edit_object_at(live(project), place), kRolled, is_rolled ? json::Value() : json::Value(false));
   });
}

std::optional<std::string> saved_records_warning(const BattleProject& project, const std::string& name,
                                                 std::optional<int> by)
{
   if (!selector_max(project))
   {
      return std::nullopt;
   }

   std::vector<std::string> all = names(project);
   int place = needed(project, name);
   std::string keep = message("Saved creature records keep the slot number their ", kSelector,
                              " role holds (the data's numbers follow, saved games do not)");

   if (!by)
   {
      std::vector<std::string> shifted;

      for (int i = place; i < count_of(all) - 1; i++)
      {
         shifted.push_back(message("those of ", json::repr(at(all, i)), " the passive of ",
                                   json::repr(at(all, i + 1))));
      }

      shifted.push_back(message("those of ", json::repr(all.back()), " (number ", count_of(all) - 1,
                                ", then no slot) the first filled rolled slot's passive"));
      return message(keep, ": after the removal saved creatures get another passive: ", join(shifted, "; "), ".");
   }

   int to = place + *by;

   if (to < 0 || to >= count_of(all))
   {
      return std::nullopt;
   }

   std::string other = json::repr(at(all, to));
   return message(keep, ": after the move saved creatures of slot ", place, " (", json::repr(name),
                  ") get the passive of ", other, " and those of slot ", to, " (", other, ") the passive of ",
                  json::repr(name), ".");
}

std::string budget(const BattleProject& project)
{
   int count = count_of(names(project));
   std::string text = message(count, "/", limit(project), " passive slots (", join(project.targets(), ", "), ")");
   std::optional<int64_t> top = selector_max(project);

   if (!top)
   {
      return message(text, "; the record has no ", kSelector, " role (every creature has the first slot)");
   }

   return message(text, "; ", kSelector, " holds 0-", *top,
                  count - 1 <= *top ? "" : message(": too narrow for slot ", count - 1));
}

} // namespace jasper::battle_edits::passive_slots
