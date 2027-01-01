/// @file
/// The storage boxes of a test save.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "bytes.h"
#include "compilers/battles/battle_info.h"

namespace jasper::battle_edits::save_boxes
{

/// The boxed creatures in the order of their slots; the pointers last until the save changes.
std::vector<const json::Object*> of(const Document& save);

/// The box the player has open.
int64_t current(const Document& save);

/// @name Changes; they throw DocumentError
///@{
/// Puts a creature in the first free slot of the open box, or of any box.
void put(Document& save, const BattleProject& project, const std::string& species, int64_t level);
void remove(Document& save, int64_t slot);

/// @param steps  the steps left until it hatches, or nothing for no egg
void set_egg(Document& save, const BattleProject& project, int64_t slot, std::optional<int64_t> steps);
void set_current(Document& save, const BattleProject& project, int64_t box);
///@}

std::vector<std::string> problems(const Document& save, const BattleProject& project);

/// The records by slot; throws DocumentError.
std::map<int64_t, Bytes> records(const Document& save, const battles::BattleInfo& battle);

} // namespace jasper::battle_edits::save_boxes
