/// @file
/// The eggs and nurseries of a battle's structure.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/structure_words.h"
#include "ordered_map.h"

namespace jasper::battle_edits
{

struct NurseryRow
{
   std::string name;
   int64_t slots;
   std::string method;       ///< The combination method it runs.
   std::string check;        ///< The step effect that checks it.
   int64_t odds_scale;
   bool gain;                ///< Whether creatures gain experience there.
   bool fee;
   std::string gain_value;   ///< An expression, or nothing for the engine's own rule.
   std::string fee_value;
};

/// Whether a system takes eggs, which it usually refuses.
struct EggRefusal
{
   std::string system;   ///< Its key in the structure.
   std::string what;     ///< What it is, for people.
   std::string name;     ///< The entry, or nothing for a system of one.
   bool is_allowed;
};

/// Names for the parts of the eggs the engine needs.
struct EggParts
{
   std::string role;
   std::string counter;
   std::string cycles;   ///< A species field.
   std::string step;     ///< A step effect.
};

/// A nursery's combination method and step effect.
struct NurseryParts
{
   std::string method;
   std::string check;
};

namespace nurseries
{

/// @name The values of a nursery
///@{
inline constexpr const char* kSlots = "slots";
inline constexpr const char* kMethod = "method";
inline constexpr const char* kCheck = "check";
inline constexpr const char* kScale = "odds_scale";
inline constexpr const char* kGain = "gain";
inline constexpr const char* kFee = "fee";
///@}

inline constexpr const char* kAllow = "allow_eggs";

/// The words of the scripts' nursery statements.
const std::vector<std::string>& statements();

/// The values of the eggs.
const std::vector<std::string>& egg_keys();

/// The eggs of a structure, or null.
const json::Object* eggs(const BattleProject& project);

/// Every nursery: the one without a name, or the list.
std::vector<const json::Object*> all(const BattleProject& project);

/// Whether the nurseries have names.
bool is_named(const BattleProject& project);
std::vector<std::string> names(const BattleProject& project);

/// A nursery, or null. @param name  nothing for the first
const json::Object* find(const BattleProject& project, const std::optional<std::string>& name = std::nullopt);

/// The roles an egg's state can be in: custom ones of one element that the record holds.
std::vector<std::string> role_choices(const BattleProject& project);

/// The combination methods of kind nursery.
std::vector<std::string> method_choices(const BattleProject& project);

/// The combination methods that lay eggs, each with the steps of a cycle.
std::vector<std::pair<std::string, int64_t>> egg_methods(const BattleProject& project);

/// The eggs' values by egg_keys(), or nothing without eggs.
std::optional<OrderedMap<std::string>> egg_row(const BattleProject& project);
std::optional<NurseryRow> row(const BattleProject& project, const std::optional<std::string>& name = std::nullopt);
std::vector<EggRefusal> refusals(const BattleProject& project);

/// What happens to eggs from another game.
std::string transfer_eggs(const BattleProject& project);

/// Fitting parts of the battle; they throw DocumentError and say what is missing.
EggParts egg_defaults(const BattleProject& project);
NurseryParts nursery_defaults(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void set_refusal(const BattleProject& project, const std::string& system, const std::string& name, bool is_allowed);
void set_transfer_eggs(const BattleProject& project, const std::string& rule);
void enable_eggs(const BattleProject& project, const EggParts& parts);
void disable_eggs(const BattleProject& project);
void set_egg(const BattleProject& project, const std::string& key, const std::optional<std::string>& value);

/// Adds the one nursery without a name.
void enable(const BattleProject& project, const NurseryParts& parts);
void disable(const BattleProject& project);
std::string new_name(const BattleProject& project);
void add(const BattleProject& project, const std::string& name, const NurseryParts& parts);
void remove(const BattleProject& project, const std::string& name);

/// @return the places of the scripts that now say the new name
std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);

/// @param value  for the gain and the fee: whether there is one, or its expression
/// @param name   nothing for the first
void set(const BattleProject& project, const std::string& key, const json::Value& value,
         const std::optional<std::string>& name = std::nullopt);
///@}

/// The lines of the scripts that use a nursery.
std::vector<std::string> script_users(const BattleProject& project, const std::string& name);

std::vector<WordHolder> expressions(const LiveData& data);

/// @name Names of other data, followed into the eggs and nurseries
/// Each gives the places that use the name, and renames them for a new one.
///@{
std::vector<std::string> follow_role(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_species_field(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_step_effect(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_method(const LiveData& data, const std::string& old, const NewName& name);
std::vector<std::string> follow_script(const LiveData& data, const std::string& old, const NewName& name);
///@}

} // namespace nurseries
} // namespace jasper::battle_edits
