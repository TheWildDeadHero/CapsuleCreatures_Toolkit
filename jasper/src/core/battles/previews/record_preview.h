/// @file
/// What the computed roles of a record are, and what becomes of a record in another game.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/previews/record_exchange.h"

namespace jasper::battle_edits
{

/// A computed role of a record.
struct DerivedRow
{
   int index;                          ///< Its place among the rules of generation.
   std::string role;
   std::string state;                  ///< Whether the record stores it.
   json::Value value;                  ///< What reading the record gives.
   json::Value rederived;              ///< What is written when it is made again; null when it isn't stored.
};

/// A record after it was sent.
struct SentRecord
{
   ImportedRecord made;
   json::Object record;                ///< With the computed roles that did not come made again.
   std::vector<std::string> rederived;
   int bytes;
};

namespace record_previews
{

/// The roles that the computed ones read.
std::vector<std::string> input_roles(const BattleProject& project);

/// The computed roles of a record; throws DocumentError.
std::vector<DerivedRow> derived(const BattleProject& project, const std::optional<std::string>& species,
                                const json::Object& values);

/// Sends a record to this game; throws DocumentError.
/// @param sender  the battle manifest of the game that sends it, or nothing for this one
SentRecord transfer(const BattleProject& project, const std::optional<std::string>& species,
                    const json::Object& values, const std::optional<std::filesystem::path>& sender);

/// A role's value for people.
std::string text_of(const json::Value& value);

/// A battle's table for transfers; throws ManifestError.
battles::TransferTable table_of(const battles::BattleInfo& battle);

} // namespace record_previews

} // namespace jasper::battle_edits
