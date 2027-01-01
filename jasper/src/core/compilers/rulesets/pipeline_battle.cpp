/// @file
/// See pipeline_battle.h.
#include "compilers/rulesets/pipeline_battle.h"

namespace jasper
{

PipelineBattle::PipelineBattle()
{
   using namespace ruleset_limits;

   auto add = [this](const char* kind, int64_t lowest)
   {
      stages.push_back({.kind = kind, .range = {lowest, kStageLimit}, .table = {}, .odds = {}, .formula = {}});
      return stages.size() - 1;
   };

   stat_stage = add("stat", -kStageLimit);
   accuracy_stage = add("accuracy", -kStageLimit);
   evasion_stage = add("evasion", -kStageLimit);
   crit_stage = add("crit", 0);
   stages.back().odds = std::vector<Ratio>(kStageLimit + 1, Ratio{0, 1});
   chart = {"exponent", {kQ8One}, {0}, kMaxTypesPer};
}

} // namespace jasper
