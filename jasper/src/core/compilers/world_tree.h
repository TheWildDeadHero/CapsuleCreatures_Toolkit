/// @file
/// The world manifest's "worlds" tree (worlds, regions, subregions) and the rules its levels give their maps. The map
/// compiler reads a map of such a world with those rules filled in: WorldTree::resolved_map().
///
/// It refuses what the engine's world_tree.py refuses in one map or in the tree. The engine's totals over all maps
/// (rule modules, fade rules) are left to the game's build.
#pragma once

#include <array>
#include <filesystem>
#include <map>
#include <memory>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// How a rule's values combine down the tree.
enum class RuleCombine
{
   Nearest,   ///< The nearest level that gives one wins.
   Names,     ///< Every level's names join, the world's first; {"replace": names} starts over.
   Fades,     ///< Every level's fade rules count, the nearest first.
};

/// One rule a level may give its maps. A level's rule and a map's own value have the same key.
struct TreeRule
{
   std::string_view key;
   std::string_view group;   ///< The group of a level's rules it is in.
   RuleCombine combine;
   bool is_tree_only;        ///< Whether a map may have the key only in a world with a tree.
   bool is_advanced;         ///< Whether a map's own value is advanced configuration.
   std::string_view help;    ///< One line for the editor.
};

/// Every rule, in the order editors list them.
inline constexpr std::array<TreeRule, 11> kTreeRules = {{
   {"can_run", "field", RuleCombine::Nearest, false, false,
    "running allowed (default true)"},
   {"darkness", "field", RuleCombine::Nearest, false, false,
    "darkness level on entering (default 0)"},
   {"tags", "field", RuleCombine::Names, false, false,
    "the world's map tags the maps carry"},
   {"escape_point", "field", RuleCombine::Nearest, false, false,
    "outdoors: warps from here record the escape point"},
   {"flight_menu", "field", RuleCombine::Nearest, true, true,
    "which recorded flight points the flight menu lists"},
   {"encounters", "encounters", RuleCombine::Nearest, false, false,
    "the maps' encounter tables file"},
   {"rule_modules", "battle", RuleCombine::Names, true, false,
    "rule modules battles started here load"},
   {"location", "presentation", RuleCombine::Nearest, false, false,
    "the location (name banner, preview)"},
   {"kind", "presentation", RuleCombine::Nearest, false, false,
    "the map kind (fade colors, battles' map kind)"},
   {"transition", "presentation", RuleCombine::Nearest, true, true,
    "the transition of warps that name none"},
   {"fade_rules", "presentation", RuleCombine::Fades, true, true,
    "fade rules for warps leaving the maps"},
}};

/// Which recorded flight points a flight menu may list.
inline constexpr std::array<std::string_view, 4> kFlightMenus = {"all", "world", "region", "subregion"};

/// The transitions a warp may use.
inline constexpr std::array<std::string_view, 7> kTransitions = {
   "none", "fade", "white", "mosaic", "wipe_h", "wipe_v", "box",
};

/// A rule by its key, or null.
const TreeRule* tree_rule(std::string_view key);

/// What a rule comes to at some place, and what gave the value.
struct RuleValue
{
   const TreeRule* rule;
   json::Value value;    ///< The value, or null when nothing gives one.
   std::string source;   ///< What gave it, e.g. "region 'north'"; empty when nothing did.
};

/// A checked tree.
class WorldTree
{
public:
   /// The world manifest key of the tree.
   static constexpr std::string_view kKey = "worlds";

   /// What a map's own value is called as a source.
   static constexpr std::string_view kMapSource = "map";

   /// The key of a list of names that starts over instead of joining the levels above.
   static constexpr std::string_view kReplaceKey = "replace";

   /// Reads and checks a world's tree; throws ManifestError when it or the advanced configuration breaks a rule.
   /// @param world      the world manifest
   /// @param map_names  the world's maps
   /// @return the tree, or null when the world has none
   static std::shared_ptr<const WorldTree> read(const json::Object& world, const std::vector<std::string>& map_names);

   /// Every rule a map comes to; throws ManifestError when a value only the tree reads breaks a rule.
   /// @param name  the map
   /// @param map   its manifest
   std::vector<RuleValue> rules_of(const std::string& name, const json::Object& map) const;

   /// The location the levels give a map's place, or empty.
   std::string location_of(const std::string& name) const;

   /// A world, region or subregion.
   struct Place
   {
      std::string kind;                 ///< kWorld, kRegion or kSubregion.
      std::string name;
      int index;                        ///< Its number among those of its kind.
      std::optional<int> region = {};   ///< The number of the region it is in, itself if it is one.
      int world = 0;                    ///< The number of its world.

      /// How messages name it.
      std::string label() const;

      /// Whether it is another place or in it.
      bool is_in(const Place& other) const;
   };

   static constexpr const char* kWorld = "world";
   static constexpr const char* kRegion = "region";
   static constexpr const char* kSubregion = "subregion";

   /// Every world, then every region, then every subregion.
   std::vector<Place> places() const;

   /// A place by its name, or nothing.
   std::optional<Place> find(const std::string& kind, const std::string& name) const;

   /// The nearest place that holds all of some maps, or nothing when none of them is in the tree; throws ManifestError
   /// when they are in several worlds.
   std::optional<Place> place_of(const std::vector<std::string>& maps, const std::string& where) const;

   /// A map as the compilers read it, with the values its levels give filled in.
   /// @param name        the map
   /// @param map         its manifest
   /// @param map_path    its file
   /// @param world_path  the world file, which the levels' files are relative to
   json::Object resolved_map(const std::string& name, const json::Object& map, const std::filesystem::path& map_path,
                             const std::filesystem::path& world_path) const;

private:
   class Reader;

   /// One world, region or subregion.
   struct Level
   {
      std::string kind;
      std::string name;
      int index;                          ///< Its number among those of its kind.
      std::string title;                  ///< How messages name it.
      std::optional<std::string> shown;   ///< The name a player sees, or nothing.
      json::Object rules;                 ///< Its rules out of their groups, checked.
      const Level* parent;                ///< The level above it, or null.
   };

   /// The world's names that rules refer to.
   struct Lists
   {
      std::vector<std::string> tags;
      std::vector<std::string> kinds;
      std::vector<std::string> locations;
      int64_t darkest = 0;

      /// The world's map kinds as it gives them, which fade rules check anew.
      json::Object kinds_source = {};
   };

   WorldTree() = default;

   static Place placed(const Level& level);

   /// The levels a map is in, nearest first.
   std::vector<const Level*> levels_of(const std::string& name) const;

   /// Refuses a value a rule may not have.
   void check_rule(const TreeRule& rule, const json::Value& value, const std::string& where) const;
   void check_fades(const json::Value& value, const std::string& where) const;

   Lists lists_;

   /// The levels, each at an address of its own.
   std::vector<std::unique_ptr<const Level>> levels_;
   std::map<std::string, const Level*> subregion_of_;
};

} // namespace jasper
