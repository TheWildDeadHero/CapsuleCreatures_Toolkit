/// @file
/// See condition_kinds.h.
#include "battles/structure/condition_kinds.h"

#include <algorithm>

#include "collections.h"
#include "compilers/battles/battle_compiler.h"
#include "compilers/battles/condition_compiler.h"
#include "compilers/battles/volatile_compiler.h"
#include "errors.h"
#include "text.h"

namespace jasper::battle_edits
{

std::vector<std::string> ConditionKind::field_names() const
{
   return mapped(fields, [](const auto& one) { return one.first; });
}

namespace condition_kinds
{

namespace
{

using battles::VolatileCompiler;
using Field = ConditionField;

constexpr const char* kTags = "tags";
constexpr const char* kImmune = "immune_types";
constexpr const char* kTurns = "turns";
constexpr const char* kResidual = "residual";

int limit(const std::string& list)
{
   const auto& limits = battles::battle_compiler::limits();
   auto found = std::ranges::find(limits, list, &std::pair<std::string, int>::first);
   return found != limits.end() ? found->second : 0;
}

} // namespace

const std::vector<ConditionKind>& all()
{
   static const std::vector<std::string> kPlaces = {"start", "already", "end"};
   static const std::vector<std::string> kBoth = {"target", "user"};
   static const std::vector<ConditionKind> kAll = {
      {kStatus, "statuses", limit("statuses"),
       {{kResidual, Field::Share}, {"escalating", Field::Escalating}, {"skip", Field::Odds}, {"cure", Field::Odds},
        {kTurns, Field::Turns}, {kImmune, Field::Types}, {"thawed_by_move", Field::MoveFlag},
        {"thawed_by_hit", Field::Type}, {"cured_on_switch", Field::Switch}, {"color", Field::Byte},
        {kTags, Field::Tags}},
       true, battles::condition_compiler::status_texts(), {kStatus, "user"}},
      {kWeather, "weathers", limit("weathers"),
       {{kResidual, Field::Share}, {kImmune, Field::Types}, {kTurns, Field::Byte}, {kTags, Field::Tags}},
       true, battles::condition_compiler::weather_texts(), {"user"}},
      {kVolatile, "volatiles", VolatileCompiler::kMaxVolatiles,
       {{"duration", Field::Duration}, {"counts", Field::Counts}, {"counter", Field::Switch}, {"word", Field::Switch},
        {"clears_on", Field::Clears}, {"passes", Field::Switch}, {"skip", Field::Skip}, {"chain", Field::Chain},
        {"hud", Field::Switch}, {kTags, Field::Tags}, {"bound_to", Field::Bound}},
       false, {"start", "already", "end", "skip"}, kBoth},
      {kSide, "side_conditions", VolatileCompiler::kMaxSideConditions,
       {{kTurns, Field::Byte}, {"layers", Field::Layers}, {kTags, Field::Tags}},
       false, kPlaces, kBoth},
      {kField, "field_conditions", VolatileCompiler::kMaxFieldConditions,
       {{kTurns, Field::Byte}, {kTags, Field::Tags}},
       false, kPlaces, kBoth},
   };
   return kAll;
}

const ConditionKind& of(const std::string& name)
{
   auto found = std::ranges::find(all(), name, &ConditionKind::name);

   if (found == all().end())
   {
      throw DocumentError(message("no kind of state ", name));
   }

   return *found;
}

} // namespace condition_kinds
} // namespace jasper::battle_edits
