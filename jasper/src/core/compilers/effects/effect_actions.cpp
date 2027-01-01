/// @file
/// See effect_actions.h.
#include "compilers/effects/effect_actions.h"

#include <algorithm>

#include "compilers/effects/effect_hooks.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

using Kind = ActionPart::Kind;
using Words = std::vector<std::string>;

constexpr const char* kQuiet = "quiet";

ActionPart who()
{
   return {.field = "who", .kind = Kind::Subject};
}

ActionPart value(const char* field)
{
   return {.field = field, .kind = Kind::Expression};
}

ActionPart amount()
{
   return value("amount");
}

ActionPart turns()
{
   return {.field = "turns", .kind = Kind::OptionalExpression};
}

ActionPart id(const char* field, const char* list)
{
   return {.field = field, .kind = Kind::Id, .list = list};
}

ActionPart side()
{
   return {.field = "side", .kind = Kind::Side};
}

ActionPart subject_after(const char* word)
{
   return {.field = word, .kind = Kind::SubjectAfterWord, .list = "", .word = word};
}

ActionPart value_after(const char* word)
{
   return {.field = word, .kind = Kind::ValueAfterWord, .list = "", .word = word};
}

ActionPart flags(Words names)
{
   return {.field = "", .kind = Kind::Flags, .list = "", .word = "", .choices = std::move(names)};
}

ActionPart mode(const char* usual, Words names)
{
   return {.field = "mode", .kind = Kind::Mode, .list = "", .word = "", .choices = std::move(names), .usual = usual};
}

/// The most events an action can make.
enum Events : int
{
   kOneEvent = 1,
   kTwoEvents = 2,
   kThreeEvents = 3,
   kDamageEvents = 4,
   kSwitchEvents = 4,
   kTransformEvents = 6,
   kRecruitEvents = 20,
};

std::vector<ActionSpec> specs()
{
   return {
      {"damage", {}, "", kDamageEvents, {"before_damage", "damaging_hit", "after_hit", "update", "faint"}},
      {"damage_hp", {who(), amount(), flags({"typed", kQuiet, "no_faint_check"})}, "DamageHp", kTwoEvents,
       {"before_damage", "update", "faint"}},
      {"self_hit", {value("power")}, "SelfHit", kThreeEvents, {"update", "faint"}},
      {"heal", {who(), amount()}, "Heal", kOneEvent, {"update"}},
      {"inflict", {who(), id("status", "statuses"), flags({kQuiet})}, "Inflict", kTwoEvents,
       {"own:statuses:try_start", "set_status", "own:statuses:start"}},
      {"cure", {who(), flags({kQuiet})}, "Cure", kOneEvent, {"own:statuses:end"}},
      {"stage", {who(), id("stage", "stages"), value("delta"), flags({kQuiet, "silent"})}, "Stage", kOneEvent,
       {"stage_change"}},
      {"vol_on", {who(), id("volatile", "volatiles"), turns()}, "VolOn", kOneEvent,
       {"own:volatiles:try_start", "own:volatiles:start"}},
      {"vol_off", {who(), id("volatile", "volatiles")}, "VolOff", kOneEvent, {"own:volatiles:end"}},
      {"side_on", {side(), id("condition", "side_conditions"), turns(), flags({"add_layer"})}, "SideOn", kOneEvent,
       {"own:side_conditions:try_start", "own:side_conditions:start"}},
      {"side_off", {side(), id("condition", "side_conditions")}, "SideOff", kOneEvent, {"own:side_conditions:end"}},
      {"field_on", {id("condition", "field_conditions"), turns()}, "FieldOn", kOneEvent,
       {"own:field_conditions:try_start", "own:field_conditions:start"}},
      {"field_off", {id("condition", "field_conditions")}, "FieldOff", kOneEvent, {"own:field_conditions:end"}},
      {"weather", {id("weather", "weathers"), turns()}, "Weather", kTwoEvents,
       {"own:weathers:try_start", "own:weathers:end", "own:weathers:start"}},
      {"switch", {who(), mode("ask", {"pass", "ask", "random"})}, "", kSwitchEvents, {"switch_out", "switch_in"}},
      {"lock", {who(), flags({"free"})}, "Lock", 0, {}},
      {"unlock", {who()}, "Unlock", 0, {}},
      {"use_move",
       {who(), value("move"), {.field = "unless", .kind = Kind::IdAfterWord, .list = "move_flags", .word = "unless"}},
       "UseMove", 0, {}},
      {"set_target", {value("who")}, "SetTarget", 0, {}},
      {"credit", {amount()}, "Credit", 0, {}},
      {"consume_item", {who()}, "ConsumeItem", kOneEvent, {}},
      {"set_item", {who(), value("item")}, "SetItem", kOneEvent, {}},
      {"set_passive", {who(), value("passive")}, "SetPassive", kOneEvent, {}},
      {"set_types", {who(), {.field = "types", .kind = Kind::Expressions}}, "SetTypes", kOneEvent, {}},
      {"modify", {mode("", {"by", "add", "set"}), value("value")}, "", 0, {}},
      {"immune", {value_after("heal")}, "", kOneEvent, {"update"}},
      {"block", {{.field = "text", .kind = Kind::OptionalId, .list = "texts"}}, "", kOneEvent, {}},
      {"text", {id("text", "texts")}, "Text", kOneEvent, {}},
      {"say", {id("msg", "messages"), subject_after("at"), subject_after("about"), value_after("value")}, "Say",
       kOneEvent, {}},
      {"announce", {}, "Announce", kOneEvent, {}},
      {"cue", {id("cue", "cues")}, "Cue", kOneEvent, {}},
      {"restore",
       {who(), id("resource", "resources"), {.field = "amount", .kind = Kind::OptionalExpression},
        flags({"every_slot"})},
       "Restore", kOneEvent, {"update"}},
      {"raise", {who(), id("resource", "resources"), amount(), flags({"every_slot"})}, "Raise", kOneEvent, {}},
      {"reset_stages", {who()}, "ResetStages", 0, {}},
      {"delay", {who(), amount(), value("turns")}, "Delay", 0, {}},
      {"delay_hit", {who(), value("turns"), id("hit", "delayed_hits")}, "DelayHit", 0, {}},
      {"absorb", {}, "Absorb", 0, {}},
      {"reward", {amount()}, "Reward", 0, {}},
      {"end_battle", {}, "EndBattle", kOneEvent, {}},
      {"teach", {who(), value("move")}, "Teach", kOneEvent, {}},
      {"recruit", {who(), value("bonus"), value_after("rate")}, "Recruit", kRecruitEvents, {hooks::kRecruited}},
      {"keep_item", {}, "KeepItem", 0, {}},
      {"form", {who(), id("form", "forms")}, "Form", kTwoEvents, {}},
      {"transform", {who()}, "Transform", kTransformEvents, {}},
      {"train", {who(), id("stat", "stats"), amount()}, "Train", kOneEvent, {}},
      {"encounter_rate", {value("n"), value("d")}, "Encounter", 0, {}},
      {"encounter_levels", {value("lo"), value("hi")}, "Encounter", 0, {}},
      {"encounter_level_bias", {amount()}, "Encounter", 0, {}},
      {"encounter_skip_below", {value("level")}, "Encounter", 0, {}},
      {"encounter_type", {id("type", "types"), value("n"), value("d")}, "Encounter", 0, {}},
      {"encounter_field", {id("field", "species_fields"), value("value"), value("n"), value("d")}, "Encounter", 0, {}},
      {"encounter_reroll", {}, "Encounter", 0, {}},
      {"field_effect", {mode("", {"start"}), id("effect", "field_effects"), amount()}, "FieldEffect", 0, {}},
      {"inherit", {id("role", "roles"), subject_after("from")}, "Inherit", 0, {}},
      {"inherit_pick", {id("role", "roles"), value("count")}, "Inherit", 0, {}},
      {"inherit_odds", {id("role", "roles"), subject_after("from"), value("n"), value("d")}, "Inherit", 0, {}},
      {"inherit_add", {id("role", "roles"), amount()}, "Inherit", 0, {}},
   };
}

