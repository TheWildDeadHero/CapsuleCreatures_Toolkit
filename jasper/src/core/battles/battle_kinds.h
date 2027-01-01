/// @file
/// The kinds of named entries a battle has.
#pragma once

#include <string>
#include <vector>

#include "json/value.h"

namespace jasper::battle_edits::battle_kinds
{

inline constexpr const char* kTypes = "types";
inline constexpr const char* kCategories = "categories";
inline constexpr const char* kMoves = "moves";
inline constexpr const char* kSpecies = "species";
inline constexpr const char* kParties = "parties";
inline constexpr const char* kPresenters = "presenters";
inline constexpr const char* kPassives = "passives";
inline constexpr const char* kItems = "items";
inline constexpr const char* kStatuses = "statuses";
inline constexpr const char* kWeathers = "weathers";
inline constexpr const char* kTraits = "traits";
inline constexpr const char* kFormats = "formats";

inline constexpr int64_t kNewBaseStat = 50;        ///< Each stat of a new species.
inline constexpr int64_t kNewResourceBase = 10;    ///< What a new move gives of a resource.

struct Kind
{
   std::string key;        ///< The list its entries are in.
   std::string singular;   ///< One of them, as messages say it.
   bool is_logic;          ///< Whether effect logic can name it.
};

const std::vector<Kind>& all();

/// A kind by its list; throws DocumentError for an unknown one.
const Kind& of(const std::string& kind);

/// One entry of a kind as messages say it; the kind itself when it is unknown.
std::string singular(const std::string& kind);

/// What a new entry of a kind starts with, besides its name.
json::Object new_entry(const std::string& kind);

} // namespace jasper::battle_edits::battle_kinds
