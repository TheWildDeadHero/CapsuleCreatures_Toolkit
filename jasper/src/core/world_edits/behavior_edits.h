/// @file
/// Changes of the world's behaviors: what ground does to who walks on it. Functions that change one belong inside the
/// world document's edit().
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::behavior_edits
{

inline constexpr const char* kKey = "behaviors";

/// A behavior as the editor shows it.
struct Row
{
   std::string name;
   bool is_solid;
   std::optional<std::vector<std::string>> passable;   ///< The movement modes that enter it; nothing: every one.
   std::string kind;
   std::optional<std::string> direction;               ///< A ledge's or push's.
   std::vector<std::string> walls;
};

std::vector<Row> rows(const json::Object& world);

/// The names of the world's behaviors; without a list the engine's own.
std::vector<std::string> names(const json::Object& world);

/// Adds a behavior that every mode enters.
void add(json::Object& world, const std::string& name);

/// Sets what a behavior does to the walker. The kinds exclude each other.
/// @param direction  a ledge's or push's (empty: none)
void set_kind(json::Object& world, const std::string& name, const std::string& kind, const std::string& direction);

/// Sets the sides of its cells that no step crosses, leaving or entering.
void set_walls(json::Object& world, const std::string& name, const std::vector<std::string>& sides);

/// Sets whether nothing enters its cells.
void set_solid(json::Object& world, const std::string& name, bool is_solid);

/// Sets the movement modes that may enter its cells; nothing: every one.
void set_passable(json::Object& world, const std::string& name, const std::optional<std::vector<std::string>>& modes);

} // namespace jasper::behavior_edits
