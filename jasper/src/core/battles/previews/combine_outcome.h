/// @file
/// What a combination method makes of some inputs.
#pragma once

#include <cstdint>
#include <optional>
#include <string>
#include <vector>

namespace jasper::battle_edits
{

/// A result a combination can have.
struct CombineOption
{
   int rule;                                     ///< The rule it comes from.
   std::optional<std::string> species;           ///< Nothing for one drawn from a group.
   std::optional<int> group;                     ///< The group it is drawn from.
   int64_t level;
   int64_t fee;
   int64_t weight;                               ///< Against the other results.
   bool by_chance;                               ///< Whether its rule only holds by chance.
   std::optional<std::string> group_name = {};
};

/// An entry of a list that a result can take over.
struct PassedEntry
{
   int64_t value;
   std::string name;
   int64_t amount;
};

/// What a result can take over in one of its lists.
struct PassedList
{
   std::string role;
   int limit;                                    ///< How many entries it takes.
   std::string chooser;                          ///< Who picks them.
   std::vector<PassedEntry> entries;             ///< The candidates.
};

struct CombineOutcome
{
   static constexpr const char* kOk = "ok";

   std::string status = kOk;                     ///< kOk, or why it is refused.
   std::optional<int> slot = {};                 ///< The input that is refused.
   std::vector<int64_t> quantities = {};         ///< How many of each item it takes; 0 for creatures.
   std::optional<int> rule = {};                 ///< The rule that gives the result.
   std::optional<std::string> species = {};
   std::optional<int> group = {};                ///< The group a species is drawn from.
   std::optional<std::string> group_name = {};
   int64_t level = 0;
   int64_t odds = 0;
   int64_t fee = 0;
   bool by_chance = false;                       ///< Whether a rule that only holds by chance can change the result.
   std::vector<int> chances = {};                ///< The rules that only hold by chance.
   std::vector<CombineOption> options = {};      ///< The results that are offered.
   std::string chooser = {};                     ///< Who picks among the results.
   std::vector<std::string> moves = {};          ///< The moves the result can take over.
   std::vector<PassedList> lists = {};           ///< The lists the result can take over.
};

} // namespace jasper::battle_edits
