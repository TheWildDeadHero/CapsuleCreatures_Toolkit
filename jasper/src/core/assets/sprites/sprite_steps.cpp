/// @file
/// See sprite_steps.h.
#include "assets/sprites/sprite_steps.h"

#include <algorithm>
#include <numeric>
#include <tuple>

#include "compilers/images.h"
#include "errors.h"
#include "text.h"

namespace jasper
{

std::string SpriteSize::text() const
{
   return message(w, "x", h);
}

namespace sprite_steps
{

namespace
{

/// @name The console's clock
///@{
constexpr int64_t kClock = 16777216;         ///< Steps in a second.
constexpr int64_t kFrameCycles = 280896;     ///< Steps in a display frame.
constexpr int64_t kMsPerSecond = 1000;
///@}

/// The whole numbers of a list; anything else counts as 0.
std::vector<int64_t> numbers(const json::Array* values)
{
   std::vector<int64_t> found;

   for (const json::Value& value : values != nullptr ? *values : json::Array())
   {
      const int64_t* number = value.integer();
      found.push_back(number != nullptr ? *number : 0);
   }

   return found;
}

} // namespace

const std::vector<SpriteSize>& sizes()
{
   static const std::vector<SpriteSize> kSizes = []
   {
      std::vector<SpriteSize> all;
      std::ranges::transform(sprites::kObjectSizes, std::back_inserter(all),
                             [](const sprites::ObjectSize& size) { return SpriteSize{size.w, size.h}; });
      std::ranges::sort(all, {}, [](SpriteSize size) { return std::tuple(size.w * size.h, size.w, size.h); });
      return all;
   }();
   return kSizes;
}

int64_t frames_to_ms(int64_t frames)
{
   constexpr int64_t kHalf = 2;
   return (frames * kMsPerSecond * kFrameCycles + kClock / kHalf) / kClock;
}

int64_t ms_to_frames(int64_t milliseconds)
{
   return milliseconds * kClock / (kFrameCycles * kMsPerSecond);
}

SpriteSize smallest_size(int w, int h)
{
   auto found = std::ranges::find_if(sizes(), [&](SpriteSize size) { return size.w >= w && size.h >= h; });
   return found != sizes().end() ? *found : sizes().back();
}

SpriteSize size_of(const json::Object& sprite)
{
   return {static_cast<int>(sprite.integer("width", 0)), static_cast<int>(sprite.integer("height", 0))};
}

int64_t tiles_used(const json::Object& sprite)
{
   const json::Array* frames = sprite.array("frames");
   const bool* streams = sprite.get("stream").flag();
   int64_t tiles = (sprite.integer("width", Tile::kSize) / Tile::kSize) *
                   (sprite.integer("height", Tile::kSize) / Tile::kSize);

   // A streamed sprite keeps one frame in video memory.
   return tiles * (streams != nullptr && *streams ? 1 : frames != nullptr ? static_cast<int64_t>(frames->size()) : 0);
}

std::vector<const json::Object*> animations(const json::Object& sprite)
{
   return sprite.objects("animations");
}

std::vector<SpriteStep> steps(const json::Object& sprite, size_t animation)
{
   std::vector<const json::Object*> all = animations(sprite);

   if (all.empty() && animation == 0)
   {
      return {{0, 1}};
   }

   if (animation >= all.size())
   {
      throw DocumentError(message("the sprite has no animation ", animation));
   }

   const json::Object& shown = *all[animation];
   std::vector<int64_t> frames = numbers(shown.array("frames"));
   std::vector<int64_t> durations = numbers(shown.array("durations"));
   std::vector<int64_t> flips = numbers(shown.array("flips"));

   if (shown.array("durations") == nullptr)
   {
      durations.assign(frames.size(), shown.integer("period", kDefaultDuration));
   }

   size_t count = std::min(frames.size(), durations.size());
   flips.resize(flips.size() == count ? count : 0);
   flips.resize(count);
   std::vector<SpriteStep> found;

   for (size_t i = 0; i < count; i++)
   {
      found.push_back({frames[i], durations[i], flips[i]});
   }

   return found;
}

std::vector<SpriteStep> timeline(const std::vector<SpriteStep>& steps)
{
   std::vector<SpriteStep> shown;

   for (const SpriteStep& step : steps)
   {
      shown.insert(shown.end(), static_cast<size_t>(std::max<int64_t>(0, step.duration)), step);
   }

   return shown;
}

int64_t total_duration(const std::vector<SpriteStep>& steps)
{
   return std::accumulate(steps.begin(), steps.end(), int64_t{0},
                          [](int64_t sum, const SpriteStep& step) { return sum + step.duration; });
}

bool loops(const json::Object& sprite, size_t animation)
{
   std::vector<const json::Object*> all = animations(sprite);
   const bool* loop = all.empty() ? nullptr : all[std::min(animation, all.size() - 1)]->get("loop").flag();
   return loop == nullptr || *loop;
}

} // namespace sprite_steps

} // namespace jasper
