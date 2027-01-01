/// @file
/// Changes of a map's warps, triggers and signs, and of the world's step hooks. Functions that take a manifest belong
/// inside its document's edit().
#pragma once

#include <array>
#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "compilers/event_compiler.h"
#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper
{

class World;

namespace event_edits
{

/// Every kind, in the order events are listed.
inline constexpr std::array<EventKind, 3> kKinds = {EventKind::Warp, EventKind::Trigger, EventKind::Sign};

inline constexpr std::array<const char*, 2> kRuns = {event_format::kStep, event_format::kImmediate};

/// The map's key that lets its events and objects stand on unpainted cells.
inline constexpr const char* kUnpainted = "unpainted_events";

/// The world's key that names its scripts manifest.
inline constexpr const char* kScripts = "scripts";

/// @name Warp triggers with a meaning of their own
///@{
inline constexpr const char* kLanding = "none";   ///< It never fires: other warps land there.
inline constexpr const char* kArrow = "arrow";
inline constexpr const char* kDoor = "door";
///@}

/// An event with its place in the map's list of its kind.
struct Row
{
   EventKind kind;
   int index;
   json::Object event;
};

/// @name Reading
///@{

/// What an event of a kind is called.
std::string word(EventKind kind);

std::vector<json::Object> events(const json::Object& map, EventKind kind);

/// Every event of a map.
std::vector<Row> rows(const json::Object& map);

/// The events on a cell.
std::vector<Row> rows_at(const json::Object& map, Cell cell);

/// An entry's cell, or nothing when it is damaged.
std::optional<Cell> cell_of(const json::Object& entry);

/// What fires a warp.
std::string trigger_of(const json::Object& warp);

/// Whether a warp trigger takes a direction.
bool is_directed(std::string_view trigger);

std::string describe(EventKind kind, const json::Object& event);

/// Why an immediate trigger can't run its script, or nothing: it runs it to its end at once, so it may not wait.
/// @param waiting  the scripts that may wait
std::optional<std::string> immediate_problem(const json::Object& trigger, const std::set<std::string>& waiting);
///@}

/// @name Events
///@{

/// Adds an event.
/// @return its place in the list of its kind
int add(json::Object& map, EventKind kind, Cell cell, const json::Object& fields = {});

/// Changes fields of an event; null takes one away. Fields that mean nothing without another go with it.
void set(json::Object& map, EventKind kind, int index, const json::Object& fields);
void move(json::Object& map, EventKind kind, int index, Cell cell);

/// Removes an event of a map, inside that map's edit(). Removing a warp renumbers the ones after it; the map's own
/// warps that land on those follow. It is refused while a warp lands on it, or one of another map on a later one.
void remove(World& world, const std::string& map_name, EventKind kind, int index);
///@}

/// @name The map
///@{

/// The outdoor map whose area a map is in: itself unless it names another.
std::string area(const json::Object& map, const std::string& name);

/// Sets the area; nothing, or the map itself: its own.
void set_area(json::Object& map, const std::string& name, const std::optional<std::string>& root);

/// Lets a map's events and objects stand on unpainted cells.
void set_unpainted(json::Object& map, bool is_allowed);
///@}

/// @name The world's step hooks
///@{
std::vector<const json::Object*> hooks(const json::Object& world);
std::string describe_hook(const json::Object& hook);
void add_hook(json::Object& world, const std::string& name, int64_t period);
void remove_hook(json::Object& world, const std::string& name);
///@}

/// What the build would refuse, and events on cells where nobody can stand to use them.
/// @param error    what the event compiler refuses, or nothing
/// @param waiting  the scripts that may wait
/// @param maps     the maps looked at
std::vector<std::string> problems(World& world, const std::optional<std::string>& error,
                                  const std::set<std::string>& waiting, const std::vector<std::string>& maps);

} // namespace event_edits

} // namespace jasper
