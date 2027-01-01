/// @file
/// The animations of a sprite asset as steps, and the time they take.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "compilers/assets/sprite_compiler.h"
#include "json/value.h"

namespace jasper
{

/// One step of a sprite's animation.
struct SpriteStep
{
   int64_t frame;        ///< The frame shown.
   int64_t duration;     ///< Display frames it stays.
   int64_t flips = 0;    ///< 1 mirrored left to right, 2 top to bottom, 3 both.

   bool operator==(const SpriteStep&) const = default;
};

/// The size of a sprite, in pixels.
struct SpriteSize
{
   int w;
   int h;

   bool operator==(const SpriteSize&) const = default;

   /// The size as lists show it, such as "16x32".
   std::string text() const;
};

namespace sprite_steps
{

/// Display frames of a new step, and of a period left out by an old manifest.
inline constexpr int kDefaultDuration = sprites::kDefaultPeriod;

/// Longest step, in display frames.
inline constexpr int kMaxDuration = sprites::kMaxDuration;

/// Most steps of an animation.
inline constexpr size_t kMaxSteps = sprites::kMaxAnimationFrames;

/// The sizes a sprite may have, smallest first.
const std::vector<SpriteSize>& sizes();

/// The time of display frames in milliseconds, rounded.
int64_t frames_to_ms(int64_t frames);

/// The display frame shown after a time.
int64_t ms_to_frames(int64_t milliseconds);

/// The smallest sprite size an image fits in, or the largest there is.
SpriteSize smallest_size(int w, int h);

/// The size of a sprite.
SpriteSize size_of(const json::Object& sprite);

/// The tiles a sprite takes in video memory.
int64_t tiles_used(const json::Object& sprite);

/// The sprite's animations; one without any plays its first frame.
std::vector<const json::Object*> animations(const json::Object& sprite);

/// The steps of an animation; throws DocumentError when there is none.
std::vector<SpriteStep> steps(const json::Object& sprite, size_t animation = 0);

/// The step shown in each display frame of one run through an animation.
std::vector<SpriteStep> timeline(const std::vector<SpriteStep>& steps);

/// Display frames of one run through an animation.
int64_t total_duration(const std::vector<SpriteStep>& steps);

/// Whether an animation starts again at its end.
bool loops(const json::Object& sprite, size_t animation);

} // namespace sprite_steps

} // namespace jasper
