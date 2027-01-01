/// @file
/// Checks a screen plan as the engine would run it.
#pragma once

#include <string>
#include <vector>

#include "assets/asset_checks.h"
#include "assets/screens/plans/screen_plan.h"
#include "documents/document.h"

namespace jasper
{

/// Something a check of a plan found.
struct PlanProblem
{
   bool is_error;         ///< Whether the plan cannot work; otherwise it is a warning.
   std::string where;     ///< The part of the plan.
   std::string message;   ///< What is wrong.

   /// The problem in one line.
   std::string text() const;
};

using PlanProblems = std::vector<PlanProblem>;

namespace plan_checks
{

/// What is wrong with a plan alone, errors first.
PlanProblems check(const ScreenPlan& plan);

/// What is wrong with a plan and its assets, errors first.
/// @param is_later  whether the layers the screen applies later count
PlanProblems check(const ScreenPlan& plan, const Document& manifest, const AssetRules& rules, bool is_later = false);

} // namespace plan_checks

} // namespace jasper
