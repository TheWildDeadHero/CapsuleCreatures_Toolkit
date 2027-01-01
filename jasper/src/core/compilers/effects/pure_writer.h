/// @file
/// Writes the point handlers as C++, for the engine's calculations.
#pragma once

#include <string>
#include <vector>

#include "compilers/effects/effect_program.h"

namespace jasper::effects
{

/// @param name  the function that runs a handler by its number
std::string write_points(const std::vector<PointFunction>& points, const std::string& name = "point_handler");

} // namespace jasper::effects
