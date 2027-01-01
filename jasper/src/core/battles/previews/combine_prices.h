/// @file
/// A combination's odds, and the level, fee and weight of a result, as the engine works them out.
#pragma once

#include <utility>

#include "battles/previews/combine_matching.h"

namespace jasper::battle_edits
{

class CombinePrices
{
public:
   explicit CombinePrices(const CombineInputs& given);

   int64_t odds() const;

   /// The level a species gets, or one that is not known yet.
   int64_t level_of(std::optional<int> species) const;

   /// @return the level and the highest fee a result can have
   std::pair<int64_t, int64_t> of(const RuleResult& result) const;

   int64_t weight_of(const battles::CombineRule& rule, const RuleResult& result, int64_t level) const;

private:
   int64_t fee_of(int species, int64_t level) const;
   int64_t run(const std::string& pipeline, int64_t value, const std::string& output, int64_t level) const;

   const CombineInputs& given_;
};

} // namespace jasper::battle_edits
