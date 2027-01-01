/// @file
/// What imported maps bring along besides their cells: encounter tables, events, objects, override sets and locations.
/// Each function changes the new maps, or the world inside its document's edit(), and returns lines that tell what came
/// along and what was left out.
#pragma once

#include <filesystem>
#include <map>
#include <string>
#include <vector>

#include "json/value.h"
#include "world_edits/world_scripts.h"

namespace jasper
{

class World;

namespace imported_parts
{

/// A map as it will be in this world.
struct NewMap
{
   std::string old_name;
   std::string name;
   json::Object data;
};

using NewMaps = std::vector<NewMap>;

/// A file that has to be adopted once the import has worked.
struct NewFile
{
   json::Object data;
   std::filesystem::path path;
};

/// Brings the maps' encounter tables, with the shared tables, methods and conditions they use. A world that names no
/// battle data gets the other world's.
/// @param files  gets the new tables' files
std::vector<std::string> encounters(World& world, World& source, NewMaps& maps, std::vector<NewFile>& files);

/// Keeps the events, objects and override sets whose maps, scripts, flags and variables this world has. Warps between
/// imported maps follow their new names and numbers.
std::vector<std::string> events(World& world, const WorldScripts::Names& names, NewMaps& maps);

/// Brings the locations the maps name, with their banner styles and the conditions of their previews.
std::vector<std::string> locations(World& world, const World& source, NewMaps& maps);

} // namespace imported_parts

} // namespace jasper
