/// @file
/// What a world ties to its scripts and assets: doors on metatiles, scripts that run on kinds of ground, who comes when
/// several objects see the player, and which sprite covers the other.
#pragma once

#include <array>
#include <optional>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/world_names.h"
#include "json/value.h"
#include "worlds/direction.h"
#include "worlds/map_format.h"

namespace jasper
{

/// How sprites of different rows and levels cover each other.
struct DrawOrder
{
   static constexpr int kMaxByte = 255;
   static constexpr int kLeastBias = -128;
   static constexpr int kMostBias = 127;
   static constexpr int kMaxWrap = 256;

   std::vector<int> base;   ///< A starting value for each level.
   int bias;                ///< Pixels added to the bottom edge first.
   int mask;                ///< The bits of a sprite's bottom edge that count.
   int row_shift;           ///< The row's height, as a power of two.
   int rows;
   int row_step;
   int add;

   /// The engine's own rule: a number by its key, used for what a world leaves out.
   static int missing(std::string_view key);

   /// The world's rule, or nothing for the engine's own.
   static std::optional<DrawOrder> read(const json::Object& world);
};

/// A door asset on every cell that shows a metatile.
struct DoorRule
{
   static constexpr const char* kAnyTileset = "*";
   static constexpr const char* kNameSpace = "door";

   std::string tileset;
   std::string metatile;
   uint32_t key;   ///< The door asset's key.

   /// The text of a value that names a door asset ("door:NAME"), or null.
   static const std::string* reference(const json::Value& value);

   /// A door reference's key.
   static uint32_t key_of(const std::string& reference, const std::string& where);

   /// The world's rules, in order.
   static std::vector<DoorRule> read(const json::Object& world);
};

/// A door asset on a map: on every cell that shows a metatile, or on a warp's cell.
struct DoorBinding
{
   static constexpr int kMaxBindings = 255;

   uint32_t key;                  ///< The door asset's key.
   std::optional<int> metatile;   ///< The metatile's place in the map's dictionary, or nothing for a warp's door.
   std::optional<Cell> cell;      ///< The warp's cell, or nothing for a metatile's door.

   /// A map's doors: those of its warps first, then the rules' by metatile; throws ManifestError.
   /// @param dictionary  the map's metatiles ("tileset/name")
   /// @param warps       the doors its warps name
   static std::vector<DoorBinding> of_map(const std::string& name, const std::vector<std::string>& dictionary,
                                          const std::vector<DoorRule>& rules, std::vector<DoorBinding> warps = {});
};

/// A script that runs when the player acts on a kind of ground.
struct Interaction
{
   static constexpr int kAnyVehicle = 0xFF;

   /// The flag number of a rule without one.
   static constexpr int kNoFlag = 0xFFFF;

   int behavior;
   int script;
   int facing;            ///< direction::kAny: any.
   int vehicle;           ///< kAnyVehicle: any.
   int flag;              ///< The flag that must be set, or kNoFlag.
   bool is_same_level;    ///< Whether only ground on the player's level counts.
   bool is_after_actions; ///< Whether the field actions get their turn first.

   /// The world's rules, in order.
   static std::vector<Interaction> read(const json::Object& world, const std::vector<std::string>& behaviors,
                                        const std::vector<std::string>& classes, const WorldNames& names);
};

/// What happens when several spotters see the player at once.
struct SpotterRule
{
   /// Who comes first, in the engine's order.
   static constexpr std::array<std::string_view, 2> kOrders = {"nearest", "local"};

   int script;
   int positions;   ///< How many may come at once.
   int order;       ///< The place in kOrders.

   /// The world's rule, or nothing without one.
   static std::optional<SpotterRule> read(const json::Object& world, const WorldNames& names);
};

} // namespace jasper
