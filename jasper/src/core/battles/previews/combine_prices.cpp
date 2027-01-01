/// @file
/// See combine_prices.h.
#include "battles/previews/combine_prices.h"

#include <algorithm>

#include "compilers/battles/battle_info.h"
#include "compilers/rulesets/ruleset_binder.h"
#include "compilers/rulesets/ruleset_limits.h"

namespace jasper::battle_edits
{

namespace
{

using battles::kNone16;
using battles::ValueScope;
using combine_values::of_species;
using combine_values::value_of;
using combine_values::with;

constexpr const char* kLevelMin = "level_min";
constexpr const char* kLevelMax = "level_max";
constexpr const char* kLevelAverage = "level_avg";
constexpr const char* kSame = "same_species";
constexpr const char* kResultLevel = "result.level";

/// The species a result is, unless it is drawn.
std::optional<int> known_species(const RuleResult& result)
{
   return result.kind == RuleResult::Kind::Drawn ? std::nullopt : std::optional(result.value);
}

} // namespace

CombinePrices::CombinePrices(const CombineInputs& given) : given_(given)
{
}

int64_t CombinePrices::odds() const
{
   const battles::CombineMethod& method = given_.method;
   return method.odds == kNone16 ? 1
                                 : run("combine_odds", value_of(given_.battle, method.odds, given_.values), "odds", 1);
}

int64_t CombinePrices::level_of(std::optional<int> species) const
{
   Values values = with(given_.values, of_species(given_.battle, species, ValueScope::kResult));
   int64_t level = value_of(given_.battle, given_.method.level, values);
   return std::clamp<int64_t>(level, 1, given_.battle.rules.level_max);
}

std::pair<int64_t, int64_t> CombinePrices::of(const RuleResult& result) const
{
   std::optional<int> known = known_species(result);
   int64_t level = level_of(known);

   if (given_.method.fee == kNone16)
   {
      return {level, 0};
   }

   if (known)
   {
      return {level, fee_of(*known, level)};
   }

   int64_t highest = 0;

   for (int species : result.pool)
   {
      highest = std::max(highest, fee_of(species, level_of(species)));
   }

   return {level, highest};
}

int64_t CombinePrices::weight_of(const battles::CombineRule& rule, const RuleResult& result, int64_t level) const
{
   if (rule.weight == kNone16)
   {
      return 1;
   }

   std::optional<int> known = known_species(result);
   Values values = with(given_.values, of_species(given_.battle, known, ValueScope::kResult));
   values[kResultLevel] = known ? level : 0;
   return std::clamp<int64_t>(value_of(given_.battle, rule.weight, values), 0, kNone16);
}

int64_t CombinePrices::fee_of(int species, int64_t level) const
{
   Values values = with(given_.values, of_species(given_.battle, species, ValueScope::kResult));
   values[kResultLevel] = level;
   return run("combine_fee", value_of(given_.battle, given_.method.fee, values), "fee", level);
}

int64_t CombinePrices::run(const std::string& pipeline, int64_t value, const std::string& output, int64_t level) const
{
   const Values& values = given_.values;
   auto at_least_one = [&](const char* name) { return std::max<int64_t>(1, values.at(name)); };
   Values inputs = {{"method", given_.index}, {"count", at_least_one(ValueScope::kCount)},
                    {kLevelMin, at_least_one(kLevelMin)}, {kLevelMax, at_least_one(kLevelMax)},
                    {kLevelAverage, at_least_one(kLevelAverage)}, {kSame, values.at(kSame)},
                    {"result_level", level},
                    {"value", std::clamp<int64_t>(value, 0, ruleset_limits::kCombineValueMax)}};
   return ruleset_binder::run(given_.battle.pipelines, pipeline, inputs).outputs.at(output);
}

} // namespace jasper::battle_edits
