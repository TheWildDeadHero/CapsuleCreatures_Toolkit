/// @file
/// What the parts of the "world edit" call share, for compare_world_edits.py.
#pragma once

#include <string>
#include <vector>

#include "errors.h"
#include "json/value.h"

namespace jasper
{

class World;

namespace probe
{

using Lines = std::vector<std::string>;

/// What the lists of a part show, and its problems.
struct State
{
   Lines shown;
   Lines problems;
};

/// @name What a request holds, or nothing's stand-in: 0 or an empty text
///@{
inline int number_of(const json::Object& request, const char* key)
{
   return static_cast<int>(request.integer(key, 0));
}

inline std::string text_of(const json::Object& request, const char* key)
{
   return request.text_or(key, "");
}
///@}

inline std::string flag_word(bool flag)
{
   return flag ? "true" : "false";
}

[[noreturn]] inline void refuse_unknown()
{
   throw DocumentError("unknown change");
}

/// @name The parts about scripts: behaviors with interactions, events and objects (world_script_parts.cpp)
///@{
void change_ground(json::Object& data, const json::Object& request);
State ground_state(World& world, const json::Object& request);
void change_events(World& world, const json::Object& request);
State events_state(World& world, const json::Object& request);
void change_objects(json::Object& map, const json::Object& request);
State objects_state(World& world, const json::Object& request);
///@}

/// @name The parts about encounters and the worlds tree (world_table_parts.cpp)
///@{
void change_encounters(World& world, const json::Object& request);
State encounters_state(World& world);
void change_regions(World& world, const json::Object& request);
State regions_state(World& world);
///@}

} // namespace probe

} // namespace jasper
