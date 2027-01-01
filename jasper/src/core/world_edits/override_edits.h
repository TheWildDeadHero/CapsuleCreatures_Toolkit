/// @file
/// Changes of a map's override sets: cells that look different while a script has the set applied. Functions that take
/// a manifest belong inside its document's edit().
#pragma once

#include <array>
#include <filesystem>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/compiled_map.h"
#include "compilers/images.h"
#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

class World;
class WorldScripts;

namespace override_edits
{

/// The map's key with its sets.
inline constexpr const char* kSets = "override_sets";

/// A set's key with the cells it changes.
inline constexpr const char* kCells = "cells";

/// @name How long a set lasts
///@{
inline constexpr const char* kUntilLeft = "map";   ///< Until the map is left.
inline constexpr const char* kFlag = "flag";       ///< While a flag is set.
inline constexpr const char* kVariable = "var";    ///< While a variable has a value.

inline constexpr std::array<const char*, 3> kKinds = {kUntilLeft, kFlag, kVariable};
///@}

/// The variable's value of a set that names none.
inline constexpr int64_t kUsualValue = 1;

/// How long a set lasts.
struct Persistence
{
   std::string kind = kUntilLeft;
   std::optional<std::string> name = {};   ///< The flag or variable.
   json::Value value = {};                 ///< The variable's value, or null.
};

/// @name Reading
///@{
std::vector<const json::Object*> sets(const json::Object& map);
std::vector<std::string> names(const json::Object& map);

/// A set; throws DocumentError when the map has none of that name.
const json::Object& find(const json::Object& map, const std::string& name);
Persistence persistence(const json::Object& set);

/// A set's cells.
std::vector<const json::Object*> cells(const json::Object& map, const std::string& name);

/// The cell an entry changes, or nothing when it is damaged.
std::optional<Cell> cell_of(const json::Object& entry);
int layer_of(const json::Object& entry);

/// What an entry shows.
/// @param nothing  what is said of one that shows nothing
std::string shown(const json::Object& entry, const std::string& nothing);

/// Every set of the world with its map.
std::vector<std::pair<std::string, std::string>> of_world(World& world);
///@}

/// @name The sets
///@{

/// Adds a set that changes one cell. Its name is unique in the world.
/// @param metatile  what the cell shows, or nothing for none
void add(World& world, const std::string& map, const std::string& name, Cell cell, int layer,
         const std::optional<std::string>& metatile);

/// Removes a set no script names.
void remove(World& world, WorldScripts& scripts, const std::string& map, const std::string& name);

/// Renames a set; the scripts that name it follow. They are part of the undo step where the pages share their files,
/// else they are written at once.
/// @return the sources changed
std::vector<std::string> rename(World& world, WorldScripts& scripts, const std::string& map, const std::string& old,
                                const std::string& name);

void set_persistence(json::Object& map, const std::string& name, const Persistence& wanted);
///@}

/// @name Their cells
///@{

/// Four map entries a cell shows instead of a metatile.
using Entries = std::vector<int64_t>;

/// Changes cells of a layer.
void paint(json::Object& map, const std::string& name, const std::vector<Cell>& cells, int layer,
           const std::optional<std::string>& metatile, const std::optional<Entries>& entries = std::nullopt);

/// Takes cells of a layer out of a set.
/// @return how many there were
int erase(json::Object& map, const std::string& name, const std::vector<Cell>& cells, int layer);
///@}

/// What is wrong with a map's sets, each line starting with how bad it is.
std::vector<std::string> problems(World& world, WorldScripts& scripts, const std::string& map);

/// A picture of the map around a set, or nothing when it can't be drawn.
/// @param is_applied  whether the set's cells show
std::optional<PixelImage> picture(World& world, const std::string& map, const std::string& name, bool is_applied);

} // namespace override_edits

} // namespace jasper
