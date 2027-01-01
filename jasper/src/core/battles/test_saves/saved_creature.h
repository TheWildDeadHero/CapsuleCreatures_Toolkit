/// @file
/// A creature in a test save: its species and level, and the steps left when it is an egg.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "bytes.h"
#include "compilers/battles/battle_info.h"

namespace jasper::battle_edits::saved_creature
{

inline constexpr const char* kSlot = "slot";
inline constexpr const char* kSpecies = "species";
inline constexpr const char* kLevel = "level";
inline constexpr const char* kHatch = "hatch";
inline constexpr int64_t kNewLevel = 5;

/// The highest level a record holds.
int64_t most_level(const BattleProject& project);

/// The most steps an egg can have left; 0 without eggs.
int64_t most_steps(const BattleProject& project);

/// Refuses a species the battle doesn't have.
void check_species(const BattleProject& project, const std::string& species);

/// Makes a creature an egg, or none. Throws DocumentError. @param steps  the steps left, or nothing for no egg
void set_hatch(const BattleProject& project, json::Object& creature, std::optional<int64_t> steps);

/// What is wrong with a creature. @param where  what stands before each message
std::vector<std::string> problems(const BattleProject& project, const json::Object& creature,
                                  const std::string& where);

/// A creature's record; throws DocumentError.
Bytes record(const battles::BattleInfo& battle, const json::Object& creature, int64_t missing_level);

/// A number within bounds; throws DocumentError for another.
int64_t limited(int64_t value, int64_t lowest, int64_t highest, const std::string& what);

/// The slot a creature is in, or -1.
int64_t slot_of(const json::Object& creature);

/// Creatures in the order of their slots.
std::vector<const json::Object*> in_order(std::vector<const json::Object*> creatures);

} // namespace jasper::battle_edits::saved_creature
