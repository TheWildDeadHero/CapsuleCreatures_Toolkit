/// @file
/// Checks a screen plan against the assets it names and the memory they need.
#pragma once

#include "assets/screens/plans/plan_assets.h"
#include "assets/screens/plans/plan_checks.h"
#include "assets/screens/plans/plan_memory.h"
#include "assets/screens/plans/screen_plan.h"

namespace jasper::plan_asset_checks
{

/// What is wrong, in the order of the plan's parts.
/// @param memory  where the plan's assets go
PlanProblems check(const ScreenPlan& plan, PlanAssets& assets, const PlanMemory& memory);

} // namespace jasper::plan_asset_checks
