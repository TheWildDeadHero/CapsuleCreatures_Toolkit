/// @file
/// What a compiled bestiary says of an entry, for the Bestiary tab.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "bestiaries/bestiary.h"

namespace jasper::bestiary_views
{

inline constexpr const char* kUnseen = "unseen";

/// An area of a habitat.
struct HabitatRow
{
   std::string area;
   std::vector<std::string> methods;
   std::vector<std::string> conditions;
   std::vector<std::string> tiers;
   std::vector<Fraction> shares;
};

struct HabitatView
{
   std::vector<HabitatRow> computed;
   std::vector<HabitatRow> areas;       ///< With the entry's changes.
   std::vector<std::string> added;
   std::vector<std::string> removed;
   bool is_hidden;
};

/// A level of the worlds tree.
struct HabitatLevel
{
   std::string kind;
   std::string name;
   bool is_lived_in;
   std::vector<std::string> areas;   ///< Those in it.
};

struct TaskProgress
{
   std::string task;
   std::string counter;
   int64_t value;
   int reached;
   int steps;
   int64_t points;
};

struct ResearchView
{
   std::vector<TaskProgress> tasks;
   int64_t points;
   int level;
   int levels;
};

/// The counters' values by their names.
using CounterValues = std::map<std::string, int64_t>;

/// The states an entry can have in a dex.
const std::vector<std::string>& dex_states();

/// @name Each is nothing when the bestiary doesn't compile or has no such function; each throws DocumentError
///@{
std::optional<HabitatView> habitat(const Bestiary& bestiary, const std::string& key);
std::vector<HabitatLevel> habitat_levels(const Bestiary& bestiary, const std::string& key);

/// Where the areas are in the worlds tree, by area.
OrderedMap<std::string> area_places(const Bestiary& bestiary);

/// The most common tier of an entry on each map it lives on; nothing for one without tiers.
OrderedMap<std::optional<int>> map_tiers(const Bestiary& bestiary, const std::string& key);

std::optional<std::vector<bestiaries::EntryItem>> held_items(const Bestiary& bestiary, const std::string& key);
int held_item_outcomes(const Bestiary& bestiary);

/// What an entry shows at some progress. @param key  the entry whose research counts, or nothing
std::vector<std::pair<std::string, bool>> reveal_preview(const Bestiary& bestiary, const std::string& state,
                                                         const CounterValues& counters,
                                                         const std::optional<std::string>& key = {});
std::optional<ResearchView> research_preview(const Bestiary& bestiary, const std::string& key,
                                             const CounterValues& counters);
///@}

} // namespace jasper::bestiary_views
