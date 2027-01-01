/// @file
/// Finds the engine the open game is built with. Its tables tell the editor the language of its scripts.
#pragma once

#include <filesystem>
#include <cstdint>
#include <functional>
#include <string>

#include "game_text/code_page.h"

namespace jasper
{

/// Gives the engine's folder; throws DocumentError when there is none.
using EngineFinder = std::function<std::filesystem::path()>;

namespace engine_folder
{

/// The engine a file's game belongs to: the one the environment variable CAPSULE_ENGINE names, the one the game is
/// inside of, one beside a folder the game is in, or the shipped one. Throws DocumentError when there is none.
/// @param shipped  the engine folder that comes with the program (empty: none)
std::filesystem::path find(const std::filesystem::path& file, const std::filesystem::path& shipped = {});

/// A whole number constant of an engine header, so limits follow the engine.
/// @param header   its path below include/
/// @param missing  the value when the engine, the header or the constant is not there
int64_t header_constant(const std::filesystem::path& engine, const std::string& header, const std::string& name,
                        int64_t missing);

/// The code page of games that name none.
CodePage default_page(const std::filesystem::path& engine);

} // namespace engine_folder

} // namespace jasper
