/// @file
/// Brings maps and tilesets of another world into a world, with what they need: tilesets and their images, behaviors,
/// movement modes, map tags, object kinds, encounter tables, events, objects, override sets and locations.
///
/// A name the world has already gets a number, unless it is the same tileset, which is used as it is. What the world
/// has under a name stays as it is. Events, objects and override sets that name a map that did not come along, or a
/// script, flag or variable the world does not have, are left out.
#pragma once

#include <string>
#include <utility>
#include <vector>

#include "pages/engine_folder.h"

namespace jasper
{

class World;

namespace world_import
{

struct TilesetPlan
{
   std::string name;       ///< In the other world.
   std::string new_name;   ///< In this one.
   bool is_reused;         ///< Whether this world has the same one already.
};

struct MapPlan
{
   std::string name;
   std::string new_name;
};

struct Plan
{
   std::vector<TilesetPlan> tilesets;
   std::vector<MapPlan> maps;

   /// @name Names this world gets
   ///@{
   std::vector<std::string> behaviors;
   std::vector<std::string> modes;
   std::vector<std::string> map_tags;
   std::vector<std::string> object_kinds;
   ///@}

   std::vector<std::string> notes;
};

/// What an import would do. Refuses one that can't be done.
Plan plan(World& world, World& source, const std::vector<std::string>& maps, const std::vector<std::string>& tilesets);

/// The plan in words, for the person to agree to: a line for each part.
std::vector<std::string> describe(const Plan& plan);

/// Imports as one undo step. The next save writes the new files.
/// @param engine  gives the scripts' language, to know the names of this world's scripts
/// @return what came along, a line for each part
std::vector<std::string> run(World& world, World& source, const std::vector<std::string>& maps,
                             const std::vector<std::string>& tilesets, const EngineFinder& engine);

} // namespace world_import

} // namespace jasper
