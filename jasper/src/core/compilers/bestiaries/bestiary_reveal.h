/// @file
/// The reveal function of a bestiary: what an entry shows at some progress.
#pragma once

#include <cstdint>
#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_parameter.h"
#include "compilers/bestiaries/bestiary_parts.h"
#include "compilers/bestiaries/bestiary_research.h"

namespace jasper::bestiaries
{

struct RevealTest
{
   std::string kind;     ///< kSeen, kCaught, kAtLeast or kResearchLevel.
   int parameter = 0;
   int64_t least = 0;
};

struct RevealRule
{
   std::vector<int> subjects;        ///< Parameters and functions, as scripts number them.
   std::vector<RevealTest> tests;    ///< All must hold.
};

/// How far the player is with an entry.
struct EntryProgress
{
   bool is_seen = false;
   bool is_caught = false;
   Counters counters = {};
   int research_level = 0;
};

struct Reveal
{
   static Reveal read(const Function& function, const std::vector<Function>& functions,
                      const std::vector<Parameter>& parameters, const std::string& where);

   /// Whether an entry shows a parameter or function.
   bool shows(int subject, const EntryProgress& progress) const;

   std::string name;
   std::vector<RevealRule> rules;
};

} // namespace jasper::bestiaries
