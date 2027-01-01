/// @file
/// A map's metatile dictionary (the "tileset/metatile" names its cells index), the tilesets it draws from and its
/// behavior dictionary. A dictionary lists the metatiles painted, or is "all": every metatile of the map's tilesets.
///
/// Functions that change a map belong inside its document's edit().
#pragma once

#include <functional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// A tileset's metatile names in order (none for a tileset the world does not have).
using MetatileNames = std::function<std::vector<std::string>(const std::string& tileset)>;

namespace map_dictionary
{

/// The tileset of a "tileset/metatile" name.
std::string tileset_of(const std::string& name);

/// Whether a map's dictionary is every metatile of its tilesets.
bool uses_all(const json::Object& map);

/// The tilesets a map draws from: its list, or without one the tilesets its dictionary uses.
/// @param world_tilesets  the world's tilesets: without a list, theirs is the order (empty: the dictionary's)
std::vector<std::string> tilesets(const json::Object& map, const std::vector<std::string>& world_tilesets = {});

/// A map's dictionary, resolved.
std::vector<std::string> names(const json::Object& map, const MetatileNames& metatiles);

/// The dictionary index of a metatile, added when missing. A map that lists its tilesets takes only theirs.
int index_of(json::Object& map, const std::string& name, const MetatileNames& metatiles);

/// Drops dictionary entries no layer or border uses, renumbering the cells.
void compact(json::Object& map);

/// Sets the tilesets a map draws from. Refused while metatiles of a tileset left out are still painted. An "all"
/// dictionary is renumbered, so the map shows the same metatiles.
void set_tilesets(json::Object& map, const std::vector<std::string>& new_tilesets,
                  const std::vector<std::string>& world_tilesets, const MetatileNames& metatiles);

/// Makes a map's dictionary "all", or the list of metatiles painted; the map looks the same.
void set_uses_all(json::Object& map, bool all, const MetatileNames& metatiles);

/// Renumbers the cells of a map that uses every metatile after the order of a tileset's metatiles has changed.
/// @param before     the tileset's metatiles as they were
/// @param metatiles  every tileset's metatiles as they are now
/// @return whether the map's numbers follow that order at all
bool follow(json::Object& map, const std::string& tileset, const std::vector<std::string>& before,
            const MetatileNames& metatiles);

/// Follows a metatile's new name in the map's own list.
void rename_metatile(json::Object& map, const std::string& old_name, const std::string& new_name);

/// A map's behavior dictionary; without one it is the world's first behavior.
std::vector<std::string> behaviors(const json::Object& map, const std::vector<std::string>& world_behaviors);

/// The behavior name of a painted cell ("?" past the dictionary).
std::string behavior_name(const json::Object& map, int64_t cell, const std::vector<std::string>& world_behaviors);

/// The behavior dictionary index of a world behavior, added when missing.
int behavior_index(json::Object& map, const std::string& name, const std::vector<std::string>& world_behaviors);

/// Drops behavior entries no cell uses, renumbering the cells. Entry 0 always stays: new cells have it.
void compact_behaviors(json::Object& map);

} // namespace map_dictionary

} // namespace jasper
