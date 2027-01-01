/// @file
/// How a screen leaves.
#pragma once

#include <array>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

struct PlanWords;

struct PlanExit
{
   static constexpr const char* kClose = "close";   ///< Plays the out fade, then leaves.

   /// The functions that leave a screen.
   static constexpr std::array<const char*, 4> kCalls = {kClose, "close_now", "replace", "replace_now"};

   std::string call = kClose;   ///< The engine's function.
   std::string next = {};       ///< The plan of the screen that takes its place, or empty.

   /// Whether another screen takes its place.
   bool is_replacing() const;

   /// Whether it leaves without its out fade.
   bool is_unfaded() const;

   /// What happens in which frame after the call.
   /// @param fade_calls  calls the out fade takes
   std::vector<std::pair<int, std::string>> frames(int fade_calls) const;

   /// Refuses an exit the engine does not have.
   static void check(const json::Value& value, const PlanWords& words);
};

} // namespace jasper
