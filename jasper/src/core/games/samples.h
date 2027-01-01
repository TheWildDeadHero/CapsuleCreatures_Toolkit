/// @file
/// Sample projects: the engine's sample programs, copied into a folder of the user's as games of their own.
///
/// A sample is an engine app with a sample.json. It may use data the engine shares between its programs ("shared");
/// a copy gets that too, and the paths in its manifests lead there.
#pragma once

#include <filesystem>
#include <string>
#include <vector>

#include "games/templates.h"

namespace jasper::samples
{

/// A folder the engine shares with a sample.
struct Shared
{
   templates::Template from;   ///< Its files are what is copied.
   std::string to;             ///< Its place in a copy, from the game's folder.
};

struct Sample
{
   std::string id;
   std::string name;
   std::string description;
   int64_t version;
   std::filesystem::path folder;
   std::vector<Shared> shared;
};

/// Reads a sample from its folder or its sample.json.
Sample load(const std::filesystem::path& path);

struct Found
{
   std::vector<Sample> samples;
   std::vector<std::string> problems;
};

/// The samples of an engine, by their folders' names.
Found discover(const std::filesystem::path& engine);

/// Copies a sample into a new or empty folder as a game of its own.
/// @param name       the game's name (empty: the folder's)
/// @param guarded    folders the copy must stay out of: the engine's and the program's
/// @return its project manifest
std::filesystem::path copy(const Sample& sample, const std::filesystem::path& folder, const std::string& name,
                           const std::vector<std::filesystem::path>& guarded);

/// What ties a game's folder to files outside it, a line for each.
std::vector<std::string> outside_paths(const std::filesystem::path& game);

} // namespace jasper::samples
