/// @file
/// The world of a game: making one, or naming one the user picks in the project manifest ("maps").
///
/// A world inside the game's folder is named as it is. One outside is imported first, into the game's own world. A
/// world that names no battle data, or data outside the game, is pointed at the game's. The files are written once
/// everything has worked, the project manifest last.
#pragma once

#include <filesystem>
#include <memory>
#include <optional>
#include <string>
#include <vector>

#include "documents/document.h"
#include "pages/engine_folder.h"
#include "worlds/world.h"

namespace jasper::game_world
{

/// What naming a world does.
enum class Action
{
   Linked,   ///< Nothing: the game names it already.
   Link,     ///< Only the project manifest changes.
   Import,   ///< Its maps are imported into the game's own world.
};

struct Plan
{
   Action action;
   std::filesystem::path source;          ///< The world picked.
   std::filesystem::path target;          ///< The world the game will name.
   std::string relative;                  ///< Its path from the game's folder.
   std::optional<std::string> replaces;   ///< The world the game names now, when it is another one.
   bool creates;                          ///< Whether the import makes a new world.
};

/// The engine's sample world, or nothing.
std::optional<std::filesystem::path> sample_world(const std::filesystem::path& engine);

/// What adding a world to a game would do. Refuses a file that is no world.
Plan plan(const Document& project, const std::filesystem::path& source);

/// The world an import goes into: opened, or a new one that no file holds yet.
std::unique_ptr<World> target_world(const Document& project, const Plan& plan);

/// Points a world at the game's battle data when it names none, or data outside the game.
/// @return what changed, or nothing
std::optional<std::string> follow_battle(const Document& project, World& world);

/// Makes a world for a game that has none, and writes it.
/// @param engine   the engine in use (empty: none)
/// @param starter  whether it gets a first tileset and map; else it is empty
/// @return what was made, a line for each
std::vector<std::string> create(Document& project, const std::filesystem::path& engine, bool starter);

/// Maps and tilesets to import.
struct Choice
{
   std::vector<std::string> maps;
   std::vector<std::string> tilesets;
};

/// Adds a world to a game, and writes it.
/// @param chosen  what to import (nothing: every map); used when the world is outside the game
/// @return what was done, a line for each
std::vector<std::string> run(Document& project, const std::filesystem::path& source,
                             const std::optional<Choice>& chosen, const EngineFinder& engine);

} // namespace jasper::game_world
