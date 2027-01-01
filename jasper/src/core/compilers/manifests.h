/// @file
/// Checks every compiler shares, with the engine compilers' wording.
#pragma once

#include <cstdint>
#include <set>
#include <string>
#include <string_view>
#include <vector>

#include "errors.h"
#include "json/value.h"
#include "text.h"

namespace jasper::manifests
{

/// The keys an object may have.
using Keys = std::set<std::string, std::less<>>;

/// Refuses a manifest with a message of several pieces.
template <typename... Pieces>
[[noreturn]] void refuse(const Pieces&... pieces)
{
   throw ManifestError(message(pieces...));
}

/// Where the text a value holds is in a list, or -1.
int place_in(const std::vector<std::string>& names, const json::Value& value);

/// The names a world declares, for a message, or "none declared".
std::string declared(const std::vector<std::string>& names);

/// A key's true or false, or false when it is missing.
bool flag(const json::Object& fields, std::string_view key, const std::string& where, bool missing = false);

/// A copy without editor-only data.
json::Value strip(const json::Value& value);

/// A map without its plugins' connector blocks, which are checked on their own.
json::Object map_without_extensions(const json::Object& map);

/// Refuses anything but an object with known keys.
/// @return the object
const json::Object& check_keys(const json::Value& value, const Keys& allowed, const std::string& where);

/// A whole number inside a range.
int integer(const json::Value& value, int lowest, int highest, const std::string& where);

/// A list, or an empty one when the key is missing.
json::Array list(const json::Object& from, std::string_view key, const std::string& problem);

/// The 32-bit key of an asset: a hash of its namespace and its name in capitals, runs of spaces counted as one.
uint32_t asset_key(std::string_view name_space, const std::string& name, const std::string& where);

/// Whether a manifest's path is absolute on any system the tools run on: "/x", "C:..." or "//server/share", also
/// written with backslashes.
bool is_absolute(const std::string& path);

} // namespace jasper::manifests