const ActionPart* first_part(const std::vector<ActionPart>& parts, std::initializer_list<Kind> kinds)
{
   auto is_wanted = [&](const ActionPart& part) { return std::ranges::find(kinds, part.kind) != kinds.end(); };
   auto found = std::ranges::find_if(parts, is_wanted);
   return found != parts.end() ? &*found : nullptr;
}

} // namespace

const ActionPart* ActionSpec::subject() const
{
   return first_part(parts, {Kind::Subject, Kind::Side});
}

const ActionPart* ActionSpec::id() const
{
   return first_part(parts, {Kind::Id, Kind::IdAfterWord});
}

const std::vector<std::string>& modify_modes()
{
   static const Words words = {"by", "add", "set"};
   return words;
}

const std::vector<std::string>& switch_modes()
{
   static const Words words = {"pass", "ask", "random"};
   return words;
}

const std::vector<std::string>& ask_kinds()
{
   static const Words words = {"switch_target", "learn_move", "choice"};
   return words;
}

const std::vector<std::string>& inherit_kinds()
{
   static const Words words = {"inherit", "inherit_pick", "inherit_odds", "inherit_add"};
   return words;
}

const std::vector<std::string>& encounter_kinds()
{
   static const Words words =
   {
      "encounter_rate", "encounter_levels", "encounter_level_bias", "encounter_skip_below", "encounter_type",
      "encounter_field", "encounter_reroll",
   };
   return words;
}

const OrderedMap<Arity>& functions()
{
   static constexpr Arity kOne = {1, 1};
   static constexpr Arity kTwo = {2, 2};
   static constexpr Arity kThree = {3, 3};
   static constexpr Arity kPick = {2, 9};
   static constexpr Arity kOdds = {2, 4};

   static constexpr std::pair<const char*, Arity> kFunctions[] = {
      {"min", kTwo}, {"max", kTwo}, {"clamp", kThree}, {"abs", kOne}, {"pick", kPick}, {"scale", kTwo},
      {"chance", kTwo}, {"between", kTwo}, {"rand", kOne}, {"is_foe", kTwo}, {"is_ally", kTwo}, {"odds", kOdds},
   };
   static const OrderedMap<Arity> all = []
   {
      OrderedMap<Arity> made;

      for (const auto& [name, arity] : kFunctions)
      {
         made.add(name, arity);
      }

      return made;
   }();
   return all;
}

bool draws(std::string_view function)
{
   static const Words drawing = {"chance", "between", "rand", "odds"};
   return contains(drawing, function);
}

const std::vector<std::string>& statement_words()
{
   static const Words words =
   {
      "let", "if", "else", "chance", "repeat", "max", "for", "in", "call", "yield", "stop", "fail", "return", "ask",
      "into", "on", "point", "sub", "tags", "when", "and", "or", "not",
   };
   return words;
}

bool is_statement_word(std::string_view word)
{
   return contains(statement_words(), word);
}

const OrderedMap<ActionSpec>& actions()
{
   static const OrderedMap<ActionSpec> all = []
   {
      OrderedMap<ActionSpec> made;

      for (ActionSpec& spec : specs())
      {
         std::string name = spec.name;
         made.add(name, std::move(spec));
      }

      return made;
   }();
   return all;
}

} // namespace jasper::effects
