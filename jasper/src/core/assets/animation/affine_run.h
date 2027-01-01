/// @file
/// Runs an affine animation step by step, as the engine does.
#pragma once

#include <string>
#include <vector>

#include "assets/animation/affine_animations.h"
#include "assets/animation/affine_math.h"

namespace jasper
{

/// An affine animation after one step.
struct AffineStep
{
   int number;            ///< The step, from 1.
   int command;           ///< The command's place.
   int delay;             ///< Frames of it left.
   int loop;              ///< Repeats left.
   int x_scale;           ///< In 256ths.
   int y_scale;           ///< In 256ths.
   int rotation;          ///< The angle, 65536 a turn.
   AffineMatrix matrix;   ///< What the sprite is drawn with.
   bool is_ended;
   std::string problem;   ///< What went wrong, or empty.
};

namespace affine_run
{

/// Steps shown when nothing is said.
inline constexpr int kDefaultSteps = 120;

/// Runs an animation; throws DocumentError when it has no commands.
std::vector<AffineStep> run(const std::vector<AffineCommand>& commands, int steps = kDefaultSteps);

} // namespace affine_run

} // namespace jasper
