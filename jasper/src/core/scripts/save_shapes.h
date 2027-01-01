/// @file
/// The shapes of what scripts keep in a save: their flags, variables and name slots, as this build and older ones
/// lay them out (the engine's tools/save_shape.py).
#pragma once

#include <cstdint>
#include <filesystem>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A part of the scripts' storage.
struct SaveShape
{
   std::string bank;      ///< Its kind, and for flags and variables how long they last: "vars.daily".
   int bytes;
   json::Array entries;   ///< What it holds, in the order of storage.

   /// The kind: save_shapes::kFlags, kVariables or kNames.
   std::string kind() const;

   /// What a save knows the shape by; 0 when it is empty.
   uint32_t hash() const;

   bool is_same(const SaveShape& other) const;
};

namespace save_shapes
{

inline constexpr const char* kFlags = "flags";
inline constexpr const char* kVariables = "vars";
inline constexpr const char* kNames = "names";

/// The range of a variable that states none, by its bytes.
std::pair<int64_t, int64_t> usual_range(int width);

/// The shapes of a game's scripts as they are saved; throws DocumentError when they don't compile.
/// @param scripts  the scripts manifest's file
/// @param engine   the engine's folder
std::vector<SaveShape> of(const std::filesystem::path& scripts, const std::filesystem::path& engine);

/// Adds the shapes that the history doesn't have yet; throws DocumentError.
/// @return how many were added
int record(const std::filesystem::path& scripts, const std::filesystem::path& engine);

/// The shapes and the history in words, a line for each; throws DocumentError.
std::vector<std::string> lines(const std::filesystem::path& scripts, const std::filesystem::path& engine);

/// The file with the shapes of older builds.
/// @param manifest  the scripts manifest, and the folder it is in
std::filesystem::path history_file(const json::Object& manifest, const std::filesystem::path& folder);

/// The shapes of older builds (none without the file); throws ScriptError when it is wrong.
std::vector<SaveShape> history(const std::filesystem::path& path);

} // namespace save_shapes

} // namespace jasper
