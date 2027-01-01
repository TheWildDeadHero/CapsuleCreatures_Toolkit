/// @file
/// Checks all effect logic of a battle together, and tells what its programs need.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/logic/logic_source.h"
#include "battles/logic/node_path.h"
#include "compilers/rulesets/formula_node.h"

namespace jasper::battle_edits
{

/// What one handler's program uses of the engine's effect machine.
struct HandlerBudget
{
   int index;          ///< Its place among the owner's handlers.
   int stack;
   int events;
   int events_limit;
   bool draws;
   bool yields;
   bool asks;
   int locals;
};

namespace logic_check
{

/// What is wrong with the logic, in the order of the sources.
const std::vector<LogicProblem>& problems(const BattleProject& project);

/// What the handlers of an owner use; nothing while some logic doesn't compile.
std::optional<std::vector<HandlerBudget>> budgets(const BattleProject& project, const std::string& owner);

/// The range of an expression of an owner's tree, or nothing when it has none.
/// @param path  the expression's path in the tree
/// @param text  another expression to put there first
std::optional<Bounds> range(const BattleProject& project, const json::Object& tree, const NodePath& path,
                            const std::optional<std::string>& text = std::nullopt);

} // namespace logic_check

} // namespace jasper::battle_edits
