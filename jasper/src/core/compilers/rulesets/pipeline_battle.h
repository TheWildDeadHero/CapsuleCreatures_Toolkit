/// @file
/// The battle's numbers the pipelines are checked against and run with.
#pragma once

#include <cstdint>
#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "compilers/rulesets/formula_node.h"
#include "compilers/rulesets/ruleset_limits.h"
#include "ordered_map.h"

namespace jasper
{

struct Formula;

/// A fraction as the battle data holds it; one over 0 changes nothing.
struct Ratio
{
   int64_t number;
   int64_t of;

   bool operator==(const Ratio&) const = default;
};

/// How a stage changes a value.
struct StageScale
{
   std::string kind;                            ///< "stat", "accuracy", "evasion" or "crit".
   Bounds range;                                ///< Its lowest and highest stage.
   std::optional<std::vector<Ratio>> table;     ///< The factor of each stage.
   std::optional<std::vector<Ratio>> odds;      ///< The odds of each critical hit stage.
   std::optional<std::string> formula;          ///< The named formula that scales a value.
};

/// What the pipelines know of the type chart.
struct ChartScale
{
   std::string combine;             ///< How the tiers of several types join.
   std::vector<int64_t> factors;    ///< The tiers' multipliers, 256 for x1.
   std::vector<int64_t> exps;       ///< The tiers' powers of two.
   int64_t types;                   ///< Most types a creature has.
};

/// A battle's numbers; what is not set is neutral.
struct PipelineBattle
{
   PipelineBattle();

   int64_t stat_cap = ruleset_limits::kU16Max;
   int64_t level_max = ruleset_limits::kByteMax;
   std::vector<StageScale> stages;

   /// @name The stages the helpers read, or nothing
   ///@{
   std::optional<size_t> stat_stage;   ///< Whose table every stat stage shares.
   std::optional<size_t> accuracy_stage;
   std::optional<size_t> evasion_stage;
   std::optional<size_t> crit_stage;
   ///@}

   ChartScale chart;

   /// Tighter ranges of some pipelines' inputs.
   std::map<std::string, Ranges> inputs;
};

/// What the helper functions of a pipeline read beside their arguments.
struct PipelineScope
{
   const OrderedMap<Formula>& formulas;                  ///< The named formulas.
   const PipelineBattle& battle;
   std::optional<std::vector<int64_t>> types = {};       ///< The multipliers of the target's types.
};

} // namespace jasper
