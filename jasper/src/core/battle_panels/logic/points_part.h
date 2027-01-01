/// @file
/// The table of a ruleset's calculation points.
#pragma once

#include <string>

#include "battle_panels/battle_panel.h"
#include "battle_panels/row_part.h"

namespace jasper::battle_edits::views
{

class PointsPart
{
public:
   explicit PointsPart(BattlePanel& panel);

   Node node(const BattleProject& battle);

private:
   static Cells cells(const BattleProject& battle, const std::string& name);
   void change(const std::string& name, int column, const std::string& text) const;

   BattlePanel& panel_;
   RowPart rows_;
};

/// An end of a range as it was typed: a number, or the text when it is none, which the engine's rules then refuse.
json::Value range_end(const std::string& text);

} // namespace jasper::battle_edits::views
