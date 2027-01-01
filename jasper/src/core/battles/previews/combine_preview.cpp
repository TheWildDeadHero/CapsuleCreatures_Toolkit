/// @file
/// See combine_preview.h.
#include "battles/previews/combine_preview.h"

#include <algorithm>

#include "battles/previews/combine_matching.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_compiler.h"

namespace jasper::battle_edits
{

namespace
{

using battles::CombineCompiler;
using battles::CombineRule;
using battles::CombineSlot;
using battles::kNone16;
using Kind = RuleResult::Kind;

/// Most results that are offered.
constexpr int kMostOptions = 16;
constexpr const char* kHeld = "held";
constexpr const char* kRefused = "refused";

/// Adds a result, unless its species is there; a sure one replaces one by chance.
void add(std::vector<CombineOption>& options, CombineOption option)
{
   if (option.weight == 0)
   {
      return;
   }

   int same = option.species ? place_of_first(options, [&](const CombineOption& one)
   {
      return one.species == option.species;
   }) : -1;

   if (same < 0)
   {
      if (count_of(options) < kMostOptions)
      {
         options.push_back(std::move(option));
      }
   }
   else if (at(options, same).by_chance && !option.by_chance)
   {
      options[static_cast<size_t>(same)] = std::move(option);
   }
}

/// The sure option with the highest weight, or -1.
int best_of(const std::vector<CombineOption>& options)
{
   int best = -1;

   for (int i = 0; i < count_of(options); i++)
   {
      if (!at(options, i).by_chance && (best < 0 || at(options, i).weight > at(options, best).weight))
      {
         best = i;
      }
   }

   return best;
}

} // namespace

CombineOutcome CombinePreview::of(const battles::BattleInfo& battle, const std::string& name,
                                  const std::vector<json::Object>& records, const combine_values::State& state)
{
   CombinePreview one(battle, name, records, state);
   CombineOutcome outcome = one.run();
   outcome.chooser = one.method_.second->result_chooser;
   return outcome;
}

CombinePreview::CombinePreview(const battles::BattleInfo& battle, const std::string& name,
                               const std::vector<json::Object>& records, const combine_values::State& state) :
   battle_(battle), records_(records), state_(state), method_(combine_values::method_of(battle, name))
{
}

bool CombinePreview::offers() const
{
   return method_.second->result_chooser != CombineCompiler::result_choosers().front();
}

CombineOutcome CombinePreview::run() const
{
   const battles::CombineMethod& method = *method_.second;
   CombineOutcome outcome;

   if (count_of(records_) < method.record.min || count_of(records_) > method.record.max)
   {
      outcome.status = "wrong_count";
      return outcome;
   }

   std::vector<int> items;
   std::vector<Values> read;
   std::vector<std::optional<int>> kinds;

   for (size_t i = 0; i < records_.size(); i++)
   {
      if (method.slots[i].takes_item != combine_values::is_item(records_[i]))
      {
         outcome.status = "bad_input";
         return outcome;
      }
   }

   for (size_t i = 0; i < records_.size(); i++)
   {
      items.push_back(method.slots[i].takes_item ? combine_values::item_of(battle_, records_[i]) : 0);
   }

   for (size_t i = 0; i < records_.size(); i++)
   {
      read.push_back(items[i] == 0 ? combine_values::of_record(battle_, records_[i], state_) : Values());
   }

   if (std::optional<int> unfit = first_unfit(items, read))
   {
      outcome.status = "unfit";
      outcome.slot = unfit;
      return outcome;
   }

   Values values =
      combine_values::of_inputs(battle_, method.record.roles, method.record.places, records_, state_);
   add_quantities(outcome, items, values);

   if (outcome.status != CombineOutcome::kOk)
   {
      return outcome;
   }

   for (size_t i = 0; i < records_.size(); i++)
   {
      kinds.push_back(items[i] == 0 ? std::optional(growth_values::species_of(battle_, records_[i])) : std::nullopt);
   }

   CombineInputs given{battle_, method, method_.first, std::move(values), std::move(kinds), std::move(read),
                       std::move(items)};
   CombinePrices prices(given);
   outcome.odds = prices.odds();

   if (outcome.odds <= 0)
   {
      outcome.status = "incompatible";
   }
   else if (offers())
   {
      offer(outcome, given, prices);
      settle(outcome, prices);
   }
   else
   {
      find_first(outcome, given, prices);
   }

   return outcome;
}

std::optional<int> CombinePreview::first_unfit(const std::vector<int>& items, const std::vector<Values>& read) const
{
   for (size_t i = 0; i < records_.size(); i++)
   {
      const CombineSlot& slot = method_.second->slots[i];
      bool is_other_item = slot.takes_item && !slot.takes_any &&
                           std::ranges::find(slot.items, items[i]) == slot.items.end();

      if (is_other_item ||
          (slot.condition != kNone16 && !growth_values::holds(battle_, slot.condition, read[i])))
      {
         return static_cast<int>(i);
      }
   }

   return std::nullopt;
}

void CombinePreview::add_quantities(CombineOutcome& outcome, const std::vector<int>& items,
                                    const Values& values) const
{
   for (size_t i = 0; i < items.size(); i++)
   {
      int quantity = method_.second->slots[i].quantity;
      int64_t wanted = quantity == kNone16 ? 1 : combine_values::value_of(battle_, quantity, values);
      outcome.quantities.push_back(items[i] == 0 ? 0 : std::clamp<int64_t>(wanted, 1, kNone16));
      int64_t needed = 0;

      for (size_t other = 0; other < outcome.quantities.size(); other++)
      {
         needed += items[other] == items[i] ? outcome.quantities[other] : 0;
      }

      if (items[i] != 0 && needed > records_[i].integer(kHeld, needed))
      {
         outcome.status = "not_enough";
         outcome.slot = static_cast<int>(i);
         return;
      }
   }
}

std::optional<bool> CombinePreview::is_sure(const CombineRule& rule, const Values& values) const
{
   if (rule.when != kNone16 && combine_values::value_of(battle_, rule.when, values) == 0)
   {
      return std::nullopt;
   }

   int64_t chance = rule.chance == kNone16 ? rule.out_of : combine_values::value_of(battle_, rule.chance, values);
   return chance <= 0 ? std::nullopt : std::optional(chance >= rule.out_of);
}

void CombinePreview::find_first(CombineOutcome& outcome, const CombineInputs& given,
                                const CombinePrices& prices) const
{
   const std::vector<CombineRule>& rules = method_.second->rules;
   int64_t highest = 0;

   for (int i = 0; i < count_of(rules); i++)
   {
      std::optional<bool> sure = is_sure(at(rules, i), given.values);
      std::optional<RuleResult> result = sure ? combine_matching::result_of(given, at(rules, i)) : std::nullopt;

      if (!result)
      {
         continue;
      }

      auto [level, fee] = prices.of(*result);
      add(outcome.options, option_of(prices, i, *result, *sure));
      highest = std::max(highest, fee);

      if (*sure)
      {
         bool is_drawn = result->kind == Kind::Drawn;
         outcome.level = level;
         outcome.fee = highest;
         outcome.rule = i;
         outcome.group = is_drawn ? std::optional(result->value) : std::nullopt;
         outcome.species = is_drawn ? std::nullopt : std::optional(at(battle_.species, result->value).name);
         outcome.by_chance = !outcome.chances.empty();
         return;
      }

      outcome.chances.push_back(i);
   }

   if (outcome.chances.empty())
   {
      outcome.status = kRefused;
      return;
   }

   outcome.level = prices.level_of(std::nullopt);
   outcome.fee = highest;
   outcome.by_chance = true;
}

void CombinePreview::offer(CombineOutcome& outcome, const CombineInputs& given, const CombinePrices& prices) const
{
   const std::vector<CombineRule>& rules = method_.second->rules;

   for (int i = 0; i < count_of(rules); i++)
   {
      std::optional<bool> sure = is_sure(at(rules, i), given.values);
      std::optional<RuleResult> result = sure ? combine_matching::result_of(given, at(rules, i)) : std::nullopt;

      if (!result)
      {
         continue;
      }

      if (!*sure)
      {
         outcome.chances.push_back(i);
      }

      if (result->kind != Kind::Every)
      {
         add(outcome.options, option_of(prices, i, *result, *sure));
         continue;
      }

      for (int species : result->pool)
      {
         add(outcome.options, option_of(prices, i, {Kind::Species, species, result->pool}, *sure));
      }
   }
}

void CombinePreview::settle(CombineOutcome& outcome, const CombinePrices& prices) const
{
   const std::vector<CombineOption>& options = outcome.options;

   if (options.empty())
   {
      outcome.status = kRefused;
      return;
   }

   bool takes_best = method_.second->result_chooser == CombineCompiler::result_choosers().back();
   int known = takes_best                                           ? best_of(options)
               : options.size() == 1 && !options.front().by_chance ? 0
                                                                    : -1;
   std::vector<CombineOption> possible = options;

   if (known < 0)
   {
      outcome.level = prices.level_of(std::nullopt);
   }
   else
   {
      const CombineOption& best = at(options, known);
      outcome.rule = best.rule;
      outcome.species = best.species;
      outcome.group = best.group;
      outcome.level = best.level;
      outcome.fee = best.fee;
      possible.clear();

      // Those by chance that would win against the best sure one.
      for (int i = 0; i < count_of(options); i++)
      {
         const CombineOption& one = at(options, i);

         if (one.by_chance && (one.weight > best.weight || (one.weight == best.weight && i < known)))
         {
            possible.push_back(one);
         }
      }
   }

   outcome.by_chance = std::ranges::any_of(possible, &CombineOption::by_chance);

   for (const CombineOption& one : possible)
   {
      outcome.fee = std::max(outcome.fee, one.fee);
   }
}

CombineOption CombinePreview::option_of(const CombinePrices& prices, int rule, const RuleResult& result,
                                        bool sure) const
{
   auto [level, fee] = prices.of(result);
   bool is_drawn = result.kind == Kind::Drawn;
   return {.rule = rule,
           .species = is_drawn ? std::nullopt : std::optional(at(battle_.species, result.value).name),
           .group = is_drawn ? std::optional(result.value) : std::nullopt,
           .level = level,
           .fee = fee,
           .weight = prices.weight_of(at(method_.second->rules, rule), result, level),
           .by_chance = !sure};
}

} // namespace jasper::battle_edits
