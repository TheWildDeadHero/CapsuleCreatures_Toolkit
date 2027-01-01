/// @file
/// See world_places.h.
#include "compilers/world_places.h"

#include <algorithm>
#include <cstdint>
#include <map>
#include <set>

#include "compilers/manifests.h"
#include "errors.h"
#include "json/json_text.h"
#include "text.h"
#include "unicode.h"
#include "worlds/direction.h"
#include "worlds/map_groups.h"

namespace jasper
{

using manifests::refuse;

namespace
{

const manifests::Keys kStartKeys = {"map", "x", "y", "facing"};
const manifests::Keys kPointKeys = {"name", "label", "map", "x", "y", "facing"};

int read_facing(const json::Object& fields, const std::string& where)
{
   std::optional<int> facing = direction::read(fields.get("facing", "down"));

   if (!facing)
   {
      throw ManifestError(message(where, ": facing must be one of ", direction::kListed));
   }

   return *facing;
}

const manifests::Keys kGroupKeys = {"name", "maps", "groups"};

/// Checks a list of groups and the groups in them.
/// @param group_of  the group each map seen so far is in
void check_groups(const json::Value& value, const std::string& where, size_t depth,
                  const std::vector<std::string>& map_names, std::map<std::string, std::string>& group_of)
{
   if (value.array() == nullptr)
   {
      refuse(where, ": groups must be a list");
   }

   if (depth > map_groups::kMaxDepth)
   {
      refuse(where, ": map groups nest at most ", map_groups::kMaxDepth, " deep");
   }

   std::set<std::string> names;
   size_t i = 0;

   for (const json::Value& group : *value.array())
   {
      std::string at = message(where, " ", i++);
      const json::Object& fields = manifests::check_keys(group, kGroupKeys, at);
      const std::string* name = fields.text("name");

      if (name == nullptr || trimmed(*name).empty() || name->find('/') != std::string::npos)
      {
         refuse(at, ": needs a name without '/'");
      }

      if (!names.insert(*name).second)
      {
         refuse(at, ": two groups named ", json::repr(*name), " side by side");
      }

      std::string place = message(where, " ", json::repr(*name));

      for (const json::Value& map : manifests::list(fields, "maps", place + ": maps must be a list of map names"))
      {
         if (manifests::place_in(map_names, map) < 0)
         {
            refuse(place, ": unknown map ", json::repr(map));
         }

         auto [other, is_new] = group_of.emplace(*map.text(), *name);

         if (!is_new)
         {
            refuse(place, ": map ", json::repr(map), " is already in group ", json::repr(other->second));
         }
      }

      check_groups(fields.get("groups", json::Array()), place + " group", depth + 1, map_names, group_of);
   }
}

} // namespace

void check_map_groups(const json::Object& world, const std::vector<std::string>& map_names)
{
   std::map<std::string, std::string> group_of;
   check_groups(world.get("map_groups", json::Array()), "world map_groups", 1, map_names, group_of);
}

Cell read_cell(const json::Object& fields, const std::string& where)
{
   int x = manifests::integer(fields.get("x"), INT16_MIN, INT16_MAX, where + " x");
   int y = manifests::integer(fields.get("y"), INT16_MIN, INT16_MAX, where + " y");
   return {x, y};
}

WorldStart WorldStart::read(const json::Object& world, const std::vector<std::string>& map_names)
{
   const std::string where = "world start";
   const json::Object& start = manifests::check_keys(world.get("start"), kStartKeys, where);
   const std::string* map = start.text("map");
   int index = map != nullptr ? index_of(map_names, *map) : -1;

   if (index < 0)
   {
      throw ManifestError(message(where, ": unknown map ", json::repr(start.get("map"))));
   }

   int facing = read_facing(start, where);
   return {index, read_cell(start, where), facing};
}

std::vector<FlightPoint> FlightPoint::read(const json::Object& world, const std::vector<std::string>& map_names)
{
   json::Value listed = world.get("flight_points", json::Array());

   if (listed.array() == nullptr || listed.array()->size() > static_cast<size_t>(kMaxPoints))
   {
      throw ManifestError(message("world: flight_points must be a list of at most ", kMaxPoints));
   }

   std::vector<FlightPoint> points;

   for (const json::Value& value : *listed.array())
   {
      std::string where = message("world flight point ", points.size());
      const json::Object& fields = manifests::check_keys(value, kPointKeys, where);
      const std::string* name = fields.text("name");
      bool is_own = name != nullptr && is_identifier(*name) &&
                    std::none_of(points.begin(), points.end(), [&](const FlightPoint& p) { return p.name == *name; });

      if (!is_own)
      {
         throw ManifestError(message(where, ": needs a name of its own (an identifier)"));
      }

      std::string place = message(where, " (", *name, ")");
      json::Value label = fields.get("label", *name);
      size_t length = label.text() != nullptr ? character_count(*label.text()) : 0;

      if (length < 1 || length > static_cast<size_t>(kMaxLabel))
      {
         throw ManifestError(message(place, ": label: 1 to ", kMaxLabel, " letters"));
      }

      const std::string* map = fields.text("map");

      if (map == nullptr || !contains(map_names, *map))
      {
         throw ManifestError(message(place, ": unknown map ", json::repr(fields.get("map"))));
      }

      int facing = read_facing(fields, place);
      points.push_back({*name, *label.text(), *map, read_cell(fields, where), facing});
   }

   return points;
}

} // namespace jasper
