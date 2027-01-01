/// @file
/// The rarity tiers of the habitat function: names for how large a species' share of an encounter table is.
#pragma once

#include <string>

#include "world_panels/bestiary/bestiary_tab.h"

namespace jasper
{

/// It is shown inside the Habitat tab.
class TiersView : public BestiaryTab
{
public:
   explicit TiersView(BestiaryPanel& panel);

   Node view(const Bestiary& bestiary) override;

private:
   void edit(const std::string& tier, int column, const std::string& text);
   void add();

   std::string chosen_;
};

} // namespace jasper
