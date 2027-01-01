/// @file
/// Changes of the world's movement modes. Functions that change one belong inside the world document's edit().
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::mode_edits
{

/// @name Keys of a mode's fields
///@{
inline constexpr const char* kWalk = "walk";
inline constexpr const char* kRun = "run";
inline constexpr const char* kCanRun = "can_run";
inline constexpr const char* kFirstAnimation = "first_animation";
inline constexpr const char* kPassable = "passable";
inline constexpr const char* kDismount = "dismount";
inline constexpr const char* kTurnFrames = "turn_frames";
inline constexpr const char* kBumps = "bumps";
inline constexpr const char* kKeepsMoving = "keeps_moving";
///@}

/// A mode as the editor shows it.
struct Row
{
   std::string name;
   int64_t walk;
   int64_t run;
   bool can_run;
   int64_t first_animation;
   std::optional<std::vector<std::string>> passable;   ///< The behaviors it may enter; nothing: all that let it.
   std::vector<std::string> enters;                    ///< The behaviors it enters in the end.
   bool dismounts;
   int64_t turn_frames;
   bool bumps;
   bool keeps_moving;
};

std::vector<std::string> names(const json::Object& world);

/// The names of the world's behaviors.
std::vector<std::string> behaviors(const json::Object& world);
std::vector<Row> rows(const json::Object& world);

void add(json::Object& world, const std::string& name);

/// Renames a mode; the behaviors and encounter methods follow. Scripts do not: see script_uses().
void rename(json::Object& world, const std::string& old_name, const std::string& new_name);

/// Removes a mode, also from the behaviors and encounter methods.
void remove(json::Object& world, const std::string& name);

/// Moves a mode up or down; the first stays on foot.
void move(json::Object& world, const std::string& name, int delta);

/// Sets a field; null takes it away, so its default applies.
void set(json::Object& world, const std::string& name, const std::string& field, const json::Value& value);

/// Where the game's scripts name a mode: renaming or removing it breaks them.
std::vector<std::string> script_uses(const std::filesystem::path& world_file, const std::string& name);

} // namespace jasper::mode_edits
