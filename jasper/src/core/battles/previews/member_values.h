/// @file
/// What a creature of the party gives to the conditions of field actions and combinations.
#pragma once

#include <vector>

#include "battles/previews/growth_values.h"
#include "compilers/battles/when_scope.h"

namespace jasper::battle_edits::member_values
{

using battles::BattleInfo;
using growth_values::GameValues;

int64_t of(const BattleInfo& battle, const battles::WhenInput& input, const json::Object& record,
           const GameValues& game);

/// The numbers of the moves a record knows.
std::vector<int> moves_of(const BattleInfo& battle, const json::Object& record);
int64_t state_of(const battles::GameReference& reference, const GameValues& game);

/// @param part  0: the species, 1: its first stage, else its first type
int64_t part_of(const BattleInfo& battle, int species, int part);

} // namespace jasper::battle_edits::member_values
