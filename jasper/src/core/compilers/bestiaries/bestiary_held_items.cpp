/// @file
/// See bestiary_held_items.h.
#include "compilers/bestiaries/bestiary_held_items.h"

#include <map>

#include "collections.h"
#include "compilers/battles/unowned_items.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/manifests.h"

namespace jasper::bestiaries
{

HeldItems HeldItems::read(const Species& battle, const std::vector<Entry>& entries, const std::string& where)
{
   HeldItems made = {.out_of = 1, .entries = std::vector<std::vector<EntryItem>>(entries.size())};
   std::optional<battles::UnownedItems> held =
      battles::UnownedItems::read(battle.battle(), battle.file(), "structure");

   if (!held)
   {
      return made;
   }

   std::map<uint32_t, std::vector<battles::UnownedItem>> by_key;

   for (const auto& [name, items] : held->by_species)
   {
      by_key[manifests::asset_key(kSpecies, name, kSpecies)] = items;
   }

   std::vector<std::string> names = mapped(battle.battle().objects("items"), [](const json::Object* item)
   {
      return item->text_or(kName, "");
   });
   size_t records = 0;
   made.out_of = held->out_of;

   for (size_t i = 0; i < entries.size(); i++)
   {
      if (!entries[i].species)
      {
         continue;
      }

      auto items = by_key.find(manifests::asset_key(kSpecies, *entries[i].species, "entry species"));

      if (items != by_key.end())
      {
         made.entries[i] = mapped(items->second, [&](const battles::UnownedItem& one)
         {
            return EntryItem{at(names, one.item - 1), one.item, one.share, one.chance};
         });
         records += made.entries[i].size();
      }
   }

   if (records > kMaxRecords)
   {
      refuse(where, ": ", records, " held item records; at most ", kMaxRecords);
   }

   return made;
}

} // namespace jasper::bestiaries
