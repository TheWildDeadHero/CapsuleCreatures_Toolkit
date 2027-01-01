/// @file
/// Writes a screen plan as a C++ header a game includes.
#pragma once

#include <string>

#include "assets/screens/plans/screen_plan.h"

namespace jasper::plan_export
{

/// The header; throws DocumentError when the plan has errors.
/// @param source  the plan's file name, or empty
std::string header(const ScreenPlan& plan, const std::string& source = {});

} // namespace jasper::plan_export
