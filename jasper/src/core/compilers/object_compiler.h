/// @file
/// Compiles the maps' objects (the engine's tools/object_compiler.py).
#pragma once

#include <array>
#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/event_compiler.h"
#include "compilers/route_compiler.h"
#include "compilers/world_names.h"
#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

/// The keys, words and numbers of map objects.
namespace object_format
{

inline constexpr int kNone = event_format::kNoCondition;   ///< No script, flag or variable.
inline constexpr int kNoRoute = 0xFFFF;
inline constexpr int kNoSelf = 0xFFFF;                     ///< No self switches.

/// The movement types, in the engine's order.
const std::vector<std::string>& movements();

/// What sets an object's script off, in the engine's order.
const std::vector<std::string>& triggers();

/// The settings of the movements that take some.
const std::map<std::string, manifests::Keys>& movement_settings();

const std::vector<std::string>& delays();
const std::vector<std::string>& paces();
const std::vector<std::string>& self_switches();

inline constexpr const char* kCustom = "custom";
inline constexpr const char* kSchedule = "schedule";   ///< Not in the engine yet.

/// @name Limits
///@{
inline constexpr int kMaxObjects = 15;
inline constexpr int kMaxViewObjects = 64;   ///< On a map with an object view.
inline constexpr int kMaxSight = 8;
inline constexpr int kMaxRange = 15;
///@}

/// Directions a turning object may choose from, and the legs of a circuit.
inline constexpr size_t kTwoChoices = 2;
inline constexpr size_t kLegs = 4;

/// @name What an object has when it names none
///@{
inline constexpr int kDefaultSpeed = 2;
inline constexpr int kDefaultFrequency = 3;
inline constexpr int kRangeRowShift = 4;
inline constexpr int kFrequencyShift = 4;
inline constexpr int kDefaultRange = 1 | 1 << kRangeRowShift;   ///< One cell each way.
inline constexpr int kDefaultMotion = kDefaultSpeed | kDefaultFrequency << kFrequencyShift;
///@}

} // namespace object_format

/// A map object's movement: its type, range, route and settings.
struct ObjectMovement
{
   int movement = 0;
   int range = object_format::kDefaultRange;
   int route = object_format::kNoRoute;
   int argument = 0;
   int flags = 0;
};

/// A page of a map object: what it replaces while its conditions hold.
struct ObjectPage
{
   /// @name The parts of an object a page may replace, as bits of `fields`
   ///@{
   static constexpr int kSprite = 1;
   static constexpr int kScript = 2;
   static constexpr int kMovement = 4;
   static constexpr int kFacing = 8;
   static constexpr int kTrigger = 16;
   static constexpr int kMotion = 32;
   static constexpr int kOptions = 64;
   static constexpr int kHidden = 128;
   ///@}

   int flag = object_format::kNone;
   int variable = object_format::kNone;
   int value = 0;
   bool needs_equal = false;
   int self_mask = 0;   ///< The self switches it needs: A is bit 0.

   int fields = 0;
   uint32_t sprite = 0;
   int script = object_format::kNone;
   ObjectMovement movement = {};
   int facing = 0;
   int trigger = 0;
   int motion = object_format::kDefaultMotion;
   int options = route_compiler::kDefaultOptions;

   bool replaces(int field) const;
};

/// A compiled map object.
struct ObjectRecord
{
   std::string name;
   uint32_t sprite = 0;
   Cell cell = {};
   int elevation = 0;
   int facing = 0;
   ObjectMovement movement = {};
   int motion = 0;
   int options = 0;
   int trigger = 0;
   int script = object_format::kNone;
   int flag = object_format::kNone;          ///< The flag that hides it.
   int kind = 0;                             ///< Its kind's number; 0 is none.
   int sight = 0;                            ///< How far a spotter sees; 0 when it is none.
   int until = object_format::kNone;         ///< The flag that ends a spotter's sight.
   bool is_pair = false;
   int self_base = object_format::kNoSelf;   ///< The first of its self switches among the world's.
   int first_page = 0;                       ///< Its first page in the map's list.
   int page_count = 0;
};

/// One map's compiled objects.
struct MapObjects
{
   std::vector<ObjectRecord> objects;
   std::vector<ObjectPage> pages;
   std::vector<std::vector<uint8_t>> routes;   ///< The move routes, equal ones once.
};

/// A world's compiled objects.
struct WorldObjects
{
   std::map<std::string, MapObjects> maps;
   int self_bits = 0;   ///< How many self switches they use.
};

/// Compiles every map's objects; throws ManifestError.
/// @param kinds     the world's object kinds
/// @param vehicles  the world's vehicle class names
WorldObjects compile_objects(const NamedMaps& maps, const WorldNames& names, const std::vector<std::string>& kinds,
                             const std::vector<std::string>& vehicles);

} // namespace jasper
