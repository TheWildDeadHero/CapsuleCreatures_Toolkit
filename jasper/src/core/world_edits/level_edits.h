/// @file
/// Changes of the world's elevation levels. Functions that change one belong inside the world document's edit().
#pragma once

#include <array>
#include <functional>
#include <optional>
#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::level_edits
{

inline constexpr const char* kKey = "elevations";

/// A level as the editor shows it.
struct Row
{
   std::string name;
   json::Value meets;       ///< The levels it meets, as written.
   std::string on_arrive;
   int64_t priority;
   std::vector<int> met;    ///< The numbers of the levels it meets, or none when the levels do not compile.
};

/// What the engine says about the levels and movement modes, or nothing when they fit.
std::optional<std::string> problem(const json::Object& world);

/// Runs a change of the levels or modes, and refuses it when they fit before and do not after.
void guarded(json::Object& world, const std::function<void()>& change);

/// Whether the world leaves its levels to the engine's rule.
bool are_default(const json::Object& world);

std::vector<Row> rows(const json::Object& world);

/// Sets a field: which levels it meets, what arriving does, or its sprite priority.
void set(json::Object& world, int level, const std::string& field, const json::Value& value);

/// Renames a level; the other levels' lists follow.
void rename(json::Object& world, int level, const std::string& name);

/// What was typed for the levels one meets: a word, or a list such as "1, bridge".
json::Value typed_meets(const std::string& text);

} // namespace jasper::level_edits
