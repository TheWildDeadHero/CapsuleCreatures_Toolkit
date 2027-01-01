/// @file
/// The rules of one kind in an AI profile.
#pragma once

#include <optional>
#include <string>

#include "battle_panels/battle_panel.h"
#include "battle_panels/row_part.h"
#include "battles/content/ai_edits.h"

namespace jasper::battle_edits::views
{

class AiRulesPart
{
public:
   /// @param list  one of ai_edits::lists()
   AiRulesPart(BattlePanel& panel, std::string list, std::string title);

   Node node(const BattleProject& battle, const std::string& profile);

private:
   void add(const std::string& profile, std::optional<int> now);

   /// What the chosen rule is made of.
   Node form(const BattleProject& battle, const std::string& profile, const AiRuleRow& rule) const;

   BattlePanel& panel_;
   std::string list_;
   std::string title_;
   RowPart rows_;
   std::string kind_;   ///< The kind of rule to add.
};

} // namespace jasper::battle_edits::views
