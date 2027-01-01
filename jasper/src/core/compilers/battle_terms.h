/// @file
/// The words a game has for the engine's battle concepts, such as "Monster" for a creature (the terms section of the
/// battle data; the engine's tools/battlec/texts.py).
#pragma once

#include <string>
#include <string_view>
#include <utility>
#include <vector>

#include "json/value.h"

namespace jasper::battle_terms
{

/// The section, and its key that names the rule for plurals the game leaves out.
inline constexpr const char* kSection = "terms";
inline constexpr const char* kPluralKey = "plural";

/// Most characters of a word.
inline constexpr size_t kLongest = 24;

struct Term
{
   std::string one;
   std::string many;

   bool operator==(const Term&) const = default;
};

/// Terms by concept, in the engine's order.
using Terms = std::vector<std::pair<std::string, Term>>;

/// The rules for plurals; the first is what a game that names none has.
const std::vector<std::string>& plural_rules();

/// The plural of a word. "english" derives it from the last word's ending; any other rule keeps the word.
std::string plural_of(const std::string& word, std::string_view rule);

/// The engine's own words.
const Terms& standard();

/// The game's words over the engine's. What the build would refuse shows as the engine's word.
Terms shown(const json::Object& battle);

/// The game's words over the engine's; throws ManifestError where the build would refuse them.
Terms compile(const json::Value& section, const std::string& where);

} // namespace jasper::battle_terms
