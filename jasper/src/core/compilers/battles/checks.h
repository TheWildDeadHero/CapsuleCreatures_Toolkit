/// @file
/// The checks every section of a battle's data uses, with the engine compilers' wording.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "compilers/fraction.h"
#include "compilers/manifests.h"
#include "json/json_text.h"
#include "json/value.h"

namespace jasper::battles
{

using manifests::Keys;
using manifests::refuse;

/// A text as the game holds it.
using Codes = std::vector<int>;

inline constexpr int64_t kU8Max = UINT8_MAX;
inline constexpr int64_t kU16Max = UINT16_MAX;
inline constexpr int64_t kI16Max = INT16_MAX;
inline constexpr int kNone8 = UINT8_MAX;       ///< "None" in 8 bits.
inline constexpr int kNone16 = UINT16_MAX;     ///< "None" in 16 bits.
inline constexpr int64_t kQ8One = 256;         ///< x1 as a multiplier with 8 bits after the point.
inline constexpr int kPercent = 100;           ///< The whole of a percentage.
inline constexpr size_t kPair = 2;             ///< Entries of a pair.

/// A value as Python's repr() shows it.
inline std::string quote(const json::Value& value)
{
   return json::repr(value);
}

/// A value as Python's str() shows it.
inline std::string shown(const json::Value& value)
{
   return json::words(value);
}

/// @return whether Python counts a value as true
bool is_true(const json::Value& value);

/// Names with commas between them, or a word for none.
std::string listed(const std::vector<std::string>& names, std::string_view missing = "none");

/// What a key of a value holds; null when it is no object.
json::Value value_in(const json::Value& value, std::string_view key);

/// The object a value is; anything else is damaged data.
const json::Object& object_in(const json::Value& value);

/// The text a key holds; anything else is damaged data.
const std::string& text_in(const json::Object& object, std::string_view key);

/// Refuses anything but an object with known keys.
const json::Object& check_keys(const json::Value& value, const Keys& allowed, const std::string& where);

/// The keys of an object that are not among some, sorted.
std::vector<std::string> unknown_keys(const json::Object& object, const std::vector<std::string>& known);

/// A whole number inside a range.
int integer(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where);

/// A whole number inside a range that may pass 32 bits.
int64_t whole(const json::Value& value, int64_t lowest, int64_t highest, const std::string& where);

/// True or false, or a default when the key is missing.
bool flag(const json::Object& from, std::string_view key, bool missing, const std::string& where);

/// A list, or an empty one when the key is missing. The engine's tools go through the letters of a text and the keys
/// of an object too, and refuse the first one.
json::Array list_of(const json::Object& from, std::string_view key);

/// The key of an asset named "namespace:NAME".
uint32_t asset_key(const json::Value& value, const std::string& where);

/// The position of a name among some, or a refusal.
int choice(const json::Value& value, const std::vector<std::string>& names, const std::string& where,
           std::string_view rule = "one of");

/// A name out of some, or a refusal that lists them.
std::string one_of(const json::Value& value, const std::vector<std::string>& names, const std::string& where);

/// The position of a name among some, or -1.
int position(const std::vector<std::string>& names, const json::Value& value);

/// A list of different names.
std::vector<std::string> name_list(const json::Value& value, const std::string& where);

/// Whether a text is a lower-case identifier, as stats, pools and fields are named.
bool is_identifier(const json::Value& value);

/// A fraction given as "1/8", "50%" or a number.
Fraction fraction(const json::Value& value, const std::string& where);

/// A multiplier with 8 bits after the point, rounded to the nearest.
int q8(const json::Value& value, const std::string& where, int64_t lowest = 0, int64_t highest = kI16Max);

/// Odds: `number` in `of`.
struct Odds
{
   int number = 0;
   int of = 0;

   bool operator==(const Odds&) const = default;
};

/// Odds given as "1/3", "30%" or [n, m].
Odds odds(const json::Value& value, const std::string& where, int64_t most = kU16Max);

/// A C++ name made of any name: capitals and underscores.
std::string ident(const std::string& name);

} // namespace jasper::battles
