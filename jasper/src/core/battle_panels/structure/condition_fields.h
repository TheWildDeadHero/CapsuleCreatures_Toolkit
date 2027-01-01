/// @file
/// The fields of a condition's record.
#pragma once

#include <string>

#include "battle_panels/battle_panel.h"
#include "battles/battle_project.h"

namespace jasper::battle_edits::views::condition_fields
{

/// A control for each field the condition's kind has.
Node node(BattlePanel& panel, const BattleProject& battle, const std::string& kind, const std::string& name);

} // namespace jasper::battle_edits::views::condition_fields
