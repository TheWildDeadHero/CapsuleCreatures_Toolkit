/// @file
/// Changes of a map's objects: its people, spotters and pickups, with their event pages and move routes. Scripts name
/// an object by its place in the map's list. Functions that change one belong inside the map's edit().
#pragma once

#include <array>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"
#include "worlds/map_format.h"

namespace jasper::object_edits
{

/// @name The map's keys
///@{
inline constexpr const char* kStacked = "stacked_objects";
inline constexpr const char* kView = "object_view";
///@}

/// The sides of an object view, in the order they are listed.
inline constexpr std::array<const char*, 4> kViewSides = {"left", "right", "up", "down"};

/// The route a custom movement starts with.
const std::vector<std::string>& new_steps();

/// An object with its place in the map's list.
struct Row
{
   int index;
   json::Object object;

   std::string name() const;
};

/// A page of an object, or the object itself (nothing).
using Page = std::optional<int>;

/// @name Reading
///@{

/// A map's objects; a damaged entry is left out, but it keeps its number.
std::vector<Row> rows(const json::Object& map);

/// The objects on a cell.
std::vector<Row> rows_at(const json::Object& map, Cell cell);

/// An object by its place in the list, or nothing.
std::optional<Row> find(const json::Object& map, int index);

json::Array pages(const json::Object& object);

/// A field's value, or what it is when it is left out.
json::Value value(const json::Object& object, const std::string& key);
bool is_spotter(const json::Object& object);

/// The number of the direction it faces.
int facing(const json::Object& object);

/// The cells a spotter looks at.
std::vector<Cell> sight_cells(const json::Object& object);
///@}

/// @name Objects
///@{

/// Adds an object.
/// @param name  its name, or nothing for a new one
/// @return its place in the list
int add(json::Object& map, Cell cell, const std::optional<std::string>& name = std::nullopt,
        const json::Object& fields = {});

/// Changes fields of an object; null takes one away. A sight and the flag that ends it are its spotter's, and an
/// object without a sight is none.
void set(json::Object& map, int index, const json::Object& fields);
void rename(json::Object& map, int index, const std::string& name);
void move(json::Object& map, int index, Cell cell);

/// Removes an object.
/// @return the names of the ones after it, whose numbers went down by one
std::vector<std::string> remove(json::Object& map, int index);

/// A move route as it is set; what is not given stays as it was.
struct Route
{
   std::vector<std::string> steps;
   std::optional<bool> repeats = {};
   std::optional<bool> skips = {};
};

/// Sets the move route of an object or one of its pages, which makes its movement custom; nothing takes it away.
void set_route(json::Object& map, int index, Page page, const std::optional<Route>& route);

/// Sets one movement option of an object or one of its pages; nothing takes it away.
void set_option(json::Object& map, int index, Page page, const std::string& option, std::optional<bool> is_on);
///@}

/// @name Pages
///@{

/// Adds a page after the object's others.
/// @return its place in the list
int add_page(json::Object& map, int index, const json::Object& when, const json::Object& fields);

/// Changes conditions and fields of a page; null takes one away.
/// @param when  the conditions that change, or nothing
void set_page(json::Object& map, int index, int page, const std::optional<json::Object>& when,
              const json::Object& fields = {});

/// Moves a page in the list; the later ones win.
void move_page(json::Object& map, int index, int page, int place);
void remove_page(json::Object& map, int index, int page);
///@}

/// @name The map
///@{

/// Sets how many cells left, right, up and down of the player objects appear in; nothing: they are all there at once.
void set_view(json::Object& map, const std::optional<std::vector<int64_t>>& view);

/// Lets the map's objects share cells, for data whose flags keep one of them there at a time.
void set_stacked(json::Object& map, bool is_allowed);
///@}

} // namespace jasper::object_edits
