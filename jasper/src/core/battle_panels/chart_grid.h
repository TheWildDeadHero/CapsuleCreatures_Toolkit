/// @file
/// The type chart as a grid: rows attack, columns defend.
#pragma once

#include <optional>
#include <string>

#include "battle_panels/battle_panel.h"
#include "battles/structure/chart.h"

namespace jasper::battle_edits::views
{

class ChartGrid
{
public:
   /// @param panel  the panel it is in, which must outlive it
   explicit ChartGrid(BattlePanel& panel);

   Node node(const BattleProject& battle);

   /// The color of a tier's cells: its own, or one for its kind and factor; nothing for a neutral one.
   static std::optional<Rgb> shade_of(const TierRow& tier);

private:
   Node grid(const BattleProject& battle) const;
   void click(const std::string& attacker, const std::string& defender) const;

   BattlePanel& panel_;
   std::string brush_;   ///< What a click sets: a tier, or the one beside the cell's.
};

} // namespace jasper::battle_edits::views
