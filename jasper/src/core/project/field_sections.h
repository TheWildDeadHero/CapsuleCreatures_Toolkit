/// @file
/// The sections of a field profile besides its frame: the fade, the warp, the step events, the field's scripts and the
/// walker's input. A hook is named here without its prefix ("hook:", "hook_if:", ...), which only the file has.
///
/// The changes belong inside the profile's Document::edit(); they throw DocumentError when they are refused. What is
/// as the engine has it is left out of the file.
#pragma once

#include <array>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::field_sections
{

/// A hook's name, or nothing without one.
using Hook = std::optional<std::string>;

/// The name of a hook as the file has it, without its prefix.
std::string hook_name(const json::Value& text);

/// @name The fade
///@{
inline constexpr const char* kFrames = "frames";   ///< A linear fade's length.
inline constexpr const char* kDelta = "delta";     ///< A stepped fade's step.
inline constexpr const char* kHold = "hold";       ///< How long a stepped fade holds its last step.
inline constexpr std::array<const char*, 3> kFadeFlags = {"alternate", "from_shown", "first_at_once"};

/// The style, or an empty text: the runner's own fade.
std::string fade_style(const json::Object& profile);
void set_fade_style(json::Object& profile, const std::string& style);

int64_t fade_number(const json::Object& profile, const std::string& key);
void set_fade_number(json::Object& profile, const std::string& key, int64_t number);
bool fade_flag(const json::Object& profile, const std::string& key);
void set_fade_flag(json::Object& profile, const std::string& key, bool is_on);
///@}

/// @name The warp
///@{
/// Hooks a warp calls in order, and whether they answer a question.
struct HookList
{
   const char* key;
   bool are_conditions;
   const char* label;
};

inline constexpr std::array<HookList, 3> kHookLists = {{
   {"leave", false, "As it covers (hooks)"},
   {"covered_until", true, "Covered until (conditions)"},
   {"arrive", false, "Once it shows (hooks)"},
}};

inline constexpr const char* kLoader = "arrive_with";   ///< The game's own load, a hook.
inline constexpr const char* kExit = "exit_hook";       ///< The game's own exit, a condition.

/// The value of one of the two-way choices (compilers/field_profile_check.h).
std::string warp_choice(const json::Object& profile, const std::string& key);
void set_warp_choice(json::Object& profile, const std::string& key, const std::string& value);

std::vector<std::string> warp_hooks(const json::Object& profile, const std::string& key);
void set_warp_hooks(json::Object& profile, const std::string& key, const std::vector<std::string>& names);

/// @param key  kLoader or kExit
Hook warp_hook(const json::Object& profile, const std::string& key);
void set_warp_hook(json::Object& profile, const std::string& key, const Hook& name);

/// The frames the screen stays covered before the destination loads, and the hook of each, counted from 1.
int64_t load_frames(const json::Object& profile);
void set_load_frames(json::Object& profile, int64_t frames);
Hook load_frame_hook(const json::Object& profile, int64_t frame);
void set_load_frame_hook(json::Object& profile, int64_t frame, const Hook& name);

/// A slower fade-in while a condition of the game holds.
struct FadeIn
{
   Hook condition;
   int64_t step = 1;

   bool operator==(const FadeIn&) const = default;
};

FadeIn fade_in(const json::Object& profile);
void set_fade_in(json::Object& profile, const FadeIn& wanted);

/// Whether the field goes on, idle, in every phase of the warp.
bool field_runs(const json::Object& profile);
void set_field_runs(json::Object& profile, bool is_on);

/// The hook that is told each warp a script or a slot starts.
Hook warp_starting(const json::Object& profile);
void set_warp_starting(json::Object& profile, const Hook& name);
///@}

/// @name The step events: the checks after the field moved, in order
///@{
struct Step
{
   std::string item;
   Hook hook;

   bool operator==(const Step&) const = default;
};

std::vector<Step> steps(const json::Object& profile);

/// Adds an item at the end; the field's event, which is there once, is replaced at its place.
/// @return its place
size_t add_step(json::Object& profile, const Step& step);
void remove_step(json::Object& profile, size_t place);

/// @param step  -1: up, 1: down
/// @return its new place
size_t move_step(json::Object& profile, size_t place, int step);

/// The kinds of behaviors on which a step is none.
std::vector<std::string> no_step_on(const json::Object& profile);
void set_no_step_on(json::Object& profile, const std::vector<std::string>& kinds);
///@}

/// @name The field's scripts and the walker's input
///@{
inline constexpr const char* kStart = "start";   ///< Called before a script starts.
inline constexpr const char* kEnd = "end";       ///< Called once a script ended.
inline constexpr const char* kStop = "stop";     ///< Asked while a script runs: whether to stop it.
inline constexpr const char* kRelease = "release";   ///< Called as a script gives the field back.

/// @param key  kStart, kEnd, kStop or kRelease
Hook script_hook(const json::Object& profile, const std::string& key);
void set_script_hook(json::Object& profile, const std::string& key, const Hook& name);

/// Whether a spotter's group stops spotting once its script ended.
bool spotters_stop(const json::Object& profile);
void set_spotters_stop(json::Object& profile, bool is_on);

/// The function that translates what a script changes on the map.
/// @param key  one of field_profile_check::kCellHooks
Hook cell_hook(const json::Object& profile, const std::string& key);

/// Throws DocumentError for another key.
void set_cell_hook(json::Object& profile, const std::string& key, const Hook& name);

Hook intent(const json::Object& profile);
void set_intent(json::Object& profile, const Hook& name);
///@}

} // namespace jasper::field_sections
