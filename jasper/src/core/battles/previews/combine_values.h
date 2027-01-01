/// @file
/// The values that a combination's expressions read.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/previews/growth_values.h"
#include "compilers/battles/combine_info.h"

namespace jasper::battle_edits::combine_values
{

using battles::BattleInfo;
using growth_values::GameValues;

inline constexpr const char* kItem = "item";

/// What the game gives: the values it sets, and its flags and variables ("flag.NAME", "var.NAME").
struct State
{
   json::Object context = {};
   GameValues game = {};
};

/// A method and its number; throws ManifestError.
std::pair<int, const battles::CombineMethod*> method_of(const BattleInfo& battle, const std::string& name);

/// @return whether an input is an item instead of a creature
bool is_item(const json::Object& given);

/// The number of an input's item, from 1 on; throws ManifestError.
int item_of(const BattleInfo& battle, const json::Object& given);

/// What conditions ask about one creature.
Values of_record(const BattleInfo& battle, const json::Object& record, const State& state);

/// What expressions ask about the inputs.
/// @param roles   the names of the inputs
/// @param places  the place of each among the creatures; nothing for an item
Values of_inputs(const BattleInfo& battle, const std::vector<std::string>& roles,
                 const std::vector<std::optional<int>>& places, const std::vector<json::Object>& records,
                 const State& state = {});

int64_t value_of(const BattleInfo& battle, int expression, const Values& values);

/// A species' values behind a prefix, or zeros for none.
Values of_species(const BattleInfo& battle, std::optional<int> species, const std::string& prefix);

/// Values with others over them.
Values with(Values values, const Values& others);

} // namespace jasper::battle_edits::combine_values
