/// @file
/// Things the game does every so many steps.
#pragma once

#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

struct StepHook
{
   static constexpr size_t kMaxHooks = 32;
   static constexpr int kMaxPeriod = 32768;

   std::string name;
   int period;   ///< Steps between two calls, a power of two.
   int phase;    ///< The step inside the period it is called on.

   /// The world's step hooks; throws ManifestError. Those without a phase are spread over the steps nobody uses.
   static std::vector<StepHook> read(const json::Value& value);
};

} // namespace jasper
