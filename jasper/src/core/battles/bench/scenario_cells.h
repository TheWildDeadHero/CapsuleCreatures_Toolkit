/// @file
/// The parties, members and starting values of a scenario as the texts of a table.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battle_edits
{

/// How a cell writes its value.
enum class CellForm
{
   Number,
   Name,      ///< "-" for null.
   Names,     ///< With commas between them.
   Stages,    ///< "attack +2, defense -1"
   Counts,    ///< "confused 2"
   Pools,     ///< "pp 5/5/5/5, energy 3"
};

struct ScenarioColumn
{
   std::string key;
   std::string title;
   CellForm form;
};

namespace scenario_cells
{

const std::vector<ScenarioColumn>& parties();
const std::vector<ScenarioColumn>& members();
const std::vector<ScenarioColumn>& pokes();

/// A row's cells.
std::vector<std::string> texts(const json::Object& row, const std::vector<ScenarioColumn>& columns);

/// The row that cells say; throws DocumentError.
/// @param old  the row before, whose keys without a column are kept
json::Object row(const std::vector<std::string>& texts, const std::vector<ScenarioColumn>& columns,
                 const json::Object& old = {});

} // namespace scenario_cells

} // namespace jasper::battle_edits
