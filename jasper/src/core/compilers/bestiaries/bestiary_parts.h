/// @file
/// The entries, areas, dexes and functions of a bestiary.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/fraction.h"
#include "json/value.h"

namespace jasper::bestiaries
{

struct Entry
{
   std::string key;
   std::optional<std::string> species;
};

/// A part of the world as the bestiary shows it.
struct Area
{
   std::string name;
   std::vector<std::string> maps;
};

struct Dex
{
   std::string name;
   std::optional<std::vector<int>> entries;                         ///< From 1, in its order; nothing: every entry.
   std::optional<std::pair<std::string, std::string>> scope;        ///< A level of the worlds tree: kind and name.
   bool is_from_habitat = false;                                    ///< Whether the habitat gives its entries.
};

/// A rarity: encounters with at least a share of a table.
struct RarityTier
{
   std::string name;
   Fraction least;

   /// The tier of a share.
   static int of(const Fraction& share, const std::vector<RarityTier>& tiers);
};

struct Function
{
   std::string name;
   std::string kind;
   std::vector<RarityTier> tiers;   ///< A habitat's, the most common first.
   json::Object source;
};

/// @name Each part, checked; they throw ManifestError
///@{
std::vector<Entry> read_entries(const json::Value& value, const std::string& where);

/// @param world_maps  the world's maps, or null when they aren't known
std::vector<Area> read_areas(const json::Value& value, const std::string& where,
                             const std::vector<std::string>* world_maps);
std::vector<Dex> read_dexes(const json::Value& value, const std::vector<Entry>& entries, const std::string& where);
std::vector<Function> read_functions(const json::Value& value, const std::string& where);
///@}

/// The function of a kind, or null.
const Function* function_of(const std::vector<Function>& functions, const std::string& kind);

/// The place of an entry, or -1.
int place_of_entry(const std::vector<Entry>& entries, const json::Value& key);

} // namespace jasper::bestiaries
