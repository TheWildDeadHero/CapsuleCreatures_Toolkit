/// @file
/// Where a bestiary's entries live, computed from the world's encounter tables.
#pragma once

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <vector>

#include "compilers/bestiaries/bestiary_parts.h"
#include "compilers/bestiaries/bestiary_values.h"
#include "compilers/encounter_compiler.h"
#include "compilers/fraction.h"

namespace jasper::bestiaries
{

/// An area an entry lives in.
struct HabitatPlace
{
   int area;
   uint32_t methods = 0;                 ///< A bit per encounter method.
   uint32_t conditions = 0;              ///< A bit per condition it always needs.
   std::vector<Fraction> shares = {};    ///< Of the tables, for each method.
   std::vector<int> tiers = {};          ///< The same as rarities; none without tiers.
};

struct EntryHabitat
{
   bool is_hidden() const;

   std::vector<HabitatPlace> computed;
   std::vector<HabitatPlace> places;             ///< With the entry's changes.
   std::optional<HabitatOverride> changes;
};

struct Habitat
{
   /// The best share of a table that each species can have; species by number.
   static std::map<int, Fraction> shares_of(const encounter_compiler::Table& table);

   /// @param changes  what each entry changes
   static Habitat compute(const encounter_compiler::Encounters& encounters, const std::vector<Area>& areas,
                          const std::vector<Entry>& entries,
                          const std::vector<std::optional<HabitatOverride>>& changes,
                          const std::vector<RarityTier>& tiers, const std::string& where);

   std::vector<EntryHabitat> entries;
   std::vector<std::string> methods;
   std::vector<std::string> conditions;
   std::vector<std::string> tiers;
   std::vector<std::string> unplaced;   ///< Maps with encounters that no area has.
};

} // namespace jasper::bestiaries
