/// @file
/// See member_values.h.
#include "battles/previews/member_values.h"

#include <algorithm>
#include <bit>

#include "collections.h"
#include "compilers/battles/checks.h"
#include "text.h"

namespace jasper::battle_edits::member_values
{

namespace
{

using battles::InputKind;

constexpr const char* kMoves = "moves";
constexpr const char* kSelector = "passive_selector";

/// The number of the passive a creature has, after none.
int64_t passive_of(const BattleInfo& battle, const json::Object& record)
{
   int species = growth_values::species_of(battle, record);
   int form = growth_values::form_of(battle, record);
   const std::vector<battles::FormInfo>& forms = at(battle.growth_rules.species, species).forms;
   const std::vector<int>& passives = form >= 1 && form <= count_of(forms) ? at(forms, form - 1).passives
                                                                           : at(battle.species, species).passives;
   int64_t slots = count_of(battle.passive_slots);
   int64_t mask = slots <= 1 ? 0 : static_cast<int64_t>(std::bit_ceil(static_cast<uint32_t>(slots))) - 1;
   int64_t slot = record.integer(kSelector, 0) & mask;
   int found = slot < slots && slot < count_of(passives) ? at(passives, static_cast<int>(slot)) : battles::kNone8;

   for (int i = 0; i < std::min(count_of(passives), static_cast<int>(slots)) && found == battles::kNone8; i++)
   {
      found = at(battle.passive_slots, i).rolled ? at(passives, i) : found;
   }

   return found == battles::kNone8 ? 0 : found + 1;
}

} // namespace

int64_t of(const BattleInfo& battle, const battles::WhenInput& input, const json::Object& record,
           const GameValues& game)
{
   switch (input.kind)
   {
   case InputKind::Knows:
      return std::ranges::count(moves_of(battle, record), input.index) > 0 ? 1 : 0;
   case InputKind::Passive:
      return passive_of(battle, record);
   case InputKind::Game:
      return state_of(at(battle.references, input.index), game);
   case InputKind::Part:
      return part_of(battle, growth_values::species_of(battle, record), input.index);
   case InputKind::HasType:
      return std::ranges::count(at(battle.species, growth_values::species_of(battle, record)).types, input.index) > 0
                ? 1 : 0;
   default:
      return 0;
   }
}

std::vector<int> moves_of(const BattleInfo& battle, const json::Object& record)
{
   std::vector<std::string> names = battle.names[kMoves];
   std::vector<int> found;

   if (const json::Array* moves = record.array(kMoves))
   {
      for (const json::Value& move : *moves)
      {
         int id = move.text() != nullptr ? index_of(names, *move.text())
                                         : static_cast<int>(growth_values::number(move));

         if (id >= 0)
         {
            found.push_back(id);
         }
      }
   }

   return found;
}

int64_t state_of(const battles::GameReference& reference, const GameValues& game)
{
   auto found = game.find(reference.kind + "." + reference.name);
   return found != game.end() ? found->second : 0;
}

int64_t part_of(const BattleInfo& battle, int species, int part)
{
   return part == 0   ? species + 1
          : part == 1 ? at(battle.combine.first_stages, species) + 1
                      : at(battle.species, species).types[0];
}

} // namespace jasper::battle_edits::member_values
