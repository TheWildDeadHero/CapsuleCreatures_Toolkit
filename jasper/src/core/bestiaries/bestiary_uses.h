/// @file
/// Where a game's bestiary names the creatures and moves of its battle.
#pragma once

#include <filesystem>
#include <optional>
#include <string>
#include <vector>

#include "documents/workspace.h"
#include "json/value.h"

namespace jasper::bestiary_uses
{

using NewName = std::optional<std::string>;

/// The bestiary of the game that uses a battle, or nothing.
std::optional<std::filesystem::path> file_for(const std::filesystem::path& battle, const Workspace& open);

/// The parameters of a bestiary whose values are of a kind, or lists of it.
std::vector<std::string> parameters_of(const json::Object& data, const std::string& kind);

/// @name The places that name a move or a species; with a new name they follow it
/// @param where  the bestiary's file, for the texts
///@{
std::vector<std::string> of_move(json::Object& data, const std::string& where, const std::string& move,
                                 const NewName& name = std::nullopt);
std::vector<std::string> of_species(json::Object& data, const std::string& where, const std::string& species,
                                    const NewName& name = std::nullopt);
///@}

} // namespace jasper::bestiary_uses
