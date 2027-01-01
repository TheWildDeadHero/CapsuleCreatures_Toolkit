/// @file
/// Upgrades a game made with an older release to this release's formats.
///
/// Every data file says its format in its schema, "capsule.<kind>/<version>", and is taken one version at a time to
/// the newest. The files that change are copied to upgrade-backups/ in the game's folder first.
#pragma once

#include <filesystem>
#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::game_upgrade
{

/// The folder the originals are copied to.
inline constexpr const char* kBackups = "upgrade-backups";

/// What a step may ask for besides changing the document.
struct StepContext
{
   std::filesystem::path path;   ///< The document's path in the game.

   /// New files, by their paths in the game.
   std::vector<std::pair<std::filesystem::path, json::Object>> new_files = {};
   std::vector<std::string> notes = {};   ///< Lines for the person upgrading.
};

/// Takes a kind of document from one version to the next.
struct Step
{
   std::string kind;      ///< Such as "capsule.map".
   int64_t from;          ///< The version it starts at.
   std::string release;   ///< The release that brought the next one.
   std::string summary;   ///< What changes, in a sentence.
   std::function<void(json::Object& document, StepContext& context)> upgrade;
};

/// The steps this release has, the same as the engine's tools/migrations. No format was raised since the first
/// release, so there are none yet.
const std::vector<Step>& steps();

struct FilePlan
{
   std::filesystem::path path;   ///< In the game.
   json::Object upgraded;
   std::vector<const Step*> steps;
   StepContext context;
};

struct Plan
{
   std::filesystem::path game;
   std::vector<FilePlan> files;          ///< Those that change.
   std::vector<std::string> refused;     ///< Those that can't be read or upgraded, with the reason.
};

/// What upgrading a game would change.
/// @param project  its project manifest
/// @param known    the steps, which must outlive the plan
Plan plan(const std::filesystem::path& project, const std::vector<Step>& known = steps());

/// The question whether to upgrade.
std::string describe(const Plan& plan);

/// Lines for a dialog; long lists are cut.
std::string shown(const std::vector<std::string>& lines);

/// Writes an upgrade.
/// @return the folder with the originals, or nothing when no file changed
std::optional<std::filesystem::path> apply(const Plan& plan);

} // namespace jasper::game_upgrade
