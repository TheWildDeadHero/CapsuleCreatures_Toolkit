/// @file
/// A game's project manifest (reference/project.json) and the files it names.
#pragma once

#include <filesystem>
#include <map>
#include <optional>
#include <string>

#include "game_text/code_page.h"
#include "json/value.h"

namespace jasper::project_manifest
{

/// Data files by the key that names them, e.g. "maps".
using Files = std::map<std::string, std::filesystem::path>;

/// The folder of a manifest's game: the one its reference/ folder is in. The paths it names count from there.
std::filesystem::path game_folder(const std::filesystem::path& manifest);

/// The project manifest of the game a file belongs to, or nothing outside any game.
std::optional<std::filesystem::path> find(const std::filesystem::path& file);

/// The project manifest that names a file as its world, or nothing: games further up are looked at too, a few folders.
std::optional<std::filesystem::path> find_of_world(const std::filesystem::path& world);

/// The full paths of the data files a manifest names; a file may be missing.
/// @param data      the manifest
/// @param manifest  its file
Files files(const json::Object& data, const std::filesystem::path& manifest);

/// The data file the game of a file names under a key, or nothing: without a game, or when its manifest is damaged.
std::optional<std::filesystem::path> file_of_game(const std::filesystem::path& file, const std::string& key);

/// The data file the game of a world names under a key, or nothing: when no game names the world, or none such file.
std::optional<std::filesystem::path> file_beside_world(const std::filesystem::path& world, const std::string& key);

/// The code page of the game's language, or nothing when it names none: the engine's own is used.
std::optional<CodePage> code_page(const json::Object& data, const std::filesystem::path& manifest);

/// Another file of the same game, when the game's manifest names a file under a key and the other is there; or nothing.
/// @param wanted  the other file's key
std::optional<std::filesystem::path> sibling(const std::filesystem::path& file, const std::string& key,
                                             const std::string& wanted);

} // namespace jasper::project_manifest
