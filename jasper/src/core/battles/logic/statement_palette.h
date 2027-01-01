/// @file
/// Statements of effect logic to start from, by what they are for.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct StatementTemplate
{
   std::string group;
   std::string label;
   std::optional<std::string> text;   ///< Its source; nothing when the battle has no name it needs.
};

namespace statement_palette
{

/// Every statement, with names of the battle in it.
std::vector<StatementTemplate> all(const BattleProject& project);

} // namespace statement_palette

} // namespace jasper::battle_edits
