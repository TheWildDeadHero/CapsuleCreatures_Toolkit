/// @file
/// Checks species, their fields and passive slots.
#pragma once

#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/name_index.h"

namespace jasper::battles::species_compiler
{

inline constexpr int kMaxLearnset = 255;
inline constexpr int kMaxLearnPerLevel = 4;
inline constexpr int kMaxFields = 16;
inline constexpr int kMaxFieldBits = 31;

/// The name space of the species' asset keys.
inline constexpr const char* kKeySpace = "species";

/// What a species names.
struct Scope
{
   const NameIndex& types;
   const NameIndex& passives;
   const NameIndex& moves;
   const std::vector<std::string>& growth;      ///< The growth curves' names.
   std::vector<std::string> stats;
   const std::vector<PassiveSlot>& slots;
   const std::vector<SpeciesField>& fields;
};

/// Checks the passive slots; throws ManifestError, as all of these do.
/// @param most  how many the platform has
std::vector<PassiveSlot> compile_slots(const json::Value& value, int most, const std::string& where);

std::vector<SpeciesField> compile_fields(const json::Value& value, const std::string& where);

/// The value of a field, given as a number or a name.
int field_value(const json::Value& value, const SpeciesField& field, const std::string& where);

/// Checks the species.
/// @return them in the order of their keys
std::vector<SpeciesInfo> compile(const json::Array& entries, const Scope& scope, int level_max, int types_per_species,
                                 const std::string& where, const BattleTexts& texts);

/// The number of a passive slot, given as a number or a name.
int slot_of(const json::Value& value, const std::vector<PassiveSlot>& slots, const std::string& where);

} // namespace jasper::battles::species_compiler
