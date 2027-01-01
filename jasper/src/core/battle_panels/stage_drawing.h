/// @file
/// A small picture of where battlers and presenters stand on the screen.
#pragma once

#include <cstdint>
#include <utility>
#include <vector>

#include "compilers/colors.h"
#include "compilers/images.h"

namespace jasper::battle_edits::views::stage_drawing
{

using Places = std::vector<std::pair<int64_t, int64_t>>;

/// A part of a picture, which may reach over its edges.
struct Area
{
   int left;
   int top;
   int w;
   int h;
};

/// The screen with a box for each battler and a mark for each stand.
PixelImage of(const Places& layout, const Places& stands);

/// Mixes a color into an area.
/// @param weight  from 0 (nothing) to presenter_previews::kOpaque (the color alone)
void fill(PixelImage& image, const Area& area, Rgb color, int weight);

} // namespace jasper::battle_edits::views::stage_drawing
