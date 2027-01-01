/// @file
/// The world's clock: the periods of a day, waiting, and the seasons.
#pragma once

#include <array>
#include <cstdint>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

struct WorldClock
{
   /// How seasons change, in the engine's order.
   static constexpr std::array<const char*, 2> kSeasonModes = {"fixed_days", "calendar_month"};

   std::vector<int> periods;           ///< The hours the day's periods start at.
   int start_hour;                     ///< The clock's first hour where no real clock is there.
   int start_weekday;                  ///< Its first weekday.
   int64_t cooldown;                   ///< Seconds between two uses of waiting.
   int max_wait;                       ///< Most hours one use waits.
   std::vector<std::string> seasons;   ///< The seasons' names.
   int mode;                           ///< The place of how they change in kSeasonModes.
   int length_days;                    ///< Days a season lasts.

   /// The world's clock, or nothing without one; throws ManifestError.
   static std::optional<WorldClock> read(const json::Object& world);

   /// A duration in seconds: a whole number, or one with a unit ("30m"); throws ManifestError.
   static int64_t seconds(const json::Value& value, const std::string& where);
};

} // namespace jasper
