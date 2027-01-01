/// @file
/// The damage calculator: a hit of one creature on another, step by step.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battle_panels/battle_panel.h"
#include "battles/previews/damage_trace.h"

namespace jasper::battle_edits::views
{

class DamagePart
{
public:
   explicit DamagePart(BattlePanel& panel);

   Node node(const BattleProject& battle);

private:
   /// Changes what is tried until everything in it is something the battle has.
   void fit(const BattleProject& battle, const battles::BattleInfo& compiled, const std::vector<std::string>& moves);

   Node choices(const BattleProject& battle, const battles::BattleInfo& compiled,
                const std::vector<std::string>& moves);
   void add_numbers(const BattleProject& battle, const battles::BattleInfo& compiled, std::vector<Node>& parts);
   Node result(const BattleProject& battle) const;

   /// @name Fields that keep what they get and show the panel again
   ///@{
   template <typename T>
   std::function<void(const T&)> keep(T& kept) const
   {
      return [this, &kept](const T& value)
      {
         kept = value;
         panel_.refresh();
      };
   }

   Node number(const std::string& label, int64_t& kept, Bounds range) const;

   /// A number both creatures have.
   Node shared(const std::string& label, int64_t BattlerChoice::*kept, int64_t most);

   /// Several conditions are possible, but one is offered.
   Node condition(const std::string& label, const std::vector<std::string>& names,
                  std::vector<std::string>& kept) const;
   ///@}

   BattlePanel& panel_;
   HitChoice hit_;
};

} // namespace jasper::battle_edits::views
