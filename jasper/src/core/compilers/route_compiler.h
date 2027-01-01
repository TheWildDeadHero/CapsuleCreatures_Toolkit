/// @file
/// Compiles move routes, of map objects and of scripts, to the engine's byte code (tools/route_compiler.py).
#pragma once

#include <array>
#include <cstdint>
#include <functional>
#include <string>
#include <utility>
#include <vector>

#include "errors.h"
#include "json/value.h"

namespace jasper::route_compiler
{

/// How names in a route become numbers.
struct Lookup
{
   /// A flag's ID.
   std::function<int(const std::string&)> flag;

   /// A sprite reference's key ("sprite:NAME").
   std::function<uint32_t(const std::string&)> sprite;

   /// A game route step's ID, or nothing where the game's steps are not known.
   std::function<int(const std::string&)> step = nullptr;
};

/// A rule of one step was broken: the message gets the step's number. Errors of the names looked up keep theirs.
class RouteError : public ManifestError
{
public:
   using ManifestError::ManifestError;
};

/// What an object may do while it walks, with the engine's bits.
inline constexpr std::array<std::pair<const char*, int>, 5> kOptions = {
   {{"walk_anim", 1}, {"step_anim", 2}, {"direction_fix", 4}, {"through", 8}, {"on_top", 16}}};

/// The options an object has when it names none.
inline constexpr int kDefaultOptions = 1;

inline constexpr int kMaxSpeed = 4;
inline constexpr int kMaxFrequency = 5;

/// A step's words from its text; throws ManifestError.
std::vector<std::string> words(const json::Value& step);

/// A route's bytes: its flags, its steps and the end; throws ManifestError.
/// @param steps    the words of each step
/// @param repeats  whether it starts over at its end
/// @param skips    whether a step that cannot be done is left out
std::vector<uint8_t> compile(const std::vector<std::vector<std::string>>& steps, bool repeats, bool skips,
                             const Lookup& lookup);

} // namespace jasper::route_compiler
