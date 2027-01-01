/// @file
/// Which species the result rules of a combination method give for some inputs.
#pragma once

#include <optional>
#include <vector>

#include "battles/previews/combine_values.h"

namespace jasper::battle_edits
{

/// What a result rule gives.
struct RuleResult
{
   enum class Kind
   {
      Species,   ///< One species.
      Drawn,     ///< One species of a group, drawn.
      Every,     ///< Every species of a group, for a choice.
   };

   Kind kind;
   int value;                        ///< The species or the group.
   std::vector<int> pool = {};       ///< The species that could come out of the group.
};

/// The inputs of a combination, read once.
struct CombineInputs
{
   const battles::BattleInfo& battle;
   const battles::CombineMethod& method;
   int index;                                    ///< The method's number.
   Values values;                                ///< What expressions read.
   std::vector<std::optional<int>> kinds;        ///< The species of the inputs; nothing is an item.
   std::vector<Values> records;                  ///< What conditions read from each input.
   std::vector<int> items;                       ///< The items of the inputs; 0 is a creature.
};

namespace combine_matching
{

/// @return what a rule gives, if its condition and its chance allow it
std::optional<RuleResult> result_of(const CombineInputs& given, const battles::CombineRule& rule);

} // namespace combine_matching

} // namespace jasper::battle_edits
