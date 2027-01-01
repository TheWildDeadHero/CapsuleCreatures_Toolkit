/// @file
/// See bestiary_habitat.h.
#include "compilers/bestiaries/bestiary_habitat.h"

#include <algorithm>

#include "collections.h"
#include "compilers/bestiaries/bestiary_words.h"
#include "compilers/manifests.h"

namespace jasper::bestiaries
{

namespace
{

constexpr size_t kMaxTierValues = UINT16_MAX;

/// What is known of a species in an area.
struct Found
{
   uint32_t needed;
   std::map<int, Fraction> best = {};   ///< The best share for each method.

   void add(int method, uint32_t needs, const Fraction& share)
   {
      needed &= needs;
      auto [known, is_new] = best.try_emplace(method, share);

      if (!is_new && share.is_above(known->second))
      {
         known->second = share;
      }
   }

   HabitatPlace place(int area, const std::vector<RarityTier>& tiers) const
   {
      HabitatPlace made = {.area = area, .conditions = needed};

      for (const auto& [method, share] : best)
      {
         made.methods |= uint32_t{1} << method;
         made.shares.push_back(share);

         if (!tiers.empty())
         {
            made.tiers.push_back(RarityTier::of(share, tiers));
         }
      }

      return made;
   }
};

/// By area.
using FoundAreas = std::map<int, Found>;

/// What the encounters say of every species, by its asset key.
std::map<uint32_t, FoundAreas> find(const encounter_compiler::Encounters& encounters, const std::vector<Area>& areas,
                                    std::vector<std::string>& unplaced)
{
   std::map<std::string, std::vector<int>> areas_of;

   for (int area = 0; area < count_of(areas); area++)
   {
      for (const std::string& map : at(areas, area).maps)
      {
         areas_of[map].push_back(area);
      }
   }

   std::map<int, std::map<int, Fraction>> shares;
   std::map<uint32_t, FoundAreas> found;

   for (const auto& [map, uses] : encounters.uses)
   {
      if (uses.empty())
      {
         continue;
      }

      auto holding = areas_of.find(map);

      if (holding == areas_of.end())
      {
         unplaced.push_back(map);
         continue;
      }

      for (const encounter_compiler::Use& use : uses)
      {
         const encounter_compiler::Table& table = at(encounters.tables, use.table);
         auto known = shares.find(use.table);

         if (known == shares.end())
         {
            known = shares.emplace(use.table, Habitat::shares_of(table)).first;
         }

         for (const encounter_compiler::Entry& entry : table.entries)
         {
            uint32_t key = manifests::asset_key(kSpecies, at(encounters.species, entry.species), "encounter species");

            for (int area : holding->second)
            {
               Found& there = found[key].try_emplace(area, Found{entry.needs}).first->second;
               there.add(use.method, entry.needs, known->second.at(entry.species));
            }
         }
      }
   }

   return found;
}

/// The places with an entry's own changes.
std::vector<HabitatPlace> changed(const std::vector<HabitatPlace>& computed,
                                  const std::optional<HabitatOverride>& change)
{
   if (!change)
   {
      return computed;
   }

   if (change->is_hidden)
   {
      return {};
   }

   auto is_in = [](const std::vector<HabitatPlace>& places, int area)
   {
      return std::ranges::find(places, area, &HabitatPlace::area) != places.end();
   };
   std::vector<HabitatPlace> made = kept(computed, [&](const HabitatPlace& place)
   {
      return std::ranges::find(change->removed, place.area) == change->removed.end();
   });

   for (int area : change->added)
   {
      if (!is_in(computed, area) && !is_in(made, area))
      {
         made.push_back({.area = area});
      }
   }

   std::ranges::stable_sort(made, {}, &HabitatPlace::area);
   return made;
}

} // namespace

bool EntryHabitat::is_hidden() const
{
   return changes && changes->is_hidden;
}

std::map<int, Fraction> Habitat::shares_of(const encounter_compiler::Table& table)
{
   std::map<int, Fraction> best;
   std::set<uint32_t> states;

   for (const encounter_compiler::Entry& entry : table.entries)
   {
      states.insert(entry.needs);
   }

   for (uint32_t active : states)
   {
      std::map<int, int64_t> weights;
      int64_t total = 0;

      for (const encounter_compiler::Entry& entry : table.entries)
      {
         if ((entry.needs & ~active) == 0 && (entry.excludes & active) == 0)
         {
            weights[entry.species] += entry.weight;
            total += entry.weight;
         }
      }

      for (const auto& [species, weight] : weights)
      {
         Fraction share = Fraction::of(weight, total);
         auto [known, is_new] = best.try_emplace(species, share);

         if (!is_new && share.is_above(known->second))
         {
            known->second = share;
         }
      }
   }

   return best;
}

Habitat Habitat::compute(const encounter_compiler::Encounters& encounters, const std::vector<Area>& areas,
                         const std::vector<Entry>& entries,
                         const std::vector<std::optional<HabitatOverride>>& changes,
                         const std::vector<RarityTier>& tiers, const std::string& where)
{
   Habitat made;
   std::map<uint32_t, FoundAreas> found = find(encounters, areas, made.unplaced);
   size_t records = 0;
   size_t values = 0;

   for (size_t i = 0; i < entries.size(); i++)
   {
      std::vector<HabitatPlace> computed;

      if (entries[i].species)
      {
         for (const auto& [area, one] : found[manifests::asset_key(kSpecies, *entries[i].species, "entry species")])
         {
            computed.push_back(one.place(area, tiers));
         }
      }

      std::vector<HabitatPlace> places = changed(computed, changes[i]);
      records += places.size();

      for (const HabitatPlace& place : places)
      {
         values += place.tiers.size();
      }

      made.entries.push_back({std::move(computed), std::move(places), changes[i]});
   }

   if (records > kMaxRecords)
   {
      refuse(where, ": ", records, " habitat records; at most ", kMaxRecords);
   }

   if (values > kMaxTierValues)
   {
      refuse(where, ": ", values, " habitat tier values; at most ", kMaxTierValues);
   }

   made.methods = mapped(encounters.methods, &encounter_compiler::Method::name);
   made.conditions = encounters.conditions;
   made.tiers = mapped(tiers, &RarityTier::name);
   return made;
}

} // namespace jasper::bestiaries
