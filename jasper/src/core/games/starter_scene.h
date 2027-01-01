/// @file
/// The scene every new game starts with, so it builds and runs at once: the player on the world's start map, walking
/// with the control pad, and a text box with the game's name.
///
/// Its source and the player's sprite are template files that come with the program: game.cpp.in and player.json.
#pragma once

#include <filesystem>
#include <string>

#include "json/value.h"

namespace jasper::starter_scene
{

/// @name Keys of the project manifest
///@{
inline constexpr const char* kRom = "rom";
inline constexpr const char* kAssets = "assets";
inline constexpr const char* kBattle = "battle";
///@}

/// A new game's ROM code, until the developer gives it one.
inline constexpr const char* kRomCode = "CNEW";

/// A game's name as the engine builds it, in letters, digits and "_".
std::string build_name(const std::string& name);

/// The title of the ROM header: up to 12 capital letters, digits and spaces.
std::string rom_title(const std::string& name);

/// The name as the scene's text box shows it: plain characters that need no escape in the source, cut to its width.
std::string title_text(const std::string& name);

/// Gives a new game its scene: src/game.cpp, the player's sprite in its asset manifest (a new one when it names none),
/// and "sources" and "rom" in the project manifest, which the caller saves.
/// @param templates  the folder of the scene's template files
/// @param game       the game's folder
void add(const std::filesystem::path& templates, const std::filesystem::path& game, json::Object& project,
         const std::string& name);

} // namespace jasper::starter_scene
