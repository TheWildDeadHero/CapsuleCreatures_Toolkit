/// @file
/// What the fields of map objects and their pages may hold, checked as they are entered. Refusals throw DocumentError.
#pragma once

#include <optional>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "json/value.h"

namespace jasper::object_checks
{

inline constexpr const char* kSpritePrefix = "sprite:";
inline constexpr const char* kStanding = "static";
inline constexpr const char* kAction = "action";

/// What an object may do while it walks, and whether it does when it says nothing.
struct Option
{
   std::string name;
   bool is_normal;
};

const std::vector<Option>& options();

/// The movements an object may have: a schedule needs the world clock, which the engine doesn't have yet.
const std::vector<std::string>& movements();

/// Whether a movement keeps to a range; 0 on an axis leaves it open.
bool is_ranged(std::string_view movement);

/// The settings a movement takes.
const std::set<std::string, std::less<>>& settings_of(const std::string& movement);

/// The steps of a text, one per line; empty lines and those that start with # are left out.
std::vector<std::string> steps(const std::string& text);

/// Why steps are no route, or nothing.
/// @param flags  the flags they may name, or null when those aren't known
std::optional<std::string> route_error(const std::vector<std::string>& steps, bool repeats, bool skips,
                                       const std::vector<std::string>* flags = nullptr);

/// Checks one field of an object or page.
/// @return its value as it is stored
json::Value checked(const std::string& key, const json::Value& value);

/// Refuses a number outside a range.
void check_number(const json::Value& value, int64_t least, int64_t most, const std::string& what);
void check_option(const std::string& name);

/// Refuses keys that are not known.
/// @param problem  what the message says before them
/// @param listed   what it says before the known ones
void check_keys(const json::Object& fields, const std::vector<std::string>& known, const std::string& problem);

} // namespace jasper::object_checks
