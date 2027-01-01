/// @file
/// The words of a screen plan with the names the engine's headers have for them.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "assets/screens/plans/plan_fade.h"
#include "ordered_map.h"

namespace jasper
{

/// The words an engine knows. Without the engine they are those of the engine this editor was made with.
struct PlanWords
{
   /// Words with their names in the engine.
   using Names = OrderedMap<std::string>;

   Names steps;                              ///< The steps of a screen's frame.
   Names shapes;                             ///< The shapes of sprites.
   Names modes;                              ///< How sprites are drawn.
   Names affine;                             ///< Whether sprites turn and scale.
   Names roundings;                          ///< How a fade rounds.
   Names presets;                            ///< The transitions the engine has a name for.
   std::vector<std::string> default_steps;   ///< The frame order of a screen that names none.
   std::vector<std::string> exits;           ///< The functions that leave a screen.
   FadeStyle handheld;                       ///< The fade of the handheld games.
   int max_sprites = 0;                        ///< Most sprites of a screen.
   int max_steps = 0;                          ///< Most steps of a screen's frame.

   /// Reads an engine's words.
   /// @param engine  its folder; empty: there is none
   static PlanWords of(const std::filesystem::path& engine);
};

} // namespace jasper
