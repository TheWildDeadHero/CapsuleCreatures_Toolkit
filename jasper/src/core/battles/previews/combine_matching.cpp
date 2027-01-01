/// @file
/// See combine_matching.h.
#include "battles/previews/combine_matching.h"

#include <algorithm>
#include <functional>
#include <numeric>

#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_compiler.h"

namespace jasper::battle_edits::combine_matching
{

namespace
{

using battles::BattleInfo;
using battles::CombineCompiler;
using battles::CombineMatcher;
using battles::CombinePick;
using battles::CombineTable;
using battles::GroupValues;
using battles::kNone16;
using Kind = RuleResult::Kind;

constexpr const char* kFirst = "first";
constexpr const char* kRandom = "random";
constexpr const char* kNoneElse = "none";
constexpr const char* kWhen = "when";
constexpr const char* kSpecies = "species";

/// The group a species belongs to in a table.
int key_of(const BattleInfo& battle, const CombineTable& table, int species)
{
   const battles::SpeciesInfo& one = at(battle.species, species);
   return table.key == GroupValues::kType ? one.types[0] : one.fields.at(table.key);
}

std::optional<int> key_at(const CombineInputs& given, const CombineTable& table, int input)
{
   if (input >= count_of(given.kinds) || !at(given.kinds, input))
   {
      return std::nullopt;
   }

   return key_of(given.battle, table, *at(given.kinds, input));
}

bool fits_pick(const CombineInputs& given, const CombinePick& pick, int species)
{
   if (pick.condition == kNone16)
   {
      return true;
   }

   Values candidate = combine_values::of_species(given.battle, species, battles::ValueScope::kCandidate);
   return combine_values::value_of(given.battle, pick.condition, combine_values::with(given.values, candidate)) != 0;
}

/// The species of a group in the order a rule picks from.
std::vector<int> members_of(const CombineInputs& given, const CombinePick& pick, const CombineTable& table, int group)
{
   const BattleInfo& battle = given.battle;
   std::vector<int> all(battle.species.size());
   std::iota(all.begin(), all.end(), 0);
   std::vector<int> members = kept(all, [&](int species) { return key_of(battle, table, species) == group; });

   if (pick.order != battles::kNone8)
   {
      std::string field = at(battle.species_fields, pick.order).name;
      std::ranges::stable_sort(members, {}, [&](int species) { return at(battle.species, species).fields.at(field); });
   }

   return members;
}

std::optional<RuleResult> picked(const CombineInputs& given, const CombinePick& pick, const CombineTable& table,
                                 int group)
{
   std::vector<int> members = members_of(given, pick, table, group);
   std::vector<int> pool = kept(members, [&](int species) { return fits_pick(given, pick, species); });
   std::string choose = pick.choose;

   if (pool.empty())
   {
      if (members.empty() || pick.other == kNoneElse)
      {
         return std::nullopt;
      }

      pool = members;
      choose = pick.other;
   }

   if (choose == CombineCompiler::kEvery)
   {
      return RuleResult{Kind::Every, group, pool};
   }

   if (choose == kRandom && pool.size() > 1)
   {
      return RuleResult{Kind::Drawn, group, pool};
   }

   return RuleResult{Kind::Species, choose == kRandom || choose == kFirst ? pool.front() : pool.back()};
}

bool fits_matcher(const CombineInputs& given, const CombineMatcher& matcher, int input)
{
   if (matcher.kind == CombineCompiler::kAny)
   {
      return true;
   }

   std::optional<int> species = at(given.kinds, input);

   if (!species || matcher.kind == CombineCompiler::kItem)
   {
      return !species && matcher.kind == CombineCompiler::kItem && at(given.items, input) == matcher.value;
   }

   if (matcher.kind == kWhen)
   {
      return growth_values::holds(given.battle, matcher.value, at(given.records, input));
   }

   if (matcher.kind == kSpecies)
   {
      return *species == matcher.value;
   }

   const battles::SpeciesInfo& one = at(given.battle.species, *species);
   return matcher.kind == GroupValues::kType
             ? one.types[0] == matcher.value
             : one.fields.at(at(given.battle.species_fields, matcher.field).name) == matcher.value;
}

/// Whether every input finds a part of a recipe of its own.
bool matches(const CombineInputs& given, const std::vector<CombineMatcher>& matchers)
{
   std::vector<bool> used(matchers.size());

   std::function<bool(int)> place = [&](int input)
   {
      if (input == count_of(given.kinds))
      {
         return true;
      }

      for (size_t i = 0; i < matchers.size(); i++)
      {
         if (used[i] || !fits_matcher(given, matchers[i], input))
         {
            continue;
         }

         used[i] = true;

         if (place(input + 1))
         {
            return true;
         }

         used[i] = false;
      }

      return false;
   };

   return matchers.size() == given.kinds.size() && place(0);
}

} // namespace

std::optional<RuleResult> result_of(const CombineInputs& given, const battles::CombineRule& rule)
{
   if (rule.expression != kNone16)
   {
      int64_t value = combine_values::value_of(given.battle, rule.expression, given.values);
      bool is_species = value >= 1 && value <= static_cast<int64_t>(given.battle.species.size());
      return is_species ? std::optional(RuleResult{Kind::Species, static_cast<int>(value - 1)}) : std::nullopt;
   }

   if (!rule.pick)
   {
      return matches(given, rule.matchers) ? std::optional(RuleResult{Kind::Species, rule.result}) : std::nullopt;
   }

   const CombineTable& table = at(given.method.tables, rule.table);
   std::optional<int> first = key_at(given, table, table.first);
   std::optional<int> second = key_at(given, table, table.second);

   for (const battles::CombineCell& cell : table.cells)
   {
      if ((cell.a == first && cell.b == second) || (table.is_symmetric && cell.b == first && cell.a == second))
      {
         return picked(given, *rule.pick, table, cell.value);
      }
   }

   return std::nullopt;
}

} // namespace jasper::battle_edits::combine_matching
