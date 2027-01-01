/// @file
/// Draws a screen as its plan sets it up.
#pragma once

#include <optional>

#include "assets/screens/plans/plan_assets.h"
#include "assets/screens/plans/plan_fade.h"
#include "assets/screens/plans/screen_plan.h"
#include "compilers/images.h"

namespace jasper::plan_picture
{

/// What a picture shows.
struct View
{
   bool is_later = false;                  ///< Whether the layers the screen applies later are drawn.
   std::optional<FadeState> fade = {};     ///< A fade's state, or nothing.
   bool has_guides = false;                ///< Whether windows and sprites are outlined.
};

/// The screen.
PixelImage draw(const ScreenPlan& plan, PlanAssets& assets, const View& view = {});

} // namespace jasper::plan_picture
