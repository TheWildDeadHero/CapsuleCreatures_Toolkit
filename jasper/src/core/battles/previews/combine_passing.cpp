/// @file
/// See combine_passing.h.
#include "battles/previews/combine_passing.h"

#include <algorithm>
#include <numeric>
#include <set>

#include "battles/previews/member_values.h"
#include "collections.h"
#include "compilers/battles/battle_info.h"
#include "compilers/battles/combine_lists.h"

namespace jasper::battle_edits
{

namespace
{

using battles::CombineList;
using battles::CombineLists;
using battles::kNone16;
using battles::kNone8;
using battles::ValueScope;

constexpr const char* kKnown = "known";
constexpr const char* kLearned = "combine_moves";
constexpr const char* kShared = "shared_level_up";
constexpr const char* kSpeciesNames = "species";
constexpr const char* kNumbers = "numbers";

bool has(const std::vector<int>& list, int value)
{
   return std::ranges::find(list, value) != list.end();
}

} // namespace

CombinePassing::CombinePassing(const battles::BattleInfo& battle, const battles::CombineMethod& method, int result,
                               const std::vector<json::Object>& records) :
   battle_(battle), method_(method), result_(result), records_(records)
{
   for (size_t i = 0; i < records.size(); i++)
   {
      if (method.record.places[i])
      {
         creatures_.push_back(records[i]);
      }
   }
}

std::vector<std::string> CombinePassing::moves() const
{
   std::vector<std::vector<int>> known =
      mapped(creatures_, [&](const json::Object& one) { return member_values::moves_of(battle_, one); });
   std::vector<int> found;

   for (const battles::MoveSource& source : method_.moves.sources)
   {
      if (!source.is_on)
      {
         continue;
      }

      int taken = 0;

      for (int move : moves_of(source, known))
      {
         if (has(found, move) || count_of(found) >= CombineLists::kMaxCandidates)
         {
            continue;
         }

         if (source.limit != 0 && taken >= source.limit)
         {
            break;
         }

         found.push_back(move);
         taken++;
      }
   }

   std::vector<std::string> names = battle_.names["moves"];
   return mapped(found, [&](int move) { return at(names, move); });
}

std::vector<PassedList> CombinePassing::lists(const combine_values::State& state) const
{
   Values values = combine_values::with(
      combine_values::of_inputs(battle_, method_.record.roles, method_.record.places, records_, state),
      combine_values::of_species(battle_, result_, ValueScope::kResult));
   int64_t level = combine_values::value_of(battle_, method_.level, values);
   values[message(ValueScope::kResult, ".level")] = std::clamp<int64_t>(level, 1, battle_.rules.level_max);

   return mapped(method_.lists, [&](const CombineList& list)
   {
      return PassedList{list.role, list.limit, list.chooser, entries(list, values)};
   });
}

std::vector<int> CombinePassing::moves_of(const battles::MoveSource& source,
                                          const std::vector<std::vector<int>>& known) const
{
   const battles::SpeciesInfo& species = at(battle_.species, result_);
   const std::vector<int>& learned = at(battle_.combine.moves, result_);
   std::vector<int> by_level = mapped(species.learnset, &battles::LearnedMove::move);
   std::vector<int> teachable = species.teachable.value_or(std::vector<int>());

   if (source.from_place != kNone8)
   {
      std::vector<int> one = source.from_place < count_of(known) ? at(known, source.from_place) : std::vector<int>();

      if (source.kind == kKnown)
      {
         return one;
      }

      const std::vector<int>& wanted = source.kind == kLearned  ? learned
                                       : source.kind == kShared ? by_level
                                                                : teachable;
      return kept(one, [&](int move) { return has(wanted, move); });
   }

   auto is_known = [&](int move)
   {
      return std::ranges::any_of(known, [&](const std::vector<int>& list) { return has(list, move); });
   };

   if (source.kind == kKnown)
   {
      std::vector<int> all;

      for (const std::vector<int>& list : known)
      {
         append(all, list);
      }

      return all;
   }

   if (source.kind == kLearned)
   {
      return kept(learned, [&](int move) { return source.takes_all || is_known(move); });
   }

   if (source.kind == kShared)
   {
      return kept(by_level, [&](int move)
      {
         return std::ranges::all_of(known, [&](const std::vector<int>& list) { return has(list, move); });
      });
   }

   return kept(teachable, is_known);
}

std::vector<PassedEntry> CombinePassing::entries(const CombineList& list, const Values& values) const
{
   json::Object usual = usual_record(list);
   std::vector<json::Object> read = creatures_;

   if (list.from_place != kNone8)
   {
      read.clear();

      if (list.from_place < count_of(creatures_))
      {
         read.push_back(at(creatures_, list.from_place));
      }
   }

   std::vector<int64_t> candidates;

   for (const json::Object& record : read)
   {
      std::vector<int64_t> places(static_cast<size_t>(list.count));
      std::iota(places.begin(), places.end(), 0);
      append(candidates, list.by_place ? places : elements(record, list.role, list.count));
   }

   std::vector<PassedEntry> found;
   std::set<int64_t> seen;

   for (int64_t value : candidates)
   {
      if ((value == 0 && !list.by_place) || count_of(found) >= CombineLists::kMaxCandidates ||
          !seen.insert(value).second)
      {
         continue;
      }

      std::vector<int64_t> amounts =
         mapped(read, [&](const json::Object& record) { return held(record, list, value); });
      int64_t amount = amount_of(list, value, amounts, held(usual, list, value), values);

      if (amount >= (list.by_place ? 0 : 1))
      {
         found.push_back({value, name_of(list, value), std::min(amount, list.top)});
      }
   }

   return found;
}

int64_t CombinePassing::amount_of(const CombineList& list, int64_t value, const std::vector<int64_t>& amounts,
                                  int64_t own, const Values& values) const
{
   int64_t highest = std::ranges::max(amounts);

   if (list.amount == kNone16)
   {
      return highest;
   }

   std::vector<int64_t> parts = {value, highest, std::accumulate(amounts.begin(), amounts.end(), int64_t{0}),
                                 std::ranges::count_if(amounts, [](int64_t one) { return one > 0; }), own};
   const std::vector<std::string>& names = ValueScope::entry_parts();
   Values all = values;

   for (size_t i = 0; i < names.size(); i++)
   {
      all[message(ValueScope::kEntry, ".", names[i])] = parts.at(i);
   }

   return combine_values::value_of(battle_, list.amount, all);
}

json::Object CombinePassing::usual_record(const CombineList& list) const
{
   json::Object made;

   auto fill = [&](const std::string& role)
   {
      auto custom = std::ranges::find(battle_.layout.custom, role, &battles::CustomRole::name);
      int64_t usual = custom != battle_.layout.custom.end() ? custom->default_value : 0;
      json::Array values;

      for (int i = 0; i < list.count; i++)
      {
         values.add(usual);
      }

      made.set(role, std::move(values));
   };

   fill(list.role);

   if (list.amounts)
   {
      fill(*list.amounts);
   }

   return made;
}

int64_t CombinePassing::held(const json::Object& record, const CombineList& list, int64_t value) const
{
   std::vector<int64_t> values = elements(record, list.role, list.count);

   if (list.by_place)
   {
      return values.at(static_cast<size_t>(value));
   }

   std::vector<int64_t> amounts = list.amounts ? elements(record, *list.amounts, list.count)
                                               : std::vector<int64_t>(values.size(), 1);
   std::optional<int64_t> highest;

   for (size_t i = 0; i < values.size(); i++)
   {
      if (values[i] == value)
      {
         highest = std::max(highest.value_or(amounts[i]), amounts[i]);
      }
   }

   return highest.value_or(0);
}

std::vector<int64_t> CombinePassing::elements(const json::Object& record, const std::string& role, int count) const
{
   std::vector<int64_t> found;

   if (const json::Object* by_stat = record.child(role))
   {
      found = mapped(battle_.stats, [&](const auto& stat) { return by_stat->integer(stat.name, 0); });
   }
   else if (const json::Array* list = record.array(role))
   {
      found = mapped(*list, growth_values::number);
   }

   found.resize(static_cast<size_t>(count));
   return found;
}

std::string CombinePassing::name_of(const CombineList& list, int64_t value) const
{
   int64_t number = list.by_place ? value + 1 : value;
   std::vector<std::string> names;

   if (list.name_kind == CombineLists::kOwnNames)
   {
      names = list.names;
   }
   else if (list.name_kind == kSpeciesNames)
   {
      names = battle_.species_names();
   }
   else if (list.name_kind != kNumbers)
   {
      names = battle_.names[list.name_kind];
   }

   bool is_named = number >= 1 && number <= static_cast<int64_t>(names.size());
   return is_named ? names[static_cast<size_t>(number - 1)] : message(number);
}

} // namespace jasper::battle_edits
