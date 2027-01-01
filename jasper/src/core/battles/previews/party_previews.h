/// @file
/// What the party can do in the field, and what a nursery charges and gives.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/previews/growth_values.h"

namespace jasper::battle_edits::party_previews
{

/// A creature in a nursery.
struct Stay
{
   int64_t level = 1;
   int64_t gained = 0;                           ///< The levels it gained there.
   int64_t count = 1;                            ///< The creatures in the nursery.
   int64_t slot = 0;
   std::optional<std::string> species = {};
};

/// What a nursery charges for a stay; 0 when it is free.
/// @param nursery  nothing for the only one
int64_t fee_of(const battles::BattleInfo& battle, const std::optional<std::string>& nursery, const Stay& stay);

/// The experience a step in a nursery gives.
int64_t gain_of(const battles::BattleInfo& battle, const std::optional<std::string>& nursery, const Stay& stay);

/// Each field action with the first of a party that can take it.
std::vector<std::pair<std::string, std::optional<int>>>
users_of_actions(const battles::BattleInfo& battle, const std::vector<json::Object>& party,
                 const growth_values::GameValues& game = {});

} // namespace jasper::battle_edits::party_previews
