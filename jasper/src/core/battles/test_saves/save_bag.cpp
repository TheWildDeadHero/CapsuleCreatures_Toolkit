/// @file
/// See save_bag.h.
#include "battles/test_saves/save_bag.h"

#include <algorithm>

#include "battles/content/inventory.h"
#include "battles/entry_tools.h"
#include "battles/structure/pockets.h"
#include "collections.h"
#include "compilers/battles/checks.h"
#include "documents/document.h"

namespace jasper::battle_edits::save_bag
{

namespace
{

constexpr const char* kPockets = "pockets";

/// The place of an item's slot in a pocket, or -1.
int slot_with(const json::Array& slots, const std::string& item)
{
   return place_of_first(slots, [&](const json::Value& one)
   {
      return one.object() != nullptr && one.object()->get(kItem).is(item);
   });
}

int64_t count_in(const json::Array& slots, int place)
{
   return slots[static_cast<size_t>(place)].object()->integer(kCount, 0);
}

} // namespace

std::vector<std::pair<std::string, std::vector<const json::Object*>>> of(const Document& save)
{
   std::vector<std::pair<std::string, std::vector<const json::Object*>>> found;

   if (const json::Object* pockets = save.data().child(kPockets))
   {
      for (const auto& [name, slots] : *pockets)
      {
         if (slots.array() != nullptr)
         {
            found.emplace_back(name, slots.array()->objects());
         }
      }
   }

   return found;
}

void put(Document& save, const BattleProject& project, const std::string& item, int64_t count)
{
   std::optional<std::string> pocket = inventory::fields_of(project, item).pocket;

   if (!pocket)
   {
      deny(battles::quote(item), " has no pocket (it cannot go into the bag)");
   }

   if (count < 1)
   {
      deny("a count is 1 or more (got ", count, ")");
   }

   std::vector<PocketRow> rows = pockets::rows(project);
   auto row = std::ranges::find(rows, *pocket, &PocketRow::name);

   if (row == rows.end())
   {
      deny("no pocket ", battles::quote(*pocket));
   }

   json::Array& slots = save.edit_data().child_or_new(kPockets).array_or_new(*pocket);
   int slot = slot_with(slots, item);
   int64_t held = slot >= 0 ? count_in(slots, slot) : 0;

   if (held + count > row->quantity_max)
   {
      deny(*pocket, " holds at most ", row->quantity_max, " of one item");
   }

   if (slot >= 0)
   {
      edit_object_at(slots, slot)->set(kCount, held + count);
      return;
   }

   if (static_cast<int64_t>(slots.size()) >= row->capacity)
   {
      deny(*pocket, " is full (", row->capacity, " slots)");
   }

   slots.add(json::Object{{kItem, item}, {kCount, count}});
}

void take(Document& save, const std::string& item, int64_t count)
{
   const json::Object* pockets = save.data().child(kPockets);

   for (const std::string& name : pockets != nullptr ? pockets->keys() : std::vector<std::string>())
   {
      json::Array* slots = save.edit_data().edit_child(kPockets)->edit_array(name);
      int slot = slots != nullptr ? slot_with(*slots, item) : -1;

      if (slot < 0)
      {
         continue;
      }

      int64_t left = count_in(*slots, slot) - count;

      if (left < 0)
      {
         deny("the save holds ", count_in(*slots, slot), " ", item);
      }

      if (left == 0)
      {
         slots->remove_at(static_cast<size_t>(slot));
      }
      else
      {
         edit_object_at(*slots, slot)->set(kCount, left);
      }

      return;
   }

   deny("the save holds no ", battles::quote(item));
}

std::vector<std::string> problems(const Document& save, const BattleProject& project)
{
   std::vector<std::string> found;
   std::vector<std::string> items = project.names("items");
   std::vector<PocketRow> rows = pockets::rows(project);

   for (const auto& [pocket, slots] : of(save))
   {
      auto row = std::ranges::find(rows, pocket, &PocketRow::name);

      if (row == rows.end())
      {
         found.push_back("no pocket " + battles::quote(pocket));
         continue;
      }

      if (static_cast<int64_t>(slots.size()) > row->capacity)
      {
         found.push_back(message(pocket, ": ", slots.size(), " items, ", row->capacity, " slots"));
      }

      for (const json::Object* slot : slots)
      {
         const std::string* item = slot->text(kItem);
         int64_t count = slot->integer(kCount, 0);

         if (item == nullptr || !contains(items, *item))
         {
            found.push_back(message(pocket, ": unknown item ", json::repr(slot->get(kItem))));
         }
         else if (std::optional<std::string> home = inventory::fields_of(project, *item).pocket; home != pocket)
         {
            found.push_back(message(pocket, ": ", *item, " belongs in ", home.value_or("no pocket")));
         }

         if (count < 1 || count > row->quantity_max)
         {
            found.push_back(message(pocket, ": ", battles::shown(slot->get(kItem)), " x",
                                    battles::shown(slot->get(kCount)), " (1-", row->quantity_max, ")"));
         }
      }
   }

   return found;
}

} // namespace jasper::battle_edits::save_bag
