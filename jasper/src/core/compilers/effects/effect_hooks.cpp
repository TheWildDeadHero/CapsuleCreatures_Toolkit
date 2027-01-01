/// @file
/// See effect_hooks.h.
#include "compilers/effects/effect_hooks.h"

#include <map>

#include "collections.h"
#include "compilers/effects/effect_limits.h"
#include "text.h"

namespace jasper::effects::hooks
{

namespace
{

using Words = std::vector<std::string>;

constexpr const char* kImmune = "immune";
constexpr const char* kBlock = "block";

constexpr Bounds kDamage = {0, kMaxWord};
constexpr Bounds kByteRange = {0, kMaxId8};
constexpr Bounds kNibbleRange = {0, kMaxNibble};
constexpr Bounds kSignedRange = {INT8_MIN, INT8_MAX};

std::vector<HookSpec> specs()
{
   const Words kAny = owner_kinds().names();
   const Words kBattlers = without(kAny, {kMove});
   const Words kEncounters = {kGlobal, "passive", "item"};
   const Words kMoves = {kMove};
   const Words kItems = {"item"};

   return {
      {
         .name = "switch_in",
         .owners = kBattlers,
         .binds = "holder = the battler that entered",
      },
      {
         .name = "switch_out",
         .owners = kBattlers,
         .binds = "holder = the battler leaving (before resets)",
      },
      {
         .name = "faint",
         .owners = kBattlers,
         .binds = "holder = the fainted battler, other = who caused it",
      },
      {
         .name = "turn_start",
         .owners = kBattlers,
         .binds = "holder = each active battler",
      },
      {
         .name = "before_move",
         .owners = kBattlers,
         .binds = "holder = user = the battler acting, move = its move; stop: turn lost",
         .draws = "sources in turn.effect_order",
      },
      {
         .name = "used_move",
         .owners = kBattlers,
         .binds = "holder = user, after the move's costs were paid",
      },
      {
         .name = "before_accuracy",
         .owners = kBattlers,
         .binds = "holder = target, other = user",
         .results = {kBlock},
         .draws = "the accuracy pipeline draws after it",
      },
      {
         .name = "try_hit",
         .owners = kAny,
         .binds = "holder = target, other = user",
         .results = {kImmune, kBlock},
      },
      {
         .name = "before_damage",
         .owners = kBattlers,
         .binds = "holder = target, other = user, value = damage",
         .value = kDamage,
      },
      {
         .name = "damaging_hit",
         .owners = kBattlers,
         .binds = "holder = target, other = user, value = damage dealt",
         .value = kDamage,
      },
      {
         .name = "after_hit",
         .owners = kBattlers,
         .binds = "holder = user, other = target, value = dealt",
         .value = kDamage,
      },
      {
         .name = "after_move",
         .owners = kAny,
         .binds = "holder = user",
      },
      {
         .name = "set_status",
         .owners = kBattlers,
         .binds = "holder = the battler getting a status, other = its source",
         .results = {kBlock},
      },
      {
         .name = "stage_change",
         .owners = kBattlers,
         .binds = "holder = the battler, other = the source, value = delta",
         .value = kSignedRange,
         .results = {kBlock},
      },
      {
         .name = "update",
         .owners = kBattlers,
         .binds = "holder = the battler whose HP changed",
      },
      {
         .name = "residual",
         .owners = kBattlers,
         .binds = "holder = each active battler, end of turn",
      },
      {
         .name = "order",
         .owners = kBattlers,
         .binds = "holder = the battler, value = its turn-order key",
         .value = kInt32Range,
         .draws = "may draw (Quick Claw style)",
      },
      {
         .name = "start",
         .owners = condition_kinds(),
         .binds = "condition-own: holder = the battler (side: one of the side), value = the turns asked for (0: its"
                " own)",
      },
      {
         .name = "already",
         .owners = condition_kinds(),
         .binds = "condition-own: the condition was already there (a side layer was added)",
      },
      {
         .name = "end",
         .owners = condition_kinds(),
         .binds = "condition-own: the condition ended",
      },
      {
         .name = "side_residual",
         .owners = {"side_condition"},
         .binds = "holder = each active battler of the side (turn order), end of turn",
      },
      {
         .name = "field_residual",
         .owners = {"weather", "field_condition"},
         .binds = "holder = each active battler (turn order), end of turn (the weather's before the battlers' "
                "residual)",
      },
      {
         .name = "use",
         .owners = kMoves,
         .binds = "move phase: holder = user = the move's user; may fail, lock, switch, use_move",
      },
      {
         .name = "target",
         .owners = kMoves,
         .binds = "move phase: holder = user; set_target chooses the target",
      },
      {
         .name = "hit",
         .owners = kMoves,
         .binds = "move phase per target: holder = user, target = the target; default `damage;`",
      },
      {
         .name = "try_start",
         .owners = condition_kinds(),
         .binds = "condition-own: about to start on holder (other = its source, value = the turns asked for); "
                "immune / block refuse it, fail fails the run that started it",
         .results = {kImmune, kBlock},
      },
      {
         .name = "try_switch",
         .owners = kBattlers,
         .binds = "holder = the battler choosing to switch out or run away, value = it; per_foe: holder = each "
                "active foe of it, other = it; block: it cannot (say why); forced switches do not ask",
         .results = {kBlock},
      },
      {
         .name = "redirect",
         .owners = kBattlers,
         .binds = "holder = each active battler but the user (position order), other = user, target = the target "
                "the user's chosen single-target move picked, value = 255 (no claim); modify set BATTLER claims "
                "the move: the first valid claim wins",
         .value = kByteRange,
      },
      {
         .name = "land",
         .owners = kMoves,
         .binds = "move phase: the move's pending effect (delay) lands at the end of a turn: holder = user = who "
                "used it, target = the battler at the position, value = the stored amount",
      },
      {
         .name = "use_field",
         .owners = kItems,
         .binds = "out of battle (a field context): holder = the party member the item is used on (its record as a "
                "battler; none for target none), move = the chosen move slot's move (target move_slot); fail: no "
                "effect, the item stays",
      },
      {
         .name = "use_battle",
         .owners = kItems,
         .binds = "the battle's Item action (G3): holder = the target (member or battler), other = the user's "
                "active battler; fail: no effect",
      },
      {
         .name = "ai_score",
         .owners = kAny,
         .binds = "the AI scores a move: user = the AI's battler, target = the move's target, holder = the user "
                "(the move's own handler, its owners) then the target (its owners; other = the user), value = the"
                " score so far; modify changes it, block vetoes the move; move none: a switching rule asks what "
                "switching out is worth (value 0 in; it switches when that beats the best move)",
         .value = kInt32Range,
         .results = {kBlock},
         .is_pure = true,
      },
      {
         .name = "weather_changed",
         .owners = kBattlers,
         .binds = "holder = each active battler (position order), other = who changed the weather, value = the "
                "weather acting now (255: none; a suppressed weather reads none)",
         .value = kByteRange,
      },
      {
         .name = kEncounter,
         .owners = kEncounters,
         .binds = "out of battle, before the pick: holder = user = the party's lead (a field context; the game's "
                "global rules, then its passive, then its held item), value = the method rolling; encounter_rate "
                "/ encounter_levels / encounter_level_bias / encounter_skip_below / encounter_type / "
                "encounter_field change the roll, block: no encounter",
         .value = kNibbleRange,
         .results = {kBlock},
      },
      {
         .name = kEncounterMade,
         .owners = kEncounters,
         .binds = "out of battle, after the pick, before the battle: holder = user = the lead, target = other = the"
                " creature made (its record: `target.role(NAME) = ...` writes it), value = its level; "
                "encounter_reroll picks another, block: no encounter",
         .value = kByteRange,
         .results = {kBlock},
      },
      {
         .name = kSteps,
         .owners = {kGlobal, "status", "passive", "item"},
         .binds = "out of battle, every N steps: holder = user = target = each party member (a field context; the "
                "game's global rules, then its status, its passive, its held item), value = the step effect "
                "running (`field.step_effect == NAME`); resource writes (`holder.resource(hp) -= 1`: out of "
                "battle the member is on no position, damage_hp needs one), restore, cure and role writes change "
                "the member, the effect's damage rule keeps it at 1 or lets it faint; fail / block end its "
                "owner's run",
         .value = kNibbleRange,
         .results = {kBlock},
      },
      {
         .name = kCombine,
         .owners = {kGlobal},
         .binds = "out of battle, a combination: holder = user = target = the result (a field context; its record "
                "as a battler), input.0 / input.ROLE = the inputs (read only), value = the method "
                "(`field.combine_method == NAME`), field.combine_inputs = their count, field.combine_item(ROLE) ="
                " the item given to an item slot (none: left empty); a role write on an input lasts when its "
                "slot's afterwards is `changed`; role writes and the inherit primitives write the result's record"
                " (inherit ROLE from input.X, inherit_pick ROLE N, inherit_odds ROLE from input.X N D, "
                "inherit_add ROLE AMOUNT); fail / block refuse the combination",
         .value = kNibbleRange,
         .results = {kBlock},
      },
      {
         .name = "hatch",
         .owners = kEncounters,
         .binds = "out of battle, an egg cycle: holder = user = target = each party member that is not an egg (a "
                "field context; the game's global rules, then its passive, then its held item), value = the steps"
                " each egg's hatch counter loses this run (the egg cycle's every); modify changes it (`modify by "
                "2`: hatching twice as fast); the largest answer of the members counts",
         .value = kDamage,
      },
      {
         .name = kRecruited,
         .owners = kItems,
         .binds = "a recruit with this item succeeded: holder = the recruited creature (its new record: "
                "`holder.role(NAME) = ...` writes it; restore / cure carry over), other = the user's battler; "
                "runs before the record goes to the party or the boxes",
      },
   };
}

} // namespace

const OrderedMap<std::string>& owner_kinds()
{
   static const OrderedMap<std::string> kinds = []
   {
      OrderedMap<std::string> made;
      made.add(kMove, "moves");
      made.add("passive", "passives");
      made.add("item", "items");
      made.add("status", "statuses");
      made.add("volatile", "volatiles");
      made.add("weather", "weathers");
      made.add("side_condition", "side_conditions");
      made.add("field_condition", "field_conditions");
      made.add(kGlobal, "");
      return made;
   }();
   return kinds;
}

const Words& condition_kinds()
{
   static const Words kinds = {"status", "volatile", "weather", "side_condition", "field_condition"};
   return kinds;
}

const Words& single_kinds()
{
   static const Words kinds = {"passive", "item", "status", "weather"};
   return kinds;
}

const Words& move_phases()
{
   static const Words phases = {"use", "target", "try_hit", "hit", "after_move", "land", "ai_score"};
   return phases;
}

const Words& yield_phases()
{
   static const Words phases = {"use", "hit", "after_move"};
   return phases;
}

const Words& yield_hooks()
{
   static const Words names = {"residual", "side_residual", "field_residual"};
   return names;
}

const Words& per_foe_hooks()
{
   static const Words names = {"switch_in", "try_switch"};
   return names;
}

const std::vector<HookSpec>& all()
{
   static const std::vector<HookSpec> made = specs();
   return made;
}

const OrderedMap<Bounds>& points()
{
   static const OrderedMap<Bounds> made = []
   {
      OrderedMap<Bounds> ranges;
      ranges.add("power", kDamage);
      ranges.add("move_type", kByteRange);
      ranges.add("accuracy", kDamage);
      ranges.add("evasion", kDamage);
      ranges.add("crit", kByteRange);
      ranges.add("damage", kDamage);
      ranges.add("speed", kDamage);
      ranges.add("offense", kDamage);
      ranges.add("defense", kDamage);
      ranges.add("priority", kSignedRange);
      return ranges;
   }();
   return made;
}

int number(std::string_view name)
{
   static const std::map<std::string, int, std::less<>> numbers = []
   {
      std::map<std::string, int, std::less<>> made;

      for (const HookSpec& hook : all())
      {
         made.emplace(hook.name, count_of(made));
      }

      return made;
   }();

   auto found = numbers.find(name);
   return found != numbers.end() ? found->second : -1;
}

const HookSpec* find(std::string_view name)
{
   int index = number(name);
   return index >= 0 ? &at(all(), index) : nullptr;
}

} // namespace jasper::effects::hooks
