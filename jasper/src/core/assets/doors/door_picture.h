/// @file
/// Draws a door's frames, alone or on a map.
#pragma once

#include <optional>
#include <string>

#include "compilers/assets/asset_records.h"
#include "compilers/images.h"
#include "worlds/map_format.h"
#include "worlds/world.h"

namespace jasper::door_picture
{

/// A frame without a map, in shades of gray.
/// @param frame  the frame, or nothing for the closed door (an empty picture)
PixelImage alone(const CompiledDoor& door, std::optional<size_t> frame);

/// A frame on a map with the cells around it, or nothing when the map does not compile.
/// @param anchor  the door's bottom-left cell
/// @param frame   the frame, or nothing for the closed door
std::optional<PixelImage> on_map(World& world, const std::string& map_name, Cell anchor, const CompiledDoor& door,
                                 std::optional<size_t> frame);

} // namespace jasper::door_picture
