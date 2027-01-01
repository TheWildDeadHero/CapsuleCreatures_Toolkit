/// @file
/// Every map's events and objects, and the world's step hooks.
#pragma once

#include <map>
#include <string>
#include <vector>

#include "compilers/event_compiler.h"
#include "compilers/object_compiler.h"
#include "compilers/step_hooks.h"
#include "compilers/world_names.h"
#include "json/value.h"

namespace jasper
{

struct WorldEvents
{
   std::map<std::string, MapEvents> events;   ///< By map.
   WorldObjects objects;
   std::vector<StepHook> hooks;

   /// Compiles them from the maps' manifests alone, for tilesets are not needed; throws ManifestError.
   /// @param world  the world's stripped manifest
   /// @param names  the names of the scripts manifest
   static WorldEvents compile(const json::Object& world, const NamedMaps& maps, const WorldNames& names);
};

/// A name as part of a C++ constant of the engine's generated header: capitals, with other characters as underscores.
std::string constant_name(const std::string& name);

} // namespace jasper
