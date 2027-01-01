/// @file
/// See effect_refs.h.
#include "compilers/effects/effect_refs.h"

#include "compilers/effects/effect_limits.h"
#include "text.h"

namespace jasper::effects
{

namespace
{

constexpr const char* kByte = "byte";
constexpr Bounds kByteRange = {0, kMaxId8};
constexpr Bounds kWordRange = {0, kMaxWord};
constexpr Bounds kSignedRange = {INT8_MIN, INT8_MAX};
constexpr Bounds kNibbleRange = {0, kMaxNibble};
constexpr Bounds kPositiveRange = {0, INT32_MAX};

using Entry = std::pair<const char*, RefSpec>;

template <typename T>
OrderedMap<T> table(std::initializer_list<std::pair<const char*, T>> entries)
{
   OrderedMap<T> made;

   for (const auto& [name, value] : entries)
   {
      made.add(name, value);
   }

   return made;
}

/// A reading without an argument.
RefSpec of(const char* name, const std::string& kind = kInt, std::optional<Bounds> range = std::nullopt)
{
   Bounds usual = kind == kBool ? kBoolRange : kind == kByte ? kByteRange : kWordRange;
   return {.name = name, .kind = kind == kByte ? kInt : kind, .argument = "", .range = range.value_or(usual)};
}

/// A reading that takes a name from a list.
RefSpec with(const char* name, const char* list, Bounds range = kWordRange)
{
   return {.name = name, .kind = kInt, .argument = list, .range = range};
}

/// A question about a name from a list.
RefSpec asks(const char* list, const char* what)
{
   return {.name = "", .kind = kBool, .argument = list, .range = kBoolRange, .writable = false, .has = what};
}

RefSpec writable(RefSpec spec)
{
   spec.writable = true;
   return spec;
}

/// A reading of its own kind that takes an argument.
RefSpec special(const char* name, const char* kind, const char* argument, Bounds range)
{
   return {.name = name, .kind = kind, .argument = argument, .range = range};
}

} // namespace

const std::vector<std::string>& ref_names()
{
   static const std::vector<std::string> names =
   {
      "hp", "max_hp", "level", "stat", "stage", "status", "status_counter", "status_aux", "counter", "word", "type",
      "passive", "item", "species", "last_move", "taken_amount", "taken_from", "taken_move", "taken_category",
      "taken_turn", "position", "side", "party", "species_field", "alive", "can_switch", "move_type", "move_category",
      "move_power", "move_accuracy", "move_priority", "move_base", "move_field", "weather_id", "weather_turns",
      "field_turns", "side_turns", "side_layers", "side_active", "turn", "hits", "crit", "battler", "value", "dealt",
      "move", "owner", "acted", "locked", "resource", "resource_max", "move_cost", "targeted_by", "delayed_turns",
      "human", "unowned", "gene", "player_side", "absorbed", "field_effect_active", "field_effect_remaining",
      "encounter_method", "map_kind", "battle_kind", "time_of_day", "caught", "base_stat", "combine_item",
   };
   return names;
}

const std::vector<std::string>& has_kinds()
{
   static const std::vector<std::string> kinds =
   {
      "status", "volatile", "tag", "type", "move_flag", "side_cond", "field_cond",
   };
   return kinds;
}

const std::vector<std::string>& battlers()
{
   static const std::vector<std::string> names = {"holder", "other", "user", "target"};
   return names;
}

const std::vector<std::string>& battler_sets()
{
   static const std::vector<std::string> names = {"foes", "adjacent_foes", "allies", "others", "all"};
   return names;
}

const RefTable& battler_refs()
{
   static const RefTable refs = table<RefSpec>({
      {"hp", of("hp")},
      {"max_hp", of("max_hp")},
      {"level", of("level", kByte)},
      {"stat", with("stat", "stats")},
      {"stage", with("stage", "stages", kSignedRange)},
      {"status", of("status", "status", kByteRange)},
      {"status_counter", writable(of("status_counter", kByte))},
      {"status_aux", writable(of("status_aux", kByte))},
      {"counter", writable(with("counter", "counters", kByteRange))},
      {"word", writable(with("word", "words"))},
      {"type", special("type", "type", "index", kByteRange)},
      {"passive", of("passive", "passive", kByteRange)},
      {"item", of("item", "item")},
      {"species", of("species", "species")},
      {"last_move", of("last_move", "move")},
      {"taken.amount", of("taken_amount")},
      {"taken.from", of("taken_from", kBattler, Bounds{0, kMaxBattlers - 1})},
      {"taken.move", of("taken_move", "move")},
      {"taken.category", of("taken_category", "category", kByteRange)},
      {"taken.turn", of("taken_turn")},
      {"position", of("position", kInt, Bounds{0, kMaxPositions - 1})},
      {"side", of("side", kInt, Bounds{0, kMaxSides - 1})},
      {"party", of("party", kInt, Bounds{0, kMaxParties - 1})},
      {"species_field", with("species_field", "species_fields")},
      {"alive", of("alive", kBool)},
      {"can_switch", of("can_switch", kBool)},
      {"acted", of("acted", kBool)},
      {"locked", of("locked", kBool)},
      {"has", asks("has", kAnything)},
      {"has_type", asks("types", "type")},
      {"role", special("", kInt, "roles", kPositiveRange)},
      {"resource", writable(with("resource", "resources"))},
      {"resource_max", with("resource_max", "resources")},
      {"targeted_by", of("targeted_by", "move")},
      {"delayed_turns", of("delayed_turns", kByte)},
      {"human", of("human", kBool)},
      {"unowned", of("unowned", kBool)},
      {"player_side", of("player_side", kBool)},
      {"gene", with("gene", "stats", kByteRange)},
      {"caught", of("caught", kBool)},
      {"base", with("base_stat", "stats")},
      {kTransformsWith, special("", kBool, "items", kBoolRange)},
   });
   return refs;
}

const RefTable& move_refs()
{
   static const RefTable refs = table<RefSpec>({
      {"type", of("move_type", "type", kByteRange)},
      {"category", of("move_category", "category", kByteRange)},
      {"power", of("move_power")},
      {"accuracy", of("move_accuracy")},
      {"priority", of("move_priority", kInt, kSignedRange)},
      {"base", with("move_base", "resources", kByteRange)},
      {"cost", with("move_cost", "resources")},
      {"field", with("move_field", "move_fields")},
      {"has", asks("move_flags", "move_flag")},
   });
   return refs;
}

const RefTable& field_refs()
{
   static const RefTable refs = table<RefSpec>({
      {"weather", of("weather_id", "weather", kByteRange)},
      {"weather_turns", of("weather_turns", kByte)},
      {"turns", with("field_turns", "field_conditions", kByteRange)},
      {"has", asks("field_conditions", "field_cond")},
      {"effect_active", special("field_effect_active", kBool, "field_effects", kBoolRange)},
      {"effect_remaining", with("field_effect_remaining", "field_effects")},
      {kStepEffect, of("value", kStepEffect, kNibbleRange)},
      {kCombineMethod, of("value", kCombineMethod, kNibbleRange)},
      {kCombineInputs, of("dealt", kInt, Bounds{0, kMaxCombineInputs})},
      {"combine_item", special("combine_item", "item", kCombineItems, kWordRange)},
      {"encounter_method", of("encounter_method", "encounter_method", kByteRange)},
      {"map_kind", of("map_kind", "map_kind", kByteRange)},
      {"battle_kind", of("battle_kind", "battle_kind", kByteRange)},
      {"time_of_day", of("time_of_day", "time_of_day", kByteRange)},
   });
   return refs;
}

const RefTable& side_refs()
{
   static const RefTable refs = table<RefSpec>({
      {"turns", with("side_turns", "side_conditions", kByteRange)},
      {"layers", with("side_layers", "side_conditions", kByteRange)},
      {"active_count", of("side_active", kInt, Bounds{0, kMaxPositions})},
      {"has", asks("side_conditions", "side_cond")},
   });
   return refs;
}

const RefTable& global_refs()
{
   static const RefTable refs = table<RefSpec>({
      {"turn", of("turn")},
      {"hits", of("hits", kByte)},
      {"crit", of("crit", kBool)},
      {"absorbed", of("absorbed", kBool)},
      {"value", of("value", kInt, kInt32Range)},
      {"dealt", of("dealt", kInt, kPositiveRange)},
      {"move", of("move", "move")},
      {"owner", of("owner")},
   });
   return refs;
}

const RefTable& refs_of(std::string_view head)
{
   return head == "move" ? move_refs() : head == "field" ? field_refs() : head == "side" ? side_refs() : battler_refs();
}

const OrderedMap<std::string>& value_kinds()
{
   static const OrderedMap<std::string> kinds = table<std::string>({
      {"type", "types"},
      {"category", "categories"},
      {"status", "statuses"},
      {"weather", "weathers"},
      {"move", "moves"},
      {"item", "items"},
      {"passive", "passives"},
      {"species", "species"},
      {kStepEffect, "step_effects"},
      {kCombineMethod, "combine_methods"},
      {"encounter_method", "encounter_methods"},
      {"map_kind", "map_kinds"},
      {"battle_kind", "battle_kinds"},
      {"time_of_day", "times_of_day"},
   });
   return kinds;
}

const OrderedMap<int>& none_values()
{
   static const OrderedMap<int> values = table<int>({
      {"move", kMaxWord},
      {"item", kMaxWord},
      {"species", kMaxWord},
      {"type", kMaxId8},
      {"category", kMaxId8},
      {"status", kMaxId8},
      {"weather", kMaxId8},
      {"passive", kMaxId8},
      {"encounter_method", kMaxId8},
      {"map_kind", kMaxId8},
      {"battle_kind", kMaxId8},
   });
   return values;
}

const std::vector<std::pair<std::string, std::string>>& has_lists()
{
   static const std::vector<std::pair<std::string, std::string>> lists =
   {
      {"volatile", "volatiles"},
      {"tag", "tags"},
      {"status", "statuses"},
   };
   return lists;
}

bool is_global_ref(const std::string& name)
{
   return global_refs().contains(name);
}

} // namespace jasper::effects
