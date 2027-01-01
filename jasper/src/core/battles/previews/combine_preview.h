/// @file
/// What a combination method makes of some inputs, worked out as the engine does it, with nothing drawn.
#pragma once

#include "battles/previews/combine_outcome.h"
#include "battles/previews/combine_prices.h"
#include "battles/previews/combine_values.h"

namespace jasper::battle_edits
{

class CombinePreview
{
public:
   /// What a method makes of its inputs; throws ManifestError.
   /// @param records  the inputs: creatures, or {"item": name, "held": how many the bag holds}
   static CombineOutcome of(const battles::BattleInfo& battle, const std::string& name,
                            const std::vector<json::Object>& records, const combine_values::State& state = {});

private:
   using Option = std::pair<int, RuleResult>;

   CombinePreview(const battles::BattleInfo& battle, const std::string& name,
                  const std::vector<json::Object>& records, const combine_values::State& state);

   CombineOutcome run() const;
   bool offers() const;

   /// The first input that does not meet its slot.
   std::optional<int> first_unfit(const std::vector<int>& items, const std::vector<Values>& read) const;

   /// Writes how many of each item it takes, or a refusal if the bag holds too few.
   void add_quantities(CombineOutcome& outcome, const std::vector<int>& items, const Values& values) const;

   /// @return whether a rule is sure, or nothing if it does not hold
   std::optional<bool> is_sure(const battles::CombineRule& rule, const Values& values) const;

   /// The first rule that surely holds, and the ones before it that hold by chance.
   void find_first(CombineOutcome& outcome, const CombineInputs& given, const CombinePrices& prices) const;

   /// Everything the rules offer.
   void offer(CombineOutcome& outcome, const CombineInputs& given, const CombinePrices& prices) const;

   /// Writes what is known about the result while someone or something still picks it.
   void settle(CombineOutcome& outcome, const CombinePrices& prices) const;
   CombineOption option_of(const CombinePrices& prices, int rule, const RuleResult& result, bool sure) const;

   const battles::BattleInfo& battle_;
   const std::vector<json::Object>& records_;
   const combine_values::State& state_;
   std::pair<int, const battles::CombineMethod*> method_;
};

} // namespace jasper::battle_edits
