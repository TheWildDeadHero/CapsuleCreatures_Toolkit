/// @file
/// Changes of a scenario, and what its run is compared with.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits::scenario_edits
{

/// Writes a new scenario into the game's folder; throws DocumentError.
std::shared_ptr<Document> create(const BattleProject& project, const std::string& name);

/// What a new scenario holds: two parties, of the data where it has them.
json::Object start(const BattleProject& project, const std::string& name);

/// @name Changes; they throw DocumentError
///@{
void add_party(const BattleProject& project, json::Object& scenario);
void add_member(const BattleProject& project, json::Object& scenario, int party);

/// Writes a party's row. One that no longer names a party of the data gets that party's members as its own.
void set_party(const BattleProject& project, json::Object& scenario, int index, json::Object party);
///@}

/// The members of a party, its own or those of the data.
std::vector<json::Object> members(const BattleProject& project, const json::Object* party);

/// A party of a scenario, or null.
const json::Object* party_at(const json::Object& scenario, int index);

/// The level a new member gets.
/// @param party  the party it joins
int64_t new_level(const BattleProject& project, const json::Object& scenario = {}, std::optional<int> party = {});

/// The file with the lines a run has to print, or nothing.
std::optional<std::filesystem::path> expected_path(const Document& scenario);

/// Writes a run's lines as what is expected, and saves the scenario.
/// @return the file
std::filesystem::path save_expected(Document& scenario, const std::string& transcript);

/// The first line where a run's lines differ from what is expected, or nothing.
std::optional<std::string> difference(const std::string& expected, const std::string& transcript,
                                      const std::string& name);

} // namespace jasper::battle_edits::scenario_edits
