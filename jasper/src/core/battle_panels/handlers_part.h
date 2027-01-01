/// @file
/// The point handlers of a move, a passive or another entry: what it does at the points of the ruleset.
#pragma once

#include <optional>
#include <string>

#include "battle_panels/row_part.h"

namespace jasper::battle_edits::views
{

class HandlersPart
{
public:
   /// @param panel  the panel it is in, which must outlive it
   /// @param list   the list of the entries, such as "moves"
   HandlersPart(BattlePanel& panel, std::string list);

   Node node(const BattleProject& battle, const std::string& name);

private:
   void change(const std::string& name, int row, const std::optional<std::string>& point,
               const std::optional<std::string>& code) const;

   BattlePanel& panel_;
   std::string list_;
   RowPart rows_;
};

} // namespace jasper::battle_edits::views
