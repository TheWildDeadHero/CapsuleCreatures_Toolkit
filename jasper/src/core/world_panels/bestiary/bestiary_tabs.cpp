/// @file
/// See bestiary_tabs.h.
#include "world_panels/bestiary/bestiary_tabs.h"

namespace jasper::bestiary_tabs
{

std::vector<std::unique_ptr<BestiaryTab>> all(BestiaryPanel& panel)
{
   std::vector<std::unique_ptr<BestiaryTab>> made;

   for (auto* make : {entries, dexes, parameters, areas, habitat, reveal, held_items, research})
   {
      made.push_back(make(panel));
   }

   return made;
}

} // namespace jasper::bestiary_tabs
