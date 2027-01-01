/// @file
/// The test battles kept in a game's "bench" folder, and the names of its battle data in them.
#pragma once

#include <filesystem>
#include <functional>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// A name of the battle data in a scenario.
struct ScenarioName
{
   std::string where;
   std::string list;
   std::string name;
   std::function<void(json::Object& scenario, const std::string& name)> put;   ///< Writes another name there.
};

namespace scenario_files
{

inline constexpr const char* kSchema = "capsule.bench/1";
inline constexpr const char* kFolder = "bench";
inline constexpr const char* kSuffix = ".json";

/// The lists a scenario names entries of, each with one entry as messages say it.
const std::vector<std::pair<std::string, std::string>>& lists();

/// The keys of starting values in older versions, each with the one that took its place.
const std::vector<std::pair<std::string, std::string>>& retired_poke_keys();

/// The game's folder, and its scenarios' in it.
std::filesystem::path game_folder(const BattleProject& project);
std::filesystem::path folder(const BattleProject& project);

/// A file's path from the game's folder; the whole path when it is elsewhere.
std::string relative(const BattleProject& project, const std::filesystem::path& path);
std::vector<std::filesystem::path> all(const BattleProject& project);

/// Opens a scenario, keeping how its text is laid out.
std::shared_ptr<Document> open(const BattleProject& project, const std::filesystem::path& path);
std::vector<ScenarioName> names_in(const json::Object& scenario);

/// Renames an entry of a list in all scenarios. @return the changed places
std::vector<std::string> follow(const BattleProject& project, const std::string& list, const std::string& old,
                                const std::string& name, const std::string& label);

/// Moves the numbers of passive slots. @param moved  the new number, or nothing to take it away
std::vector<std::string> follow_slots(const BattleProject& project, const std::function<std::optional<int>(int)>& moved,
                                      const std::string& label);

/// @name Scenarios with the keys of older versions
///@{
bool has_old_keys(const BattleProject& project);
std::vector<std::string> migrate(const BattleProject& project);
///@}

} // namespace scenario_files
} // namespace jasper::battle_edits
