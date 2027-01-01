/// @file
/// What a world says about its maps: names for them, levels of darkness and the fade colors of warps. It refuses what
/// the engine's compilers refuse, in their words.
#pragma once

#include <array>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"

namespace jasper
{

/// What a map's compile takes from its world.
struct WorldRules
{
   std::vector<std::string> behaviors;   ///< The world's behavior names, in order.
   std::vector<std::string> tags;        ///< The world's map tags.
   int darkest = 0;                      ///< The world's darkest level.
   std::vector<std::string> kinds;       ///< The world's map kinds.
};

/// What a map says about field actions; reading it throws ManifestError.
struct MapFieldRules
{
   int darkness;           ///< The darkness level (0: lit).
   int tags;               ///< A bit for each of the world's map tags.
   bool is_escape_point;

   /// @param tags     the world's map tags
   /// @param darkest  the world's darkest level
   /// @param where    what messages call the map
   static MapFieldRules read(const json::Object& map, const std::vector<std::string>& tags, int darkest,
                             const std::string& where);

   /// Refuses a map kind the world does not have.
   static void check_kind(const json::Object& map, const std::vector<std::string>& kinds, const std::string& where);
};

/// What a level of darkness looks like.
struct DarknessLevel
{
   int lit;          ///< Half the size of the lit box around the walker, in pixels.
   int brightness;   ///< How dark the rest is (0 to 16).
};

/// A rule for the fade colors of warps between maps of some kinds.
struct FadeRule
{
   /// Kind number that stands for every map.
   static constexpr int kAnyMapKind = 0xFF;

   static constexpr int kMaxRules = 255;
   static constexpr std::array<std::string_view, 2> kColors = {"black", "white"};

   int from;           ///< Kind number of the map left (1 is the world's first).
   int to;             ///< Kind number of the map entered.
   bool is_white_out;  ///< Whether the screen fades out to white rather than black.
   bool is_white_in;   ///< Whether it fades in from white rather than black.
   std::string text;   ///< The rule in words.
};

/// Reads the world's lists. Each throws ManifestError when what it reads breaks a rule.
namespace world_rules
{

inline constexpr int kMaxLitHalf = 255;
inline constexpr int kMaxBrightness = 16;

/// The levels of a world that states none.
inline constexpr std::array<DarknessLevel, 4> kDefaultDarkness = {{{72, 6}, {56, 10}, {40, 13}, {24, 16}}};

/// Reads what a map's compile takes from its world.
WorldRules read(const json::Object& world);

std::vector<std::string> map_kinds(const json::Object& world);
std::vector<std::string> map_tags(const json::Object& world);
std::vector<std::string> object_kinds(const json::Object& world);

/// The darkness levels: level 1 is the first, and a map's darkness goes up to the last.
std::vector<DarknessLevel> darkness_levels(const json::Object& world);

std::vector<FadeRule> fade_rules(const json::Object& world);

/// A list of fade rules.
/// @param place  what messages call one rule, before its number
std::vector<FadeRule> read_fades(const json::Value& value, const std::vector<std::string>& kinds,
                                 const std::string& place);

} // namespace world_rules

} // namespace jasper
