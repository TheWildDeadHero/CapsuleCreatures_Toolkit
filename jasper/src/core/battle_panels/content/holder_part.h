/// @file
/// The list of the passives or of the items, and what both have: their logic.
#pragma once

#include <string>

#include "battle_panels/entry_part.h"
#include "battle_panels/handlers_part.h"

namespace jasper::battle_edits::views
{

class HolderPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   /// @param list   battle_kinds::kPassives or kItems
   HolderPart(BattlePanel& panel, const std::string& list);

   EntryPart& entries();

   /// What both kinds show of an entry.
   Node form(const BattleProject& battle, const std::string& name);

private:
   BattlePanel& panel_;
   std::string list_;
   HandlersPart handlers_;
   EntryPart entries_;
};

} // namespace jasper::battle_edits::views
