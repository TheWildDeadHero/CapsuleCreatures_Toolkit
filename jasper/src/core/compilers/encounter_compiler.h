/// @file
/// Compiles the world's encounter methods, conditions and tables (the engine's tools/encounter_compiler.py).
#pragma once

#include <array>
#include <compare>
#include <cstdint>
#include <filesystem>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/fraction.h"
#include "compilers/manifest_sources.h"
#include "compilers/species.h"
#include "json/value.h"

namespace jasper::encounter_compiler
{

/// Schema of encounter files.
inline constexpr const char* kSchema = "capsule.encounters/1";

/// @name How encounters start, in the engine's order
///@{
inline constexpr const char* kStep = "step";
inline constexpr const char* kScript = "script";
inline constexpr std::array<const char*, 2> kTriggers = {kStep, kScript};
///@}

/// @name Limits
///@{
inline constexpr int kMaxSlots = 16;
inline constexpr int kMaxMethods = 16;
inline constexpr int kMaxConditions = 32;
inline constexpr int kMaxEntries = 64;
inline constexpr int kMaxModifiers = 8;
inline constexpr int kMaxWeight = 65535;
///@}

/// Multipliers are fixed point numbers with this many binary places.
inline constexpr int kFixedShift = 8;

/// A way encounters start.
struct Method
{
   std::string name;
   int trigger;    ///< Its place in kTriggers.
   int vehicles;   ///< A bit per vehicle class it works for; none for script methods.
};

/// A multiplier of an entry's weight while a condition holds.
struct Modifier
{
   int condition;    ///< The condition's number.
   int64_t factor;   ///< The multiplier; 256 is 1.

   auto operator<=>(const Modifier&) const = default;
};

/// What a table may give.
struct Entry
{
   int species;
   int lowest;
   int highest;
   int weight;
   uint32_t needs;     ///< A bit per condition that must hold.
   uint32_t excludes;  ///< A bit per condition that must not.
   std::vector<Modifier> modifiers;

   auto operator<=>(const Entry&) const = default;

   /// The largest weight it can reach.
   int64_t most_weight() const;
};

/// The odds a trigger starts an encounter, n in m.
struct Rate
{
   int n;
   int m;

   auto operator<=>(const Rate&) const = default;
};

/// A table with its odds.
struct Table
{
   Rate rate;
   std::vector<Entry> entries;

   auto operator<=>(const Table&) const = default;
};

/// A map's use of a table.
struct Use
{
   int slot;     ///< The encounter number painted on cells.
   int method;   ///< The method's number.
   int table;    ///< The table's index.
};

/// What a world's encounters compile to.
struct Encounters
{
   std::vector<Method> methods;
   std::vector<std::string> conditions;
   std::vector<Table> tables;                       ///< The distinct tables.
   std::map<std::string, std::vector<Use>> uses;    ///< The tables each map uses.
   std::vector<std::string> species;                ///< The species by number; empty when no table needed them.
   std::vector<std::string> shared;                 ///< The shared tables' names.
};

/// A map's name and file.
using MapFile = std::pair<std::string, std::filesystem::path>;

/// Compiles the tables of maps; throws ManifestError.
/// @param world       the stripped world manifest
/// @param world_path  its file, which the paths in it start from
/// @param classes     the vehicle class names
/// @param maps        the maps to compile, in the world's order
Encounters compile(const json::Object& world, const std::filesystem::path& world_path,
                   const std::vector<std::string>& classes, const std::vector<MapFile>& maps,
                   const ManifestSources& sources);

/// @name Parts of a manifest, checked; each throws ManifestError
///@{

/// A world's encounter methods; a world without any has steps.
std::vector<Method> read_methods(const json::Value& value, const std::vector<std::string>& classes);

/// A world's encounter conditions.
std::vector<std::string> read_conditions(const json::Value& value);

/// A table's entries.
std::vector<Entry> read_entries(const json::Value& value, const Species& species,
                                const std::vector<std::string>& conditions, const std::string& where);

/// Odds, from "1/144", "12.5%", [n, m], 0.5 or 1.
Rate read_rate(const json::Value& value, const std::string& where);

/// A number that isn't negative: 3, 0.5, "1/2" or "50%".
Fraction read_fraction(const json::Value& value, const std::string& where);

/// A multiplier as a fixed point number, rounded to the nearest.
int64_t read_multiplier(const json::Value& value, const std::string& where);
///@}

} // namespace jasper::encounter_compiler
