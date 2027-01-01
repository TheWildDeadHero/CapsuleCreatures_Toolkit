/// @file
/// See battler_view.h.
#include "battles/previews/battler_view.h"

#include <algorithm>

#include "battles/entry_tools.h"
#include "battles/previews/growth_values.h"
#include "collections.h"
#include "compilers/effects/effect_limits.h"
#include "compilers/effects/effect_refs.h"
#include "compilers/rulesets/pipeline_contracts.h"

namespace jasper::battle_edits
{

namespace
{

using battles::BattleInfo;
using battles::kNone16;
using battles::kNone8;
using battles::LogicOwner;

namespace subjects = effects::subjects;

/// A creature's first own passive, or the first one it could have been drawn with.
int first_passive(const BattleInfo& battle, const battles::SpeciesInfo& species)
{
   if (!species.passives.empty() && species.passives.front() != kNone8)
   {
      return species.passives.front();
   }

   for (size_t i = 0; i < std::min(battle.passive_slots.size(), species.passives.size()); i++)
   {
      if (battle.passive_slots[i].rolled && species.passives[i] != kNone8)
      {
         return species.passives[i];
      }
   }

   return kNone8;
}

uint32_t bits_of(const BattleInfo& battle, const std::string& list, const std::vector<std::string>& names,
                 const std::string& what)
{
   uint32_t all = 0;

   for (const std::string& name : names)
   {
      all |= uint32_t{1} << *BattlerView::index_of(battle, list, name, what);
   }

   return all;
}

bool is_set(uint32_t bits, int place)
{
   return ((bits >> place) & 1) == 1;
}

/// The value of a list at a place, or 0 outside it.
int64_t value_at(const std::vector<int64_t>& list, int place)
{
   return place >= 0 && place < count_of(list) ? at(list, place) : 0;
}

/// What a reading gives when there is no such battler.
int64_t of_nobody(const std::string& name)
{
   static const std::vector<std::string> kSmall = {"status", "passive", "type", "battler"};
   static const std::vector<std::string> kLarge = {"item", "species", "last_move"};
   return contains(kSmall, name) ? kNone8 : contains(kLarge, name) ? kNone16 : 0;
}

int64_t of_battler(const std::string& name, const BattlerView* battler, int argument)
{
   if (battler == nullptr || name == "battler")
   {
      return of_nobody(name);
   }

   if (name == "stat")
   {
      return value_at(battler->stats, argument);
   }

   if (name == "stage")
   {
      return value_at(battler->stages, argument);
   }

   if (name == "gene")
   {
      return value_at(battler->genes, argument);
   }

   if (name == "type")
   {
      return argument < count_of(battler->types) ? at(battler->types, argument) : kNone8;
   }

   const std::vector<std::pair<std::string, int64_t>> plain = {
      {"status", battler->status.value_or(kNone8)},
      {"item", battler->item.value_or(kNone16)},
      {"alive", battler->hp > 0 ? 1 : 0},
      {"hp", battler->hp},
      {"max_hp", battler->max_hp},
      {"level", battler->level},
      {"passive", battler->passive},
      {"side_active", battler->active},
   };
   int found = place_of_first(plain, [&](const auto& one) { return one.first == name; });
   return found >= 0 ? at(plain, found).second : 0;
}

} // namespace

BattlerView::BattlerView(const BattleInfo& battle, const BattlerChoice& choice)
{
   int species = place_of_first(battle.species, [&](const battles::SpeciesInfo& one)
   {
      return one.name == choice.species;
   });

   if (species < 0)
   {
      deny("no species ", json::repr(choice.species));
   }

   const battles::SpeciesInfo& own = at(battle.species, species);
   index_of(battle, "traits", choice.trait, "trait");
   genes.assign(battle.stats.size(), choice.gene);
   stats = growth_values::stats_of(battle, {.species = choice.species,
                                            .level = choice.level,
                                            .genes = genes,
                                            .training = std::vector<int64_t>(battle.stats.size(), choice.training),
                                            .trait = choice.trait});
   level = choice.level;
   max_hp = at(stats, place_of_first(battle.stats, &battles::StatInfo::pool));
   hp = max_hp * choice.hp_percent / battles::kPercent;
   stages.assign(battle.stages.size(), 0);
   types = kept(own.types, [](int type) { return type != kNone8; });
   passive = index_of(battle, "passives", choice.passive, "passive").value_or(first_passive(battle, own));
   status = index_of(battle, "statuses", choice.status, "status");
   item = index_of(battle, "items", choice.item, "item");
   volatiles = bits_of(battle, "volatiles", choice.volatiles, "volatile");
   side_conditions = bits_of(battle, "side_conditions", choice.side_conditions, "side condition");
   active = choice.active;

   if (active < 1 || active > battles::turn_compiler::kMaxPositions)
   {
      deny("battlers on a side: 1 to ", battles::turn_compiler::kMaxPositions, ", got ", active);
   }
}

std::optional<int> BattlerView::index_of(const BattleInfo& battle, const std::string& list,
                                         const std::optional<std::string>& name, const std::string& what)
{
   if (!name)
   {
      return std::nullopt;
   }

   int found = jasper::index_of(battle.names[list], *name);

   if (found < 0)
   {
      deny("no ", what, " ", json::repr(*name));
   }

   return found;
}

// -- Points -----------------------------------------------------------------------------------------------------------

PointRunner::PointRunner(const BattleInfo& battle, Hit hit) :
   battle_(battle), hit_(hit), used_(hit.move ? &at(battle.moves, *hit.move) : nullptr)
{
}

int PointRunner::type() const
{
   return hit_.type.value_or(used_->type);
}

int PointRunner::category_of(const BattleInfo& battle, int move, int type)
{
   const battles::MoveInfo& one = at(battle.moves, move);
   bool is_by_type = battle.hit_categories && type != one.type && type >= 0 &&
                     type < count_of(*battle.hit_categories) && at(battle.categories, one.category).is_damaging();
   return is_by_type ? at(*battle.hit_categories, type) : one.category;
}

int PointRunner::hit_type() const
{
   if (!battle_.pipelines.points.contains(pipeline_contracts::kMoveTypePoint))
   {
      return used_->type;
   }

   int64_t made = run(pipeline_contracts::kMoveTypePoint, used_->type).value_or(used_->type);
   return made >= 0 && made < count_of(battle_.types) ? static_cast<int>(made) : used_->type;
}

std::optional<int64_t> PointRunner::run(const std::string& name, int64_t value) const
{
   const RulePoint& point = battle_.pipelines.points.at(name);
   int number = battles::PointHandlers::kPointBase + point.id;
   std::optional<int64_t> made;

   for (const std::string& source : point.sources)
   {
      for (const Holding& holding : owners(source))
      {
         for (int i = 0; i < holding.owner->handler_count; i++)
         {
            const battles::HandlerRef& handler = at(battle_.points.handlers, holding.owner->first_handler + i);

            if (handler.hook != number)
            {
               continue;
            }

            auto reader = [&](bool asks, int index, int subject, int argument)
            {
               return read(asks, index, subject, argument, holding);
            };
            made = at(battle_.points.entries, handler.first)
                      .function.function.run(pipeline_contracts::kPointValueRange.clamp(made.value_or(value)), reader);
         }
      }
   }

   return made;
}

std::vector<PointRunner::Holding> PointRunner::owners(const std::string& source) const
{
   if (source == "move")
   {
      return hit_.user != nullptr && used_ != nullptr ? std::vector<Holding>{{used_, hit_.user, hit_.target}}
                                                      : std::vector<Holding>();
   }

   if (source == "weather")
   {
      bool is_there = hit_.weather < count_of(battle_.weathers);
      return is_there ? std::vector<Holding>{{&at(battle_.weathers, hit_.weather), hit_.user, hit_.target}}
                      : std::vector<Holding>();
   }

   auto [side, what] = split_once(source, '.');
   bool is_user = side == "user";
   const BattlerView* holder = is_user ? hit_.user : hit_.target;
   const BattlerView* other = is_user ? hit_.target : hit_.user;
   std::vector<Holding> found;

   if (holder == nullptr)
   {
      return found;
   }

   auto add_set = [&](uint32_t bits, const auto& list)
   {
      for (int i = 0; i < count_of(list); i++)
      {
         if (is_set(bits, i))
         {
            found.push_back({&at(list, i), holder, other});
         }
      }
   };

   if (what == "volatile")
   {
      add_set(holder->volatiles, battle_.volatiles);
   }
   else if (what == "side")
   {
      add_set(holder->side_conditions, battle_.side_conditions);
   }
   else if (what == "passive")
   {
      if (holder->passive < count_of(battle_.passives))
      {
         found.push_back({&at(battle_.passives, holder->passive), holder, other});
      }
   }
   else if (what == "item")
   {
      if (holder->item)
      {
         found.push_back({&at(battle_.items, *holder->item), holder, other});
      }
   }
   else if (holder->status)
   {
      found.push_back({&at(battle_.statuses, *holder->status), holder, other});
   }

   return found;
}

int64_t PointRunner::read(bool asks, int index, int subject, int argument, const Holding& holding) const
{
   auto battler = [&](bool of_side) -> const BattlerView*
   {
      if ((subject & subjects::kSide) != 0 && !of_side)
      {
         return nullptr;
      }

      switch (subject & subjects::kBaseMask)
      {
      case subjects::kHolder:
         return holding.holder;
      case subjects::kOther:
         return holding.other;
      case subjects::kUser:
         return hit_.user;
      case subjects::kTarget:
         return hit_.target;
      default:
         return nullptr;
      }
   };

   if (asks)
   {
      const std::string& what = at(effects::has_kinds(), index);
      return has(what, battler(what == "side_cond"), argument) ? 1 : 0;
   }

   const std::string& name = at(effects::ref_names(), index);
   std::optional<int64_t> of_hit = of_move(name, argument);
   return of_hit ? *of_hit : of_battler(name, battler(name == "side_active"), argument);
}

bool PointRunner::has(const std::string& what, const BattlerView* battler, int argument) const
{
   if (what == "move_flag")
   {
      return used_ != nullptr && is_set(static_cast<uint32_t>(used_->flags), argument);
   }

   if (battler == nullptr)
   {
      return false;
   }

   return what == "status"      ? battler->status == argument
          : what == "volatile"  ? is_set(battler->volatiles, argument)
          : what == "type"      ? std::ranges::count(battler->types, argument) > 0
          : what == "side_cond" ? is_set(battler->side_conditions, argument)
                                : false;
}

std::optional<int64_t> PointRunner::of_move(const std::string& name, int argument) const
{
   if (name == "move_base")
   {
      bool is_there = used_ != nullptr && argument < count_of(battle_.resources) &&
                      at(battle_.resources, argument).of_moves;
      return is_there ? at(used_->bases, at(battle_.resources, argument).slot) : 0;
   }

   if (name == "move_cost")
   {
      int cost = used_ == nullptr ? -1 : place_of_first(used_->cost, [&](const battles::MoveCost& one)
      {
         return one.resource == argument;
      });
      return cost >= 0 ? at(used_->cost, cost).amount : 0;
   }

   if (name == "move_type")
   {
      return used_ != nullptr ? type() : kNone8;
   }

   if (name == "move_category")
   {
      return used_ != nullptr ? category_of(battle_, *hit_.move, type()) : kNone8;
   }

   const std::vector<std::pair<std::string, int64_t>> plain = {
      {"move_power", used_ != nullptr ? used_->power : 0},
      {"move_accuracy", used_ != nullptr ? used_->accuracy : 0},
      {"move_priority", used_ != nullptr ? used_->priority : 0},
      {"weather_id", hit_.weather},
      {"weather_turns", 0},
      {"turn", 1},
      {"crit", hit_.is_critical ? 1 : 0},
      {"move", hit_.move.value_or(kNone16)},
   };
   int found = place_of_first(plain, [&](const auto& one) { return one.first == name; });
   return found >= 0 ? std::optional(at(plain, found).second) : std::nullopt;
}

} // namespace jasper::battle_edits
