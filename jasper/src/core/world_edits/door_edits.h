/// @file
/// Changes of the world's door bindings: a door asset on every cell that shows a metatile. Functions that change one
/// belong inside the world document's edit().
#pragma once

#include <array>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

class World;

namespace door_edits
{

inline constexpr const char* kKey = "doors";

/// A binding's fields. Values are given in this order.
inline constexpr std::array<const char*, 3> kFields = {"tileset", "metatile", "door"};

json::Array bindings(const json::Object& world);

void add(json::Object& world, const std::vector<std::string>& values);
void set(json::Object& world, int index, const std::vector<std::string>& values);
void remove(json::Object& world, int index);

/// The doors a world may bind: the game's door assets, and what its bindings name.
std::vector<std::string> door_keys(const World& world);

/// A cell with a door.
struct DoorCell
{
   Cell cell;            ///< The door's bottom-left cell.
   std::string door;
   std::string source;   ///< What gives it the door: "warp 3" or "metatile town/door".
};

/// The cells of a map that show a door: its warps' own, then those a bound metatile gives one.
std::vector<DoorCell> cells(World& world, const std::string& map_name, const std::string& door);

/// The first cell of the world that shows a door, with its map, or nothing.
/// @param first  a map to look at first; empty: none
std::optional<std::pair<std::string, DoorCell>> find(World& world, const std::string& door,
                                                     const std::string& first = {});

} // namespace door_edits

} // namespace jasper
