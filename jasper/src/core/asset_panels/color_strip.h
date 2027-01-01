/// @file
/// The colors of a palette side by side, to click on.
#pragma once

#include <functional>
#include <vector>

#include "compilers/colors.h"
#include "panels/node.h"

namespace jasper
{

/// A square for each color.
/// @param click  gets the place of a color the user clicks; may be empty
Node color_strip(const std::vector<Rgb>& colors, std::function<void(size_t place)> click);

} // namespace jasper
