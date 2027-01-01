/// @file
/// The fades of a screen plan.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// How a fade goes on from call to call.
struct FadeStyle
{
   /// The rounding that always goes down.
   static constexpr const char* kFloor = "floor";

   // The handheld games' fade, when the engine is not there to say it.
   static constexpr int kUsualStep = 2;
   static constexpr int kUsualFinishCalls = 4;

   int step = kUsualStep;                   ///< How far each step goes.
   int finish_calls = kUsualFinishCalls;    ///< Calls it waits at its end.
   bool is_alternating = true;              ///< Whether backgrounds and sprites take turns.
   std::string rounding = kFloor;           ///< How colors round.

   bool operator==(const FadeStyle&) const = default;
};

/// A fade's state for one picture.
struct FadeState
{
   int background;         ///< How far the backgrounds are, 0-16.
   int sprites;            ///< How far the sprites are.
   int color;              ///< The color they go to.
   uint32_t mask;          ///< The palette banks that fade: 16 of the backgrounds, then 16 of the sprites.
   std::string rounding;   ///< How colors round.
};

/// A fade between a screen's palettes and one color.
struct PlanFade
{
   static constexpr int kClear = 0;    ///< The colors are the palette's own.
   static constexpr int kFull = 16;    ///< Everything has the fade's color.

   /// How far backgrounds and sprites are.
   using Amounts = std::pair<int, int>;

   uint32_t mask = UINT32_MAX;   ///< The palette banks that fade: 16 of the backgrounds, then 16 of the sprites.
   int delay = 0;                ///< Calls between two steps; below 0, how much longer each step is.
   int from = kClear;
   int to = kFull;
   json::Value color = {};       ///< The color, as the plan has it.

   /// The names of the fades there are.
   static const std::vector<std::string>& presets();

   /// The fade a transition stands for, or nothing when it is none; throws DocumentError when it is neither a preset's
   /// name nor a fade object.
   static std::optional<PlanFade> of(const json::Value& value);

   /// How far backgrounds and sprites are after each call of the engine's fade.
   std::vector<Amounts> frames(const FadeStyle& style) const;

   /// A color on its way to another one.
   /// @param amount  how far, 0-16
   static int blend(int from, int to, int amount, const std::string& rounding = FadeStyle::kFloor);
};

} // namespace jasper
