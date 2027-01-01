/// @file
/// What a game's scripts take from its world: the names of its maps, levels and lists, and what the world itself uses.
#pragma once

#include <functional>
#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/world_places.h"
#include "json/value.h"
#include "scripts/script_battle.h"

namespace jasper
{

class ScriptWorld
{
public:
   using Names = std::vector<std::string>;

   /// Reads a map's manifest by its path in the world; nothing when it can't be read (checking the map says so).
   using Load = std::function<std::optional<json::Object>(const std::string& path)>;

   /// Reads a world; throws ManifestError.
   static ScriptWorld read(const json::Object& world, const Load& load);

   Names maps;                                 ///< By index.
   Names vehicles;
   std::map<std::string, Names> lists;         ///< The names field actions can be used on, by the world's list.
   std::vector<FlightPoint> flight_points;
   int darkest = 0;                            ///< The number of the darkest level.
   bool is_dark = false;                       ///< Whether a map starts dark.
   bool has_escape = false;                    ///< Whether one records where to escape to.
   Names override_sets;                        ///< The override sets of all maps, in the world's order.
   Names plots;
   Names crops;
   std::map<std::string, Names> levels;        ///< The levels of the worlds tree by kind; a level's place is its index.
   std::set<ScriptName> uses;                  ///< The flags and variables the maps use.

private:
   void note_field(const json::Object& fields);
   void note(ScriptName::Kind kind, const json::Value& name);
   void read_map(const json::Object& map);
   void read_tree(const json::Object& world);
};

} // namespace jasper
