/// @file
/// The nurseries of a test save: the creatures they hold and the result that waits.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "bytes.h"
#include "compilers/battles/battle_info.h"

namespace jasper::battle_edits
{

/// A creature a nursery holds, as a save stores it.
struct HeldRecord
{
   int64_t level;
   int64_t gained;   ///< The experience it gained there.
   Bytes record;
};

struct NurseryRecords
{
   std::map<int64_t, HeldRecord> held;    ///< By slot.
   std::optional<Bytes> result;
};

/// A creature to leave in a nursery.
struct LeftCreature
{
   std::string species;
   int64_t level;
   int64_t gained;
};

/// Nurseries are named, or there is one without a name; no name also means the first.
namespace save_nursery
{

using Name = std::optional<std::string>;

inline constexpr const char* kGained = "gained";

int64_t slots(const BattleProject& project, const Name& name);

/// The creatures in a nursery in the order of their slots; the pointers last until the save changes.
std::vector<const json::Object*> held(const Document& save, const BattleProject& project, const Name& name);

/// What waits to be taken home, or null.
const json::Object* result(const Document& save, const BattleProject& project, const Name& name);

/// @name Changes; they throw DocumentError
///@{
void put(Document& save, const BattleProject& project, const Name& name, int64_t slot, const LeftCreature& creature);
void take(Document& save, const BattleProject& project, const Name& name, int64_t slot);

/// @param species  nothing for no result
/// @param hatch    the steps left when it is an egg
void set_result(Document& save, const BattleProject& project, const Name& name,
                const std::optional<std::string>& species, std::optional<int64_t> hatch);
///@}

/// What is wrong with the nurseries, and with the eggs in the boxes.
std::vector<std::string> problems(const Document& save, const BattleProject& project);

/// The records by nursery; throws DocumentError.
std::map<int, NurseryRecords> records(const Document& save, const battles::BattleInfo& battle);

} // namespace save_nursery

} // namespace jasper::battle_edits
