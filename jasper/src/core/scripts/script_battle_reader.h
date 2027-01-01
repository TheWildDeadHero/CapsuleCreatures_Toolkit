/// @file
/// Reads what a game's scripts need of its battle manifest.
#pragma once

#include <filesystem>

#include "json/value.h"
#include "scripts/script_battle.h"

namespace jasper::script_battle_reader
{

/// Reads a battle manifest and its structure; throws ScriptError when they can't be read or are wrong.
/// @param path   the battle manifest
/// @param shown  the path as messages say it
ScriptBattle read(const std::filesystem::path& path, const std::string& shown);

/// Reads only the creatures' record of the game a scripts manifest belongs to: from its battle manifest, its record
/// layout file, or the engine's own. Throws ScriptError when a file can't be read or is wrong.
/// @param manifest  the scripts manifest
/// @param folder    the folder its paths count from
ScriptBattle read_record(const json::Object& manifest, const std::filesystem::path& folder);

} // namespace jasper::script_battle_reader
