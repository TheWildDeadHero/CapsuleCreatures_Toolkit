/// @file
/// The research function of a bestiary: tasks that give entries points, and the levels the points reach.
#pragma once

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_parameter.h"
#include "compilers/bestiaries/bestiary_parts.h"

namespace jasper::bestiaries
{

/// The values of an entry's counters, by parameter.
using Counters = std::map<int, int64_t>;

int64_t count_in(const Counters& counters, int parameter);

struct ResearchStep
{
   int64_t least;    ///< The counter's value that reaches it.
   int64_t points;
};

struct ResearchTask
{
   /// How many steps an entry has reached.
   int reached(int entry, const Counters& counters) const;
   bool is_for(int entry) const;

   std::string name;
   std::string event;
   std::optional<int> move;
   int counter;                               ///< A parameter.
   std::string counter_name;
   std::vector<ResearchStep> steps;
   std::optional<std::vector<int>> entries;   ///< In their order; nothing: every entry.
};

struct Research
{
   /// @param moves  the battle's moves, or null without a battle
   static Research read(const Function& function, const std::vector<Parameter>& parameters,
                        const std::vector<Entry>& entries, const std::vector<std::string>* moves,
                        const std::string& where);

   int64_t points(int entry, const Counters& counters) const;
   int level(int64_t points) const;

   std::string name;
   std::vector<ResearchTask> tasks;
   std::vector<int64_t> levels;
};

} // namespace jasper::bestiaries
