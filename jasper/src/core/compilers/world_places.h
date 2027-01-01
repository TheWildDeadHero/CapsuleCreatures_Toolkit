/// @file
/// Places a world names: where the game begins, and where the player can fly to.
#pragma once

#include <string>
#include <vector>

#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

/// Where the game begins.
struct WorldStart
{
   int map;      ///< The map's index.
   Cell cell;
   int facing;   ///< A direction's number.

   /// The world's start; throws ManifestError.
   static WorldStart read(const json::Object& world, const std::vector<std::string>& map_names);
};

/// A place the player can fly to.
struct FlightPoint
{
   static constexpr int kMaxPoints = 32;
   static constexpr int kMaxLabel = 16;

   std::string name;
   std::string label;   ///< The name the player sees.
   std::string map;
   Cell cell;
   int facing;          ///< A direction's number.

   /// The world's flight points; throws ManifestError.
   static std::vector<FlightPoint> read(const json::Object& world, const std::vector<std::string>& map_names);
};

/// Checks the world's map groups: their names, and that every map is in one group at most; throws ManifestError.
void check_map_groups(const json::Object& world, const std::vector<std::string>& map_names);

/// The cell in the keys "x" and "y" of an object; throws ManifestError.
Cell read_cell(const json::Object& fields, const std::string& where);

} // namespace jasper
