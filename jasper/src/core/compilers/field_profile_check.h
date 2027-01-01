/// @file
/// Checks a game's field profile (capsule.field/1): the order of the overworld's frame. The engine's own copy of these
/// rules is tools/field_compiler.py; both must agree.
#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"

namespace jasper::field_profile_check
{

/// @name What a frame can be made of
///@{
const std::vector<std::string>& stages();
const std::vector<std::string>& conditions();

inline constexpr std::string_view kHook = "hook:";
inline constexpr std::string_view kHookIf = "hook_if:";
inline constexpr std::string_view kPart = "part:";
inline constexpr std::string_view kNot = "!";
inline constexpr std::string_view kEnd = "end";
///@}

/// @name The step events: plain items, those with a hook of the game's, and where a step is none
///@{
struct HookedStep
{
   std::string item;
   std::string prefix;   ///< What the hook's name starts with in the file.
};

const std::vector<std::string>& plain_steps();
const std::vector<HookedStep>& hooked_steps();
const std::vector<std::string>& standard_steps();
const std::vector<std::string>& behavior_kinds();
///@}

/// @name What the names of other hooks start with
///@{
inline constexpr std::string_view kScriptStart = "hook_start:";
inline constexpr std::string_view kIntent = "hook_intent:";
inline constexpr std::string_view kWarpStart = "hook_warp:";
///@}

/// What translates something a script changes on the map: the game's own ids.
struct CellHook
{
   const char* key;
   std::string_view prefix;   ///< What the hook's name starts with in the file.
};

inline constexpr std::array<CellHook, 2> kCellHooks = {{
   {"metatile", "hook_metatile:"}, {"movement", "hook_movement:"},
}};

/// @name The fade: its styles, the full strength of its color, and the largest number of frames or calls
///@{
inline constexpr const char* kLinear = "linear";
inline constexpr const char* kStepped = "stepped";
inline constexpr int kFullFade = 16;
inline constexpr int kMostFrames = 255;
///@}

/// One of two ways a part of a warp goes.
struct WarpChoice
{
   const char* key;
   const char* standard;
   const char* other;
};

inline constexpr std::array<WarpChoice, 2> kWarpChoices = {{
   {"door_enter", "toward", "walk_up"}, {"exit_door", "door_data", "walk_down"},
}};

/// Whether a text can name a hook or a part: a lower-case identifier.
bool is_name(std::string_view text);

/// Why the build refuses a profile, or nothing.
std::optional<std::string> problem(const json::Object& profile);

} // namespace jasper::field_profile_check
