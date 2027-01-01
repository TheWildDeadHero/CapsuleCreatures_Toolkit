/// @file
/// Compiles the maps' warps, triggers and signs (the engine's tools/event_compiler.py).
#pragma once

#include <array>
#include <cstdint>
#include <limits>
#include <map>
#include <string>
#include <unordered_map>
#include <utility>
#include <vector>

#include "compilers/manifests.h"
#include "compilers/world_bindings.h"
#include "compilers/world_names.h"
#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

/// What stands on a cell for the walker to set off, in the engine's order.
enum class EventKind : int
{
   Warp,
   Trigger,
   Sign,
};

/// An event as the engine reads it.
struct EventRecord
{
   int local;         ///< The cell inside its chunk: x in the low four bits, y in the high ones.
   EventKind kind;
   int elevation;     ///< The level it is on; 0 matches any.
   int direction;     ///< The direction it needs, with the engine's bits for how it is set off.
   int target;        ///< The warp's index or the script's ID.
   int condition;     ///< The flag or variable it depends on, or event_format::kNoCondition.
   int value;         ///< The variable's value it needs.
};

/// Where a warp leads.
struct WarpTarget
{
   int map;           ///< The map's index, or event_format::kDynamicWarp.
   Cell cell;         ///< The cell landed on; a dynamic warp keeps its number in x.
   int transition;    ///< The transition's number, or the default's.
   int number;        ///< The number of the warp landed on.
   Cell origin;       ///< The warp's own cell.
};

/// One map's compiled events.
struct MapEvents
{
   /// A chunk's events in the map's list.
   struct Range
   {
      int first;
      int count;
   };

   int area = 0;                      ///< The index of the outdoor map it belongs to.
   std::vector<EventRecord> events;   ///< By chunk and position.
   std::vector<WarpTarget> warps;     ///< By number.
   std::vector<DoorBinding> doors;    ///< The doors its warps name.
   std::map<int, Range> ranges;       ///< By chunk index.
};

/// Maps by name, their manifests stripped, in the world's order.
using NamedMaps = std::vector<std::pair<std::string, json::Object>>;

/// Where a map's events and objects may stand, from its manifest alone.
class EventGround
{
public:
   explicit EventGround(const json::Object& map);

   /// Chunk positions in the compiled directory's order.
   const std::vector<Cell>& chunks() const;

   /// Whether an event may stand on a cell, or a warp land there: a painted one, or any when the map says so. Throws
   /// ManifestError when the map's setting is not true or false.
   bool allows(Cell cell) const;

private:
   std::vector<Cell> chunks_;
   std::unordered_map<Cell, json::Array, CellHash> rows_;   ///< Each chunk's cells.
   json::Value is_lenient_;
};

/// The keys, words and numbers of events.
namespace event_format
{

inline constexpr int kNoCondition = 0xFFFF;
inline constexpr int kDynamicWarp = 0xFFFF;   ///< The map of a warp whose destination the game decides.
inline constexpr int kMaxElevation = 15;
inline constexpr int kMaxWarps = 255;

/// @name Where cells may be
///@{
inline constexpr int kLeastCell = -16384;
inline constexpr int kMostCell = 16383;
///@}

/// @name The values a variable may hold
///@{
inline constexpr int kLeastValue = std::numeric_limits<int32_t>::min();
inline constexpr int kMostValue = std::numeric_limits<int32_t>::max();
///@}

inline constexpr const char* kDynamic = "dynamic";
inline constexpr const char* kStep = "step";
inline constexpr const char* kImmediate = "immediate";
inline constexpr const char* kAnyFacing = "any";

/// How warps are set off; "none" is a warp only landed on.
inline constexpr std::array<const char*, 5> kWarpTriggers = {kStep, "press", "arrow", "door", "none"};

extern const manifests::Keys kWarpKeys;
extern const manifests::Keys kTriggerKeys;
extern const manifests::Keys kSignKeys;

/// A cell from an entry's "at"; throws ManifestError.
Cell read_cell(const json::Object& entry, const std::string& where);

} // namespace event_format

/// Compiles every map's events; throws ManifestError.
std::map<std::string, MapEvents> compile_events(const NamedMaps& maps, const WorldNames& names);

} // namespace jasper
