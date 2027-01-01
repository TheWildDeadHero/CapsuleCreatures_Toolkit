/// @file
/// Edits of the world's worlds tree: worlds, their regions, their subregions, and the maps in those. In a world with a
/// tree every map is in exactly one subregion, and these edits keep that true.
///
/// A level is addressed by its kind and its name, which is unique among the levels of its kind. Functions that change
/// the world belong inside its document's edit().
#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/world_tree.h"
#include "json/value.h"

namespace jasper
{

/// The kinds of level, from the top.
enum class LevelKind
{
   World,
   Region,
   Subregion,
};

inline constexpr std::array<LevelKind, 3> kLevelKinds = {LevelKind::World, LevelKind::Region, LevelKind::Subregion};

/// "world", "region" or "subregion".
std::string_view name_of(LevelKind kind);

/// A kind by its name, or nothing.
std::optional<LevelKind> level_kind(std::string_view name);

/// Which level is meant.
struct LevelRef
{
   LevelKind kind = LevelKind::World;
   std::string name;

   bool operator==(const LevelRef&) const = default;
};

/// A node of the world's maps by its tree: a map, or a level with its content.
struct LevelNode
{
   std::string name;
   std::optional<LevelKind> kind;     ///< Nothing for a map.
   std::vector<LevelNode> children;   ///< A level's levels or maps.
};

/// Where a map is; a part is empty when the map is in no level of that kind.
struct MapPlace
{
   std::string world;
   std::string region;
   std::string subregion;
};

namespace world_regions
{

/// The source of a rule a level gives itself, in level_rules().
inline constexpr std::string_view kHere = "here";

/// @name Reading
///@{

/// Whether the world has a tree.
bool has_tree(const json::Object& world);

/// The levels of a kind, in tree order.
std::vector<const json::Object*> levels(const json::Object& world, LevelKind kind);

/// A level, or null.
const json::Object* find(const json::Object& world, const LevelRef& level);

/// The level a level is in, or nothing (a world, or an unknown level).
std::optional<LevelRef> parent_of(const json::Object& world, const LevelRef& level);

/// Where a map is.
MapPlace place_of(const json::Object& world, const std::string& map_name);

/// The world's maps by its tree; maps in no subregion come last.
std::vector<LevelNode> tree(const json::Object& world, const std::vector<std::string>& map_names);

/// The name a player sees of a level, or nothing.
std::optional<std::string> label_of(const json::Object& level);

/// A level's own value of a rule, or null.
json::Value rule_of(const json::Object& level, const TreeRule& rule);

/// Every rule as a level's maps get it: the level's own, else what the levels above give.
std::vector<RuleValue> level_rules(const json::Object& world, const LevelRef& level);

/// Whether the world lets shown names repeat.
bool duplicates_allowed(const json::Object& world);
///@}

/// @name The map tags, map kinds and locations that rules use
///@{

/// Whether fade rules name a map kind.
bool do_fades_name(const json::Value& fades, std::string_view kind);

/// The levels whose rules use a name, with the rule, such as "region 'north' tags".
/// @param keys  the rules to look at
std::vector<std::string> users_of(const json::Object& world, const std::vector<std::string>& keys,
                                  const std::string& name);

/// Renames a map kind in fade rules.
void rename_in_fades(json::Value& fades, std::string_view old_name, const std::string& name);

/// Renames a name in the levels' rules.
void rename_in_rules(json::Object& world, const std::vector<std::string>& keys, const std::string& old_name,
                     const std::string& name);
///@}

/// @name Changing the tree
///@{

/// Adds an empty level.
/// @param parent  the name of the level to put it in (ignored for a world)
void add_level(json::Object& world, const LevelRef& level, const std::string& parent);

void rename_level(json::Object& world, const LevelRef& level, const std::string& name);

/// Removes a level that holds no map; the last world takes the tree with it.
void remove_level(json::Object& world, const LevelRef& level);

/// Puts a map at the end of a subregion, out of the one it was in.
void move_map(json::Object& world, const std::string& map_name, const std::string& subregion);

/// Puts a new map into the start map's subregion, or into the first one when the start map is in none. A world without
/// a tree stays as it is.
/// @param subregion  the subregion to use instead (empty: none)
void place_new_map(json::Object& world, const std::string& map_name, const std::string& subregion = "");

/// Builds the tree from the map groups, which stay: one world; each top-level group a region; its own maps, and each
/// of its subgroups, a subregion. Maps in no group go to a region and subregion "other".
/// @param world_name  the new world's name (empty: the manifest's id)
void build_from_groups(json::Object& world, const std::string& world_name = "");
///@}

/// @name Changing a level
///@{

/// Sets the name a player sees (blank: none).
void set_label(json::Object& world, const LevelRef& level, const std::string& label);

/// Sets a rule of a level (null clears it).
void set_rule(json::Object& world, const LevelRef& level, const std::string& rule, const json::Value& value);
///@}

/// @name Advanced configuration
///@{

/// Lets shown names repeat, or not.
void allow_duplicates(json::Object& world, bool allowed);

/// Sets a map's own value of an advanced rule (null clears it).
void set_map_rule(json::Object& map, const std::string& rule, const json::Value& value);
///@}

/// A rule's value as editors show it.
std::string shown_value(const TreeRule& rule, const json::Value& value);

/// A value as people type it: JSON, or a bare word, which is a name.
json::Value typed_value(const std::string& text);

} // namespace world_regions

} // namespace jasper
