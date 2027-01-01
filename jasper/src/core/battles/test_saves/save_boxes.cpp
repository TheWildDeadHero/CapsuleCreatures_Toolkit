/// @file
/// See save_boxes.h.
#include "battles/test_saves/save_boxes.h"

#include <algorithm>
#include <set>

#include "battles/entry_tools.h"
#include "battles/structure/storage.h"
#include "battles/test_saves/saved_creature.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "documents/document.h"

namespace jasper::battle_edits::save_boxes
{

namespace
{

using namespace saved_creature;

constexpr const char* kBoxes = "boxes";
constexpr const char* kCurrent = "current_box";

/// The place in the list of the creature in a slot; throws DocumentError for an empty one.
int place_in_slot(const Document& save, int64_t slot)
{
   const json::Array* boxes = save.data().array(kBoxes);
   int place = boxes == nullptr ? -1 : place_of_first(*boxes, [&](const json::Value& one)
   {
      return one.object() != nullptr && slot_of(*one.object()) == slot;
   });

   if (place < 0)
   {
      deny("storage slot ", slot, " is empty");
   }

   return place;
}

std::optional<int64_t> first_free(const std::set<int64_t>& used, int64_t from, int64_t end)
{
   for (int64_t at = from; at < end; at++)
   {
      if (!used.contains(at))
      {
         return at;
      }
   }

   return std::nullopt;
}

} // namespace

std::vector<const json::Object*> of(const Document& save)
{
   return in_order(save.data().objects(kBoxes));
}

int64_t current(const Document& save)
{
   return save.data().integer(kCurrent, 0);
}

void put(Document& save, const BattleProject& project, const std::string& species, int64_t level)
{
   auto [count, size] = storage::sizes(project);
   int64_t slots = count * size;

   if (slots == 0)
   {
      deny("the structure states no storage boxes");
   }

   check_species(project, species);

   if (level < 1)
   {
      deny("a level is 1 or more (got ", level, ")");
   }

   std::set<int64_t> used;

   for (const json::Object* one : of(save))
   {
      used.insert(slot_of(*one));
   }

   int64_t box = std::min(current(save), std::max<int64_t>(0, count - 1));
   std::optional<int64_t> slot = first_free(used, box * size, (box + 1) * size);
   slot = slot ? slot : first_free(used, 0, slots);

   if (!slot)
   {
      deny("every box is full (", slots, " slots)");
   }

   save.edit_data().array_or_new(kBoxes).add(json::Object{{kSlot, *slot}, {kSpecies, species}, {kLevel, level}});
}

void remove(Document& save, int64_t slot)
{
   int place = place_in_slot(save, slot);
   save.edit_data().edit_array(kBoxes)->remove_at(static_cast<size_t>(place));
}

void set_egg(Document& save, const BattleProject& project, int64_t slot, std::optional<int64_t> steps)
{
   int place = place_in_slot(save, slot);
   set_hatch(project, *edit_object_at(*save.edit_data().edit_array(kBoxes), place), steps);
}

void set_current(Document& save, const BattleProject& project, int64_t box)
{
   int64_t count = storage::sizes(project).first;

   if (box < 0 || box >= std::max<int64_t>(1, count))
   {
      deny("no box ", box, " (", count, " boxes)");
   }

   battle_edits::put(save.edit_data(), kCurrent, box == 0 ? json::Value() : json::Value(box));
}

std::vector<std::string> problems(const Document& save, const BattleProject& project)
{
   auto [count, size] = storage::sizes(project);
   std::vector<const json::Object*> boxed = of(save);

   if (!boxed.empty() && count * size == 0)
   {
      return {message(boxed.size(), " boxed creature(s), but the structure states no storage boxes")};
   }

   std::vector<std::string> found;
   std::set<int64_t> seen;
   std::vector<std::string> species = project.names(kSpecies);

   for (const json::Object* one : boxed)
   {
      int64_t slot = slot_of(*one);
      const std::string* name = one->text(kSpecies);
      std::string where = message("boxes: slot ", battles::shown(one->get(kSlot)));

      if (slot < 0 || slot >= count * size)
      {
         found.push_back(message("boxes: slot ", json::repr(one->get(kSlot)), " (the boxes have ", count * size,
                                 " slots)"));
      }
      else if (!seen.insert(slot).second)
      {
         found.push_back(where + " twice");
      }

      if (name == nullptr || !contains(species, *name))
      {
         found.push_back(message(where, ": unknown species ", json::repr(one->get(kSpecies))));
      }

      if (one->integer(kLevel, 0) < 1)
      {
         found.push_back(message(where, ": level ", json::repr(one->get(kLevel))));
      }
   }

   if (int64_t box = current(save); box != 0 && (box < 0 || box >= count))
   {
      found.push_back(message("current box ", box, " (", count, " boxes)"));
   }

   return found;
}

std::map<int64_t, Bytes> records(const Document& save, const battles::BattleInfo& battle)
{
   std::map<int64_t, Bytes> made;

   for (const json::Object* one : of(save))
   {
      try
      {
         made[slot_of(*one)] = record(battle, *one, 1);
      }
      catch (const DocumentError& error)
      {
         deny("boxes: slot ", slot_of(*one), ": ", error.what());
      }
   }

   return made;
}

} // namespace jasper::battle_edits::save_boxes
