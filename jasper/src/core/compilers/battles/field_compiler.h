/// @file
/// Compiles what a battle's creatures do outside battle: who leads, effects
/// that last a while, effects of steps and actions of the field menu.
#pragma once

#include <functional>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/battle_names.h"
#include "compilers/battles/growth_info.h"
#include "compilers/battles/source_lines.h"
#include "json/value.h"

namespace jasper::battles
{

/// An effect that lasts for a number of steps or minutes.
struct FieldEffect
{
   std::string name;
   std::string label;
   std::string unit;
   std::string stack;                         ///< What a second one does.
   std::optional<std::string> expiry;         ///< What is said at its end.
   bool persists;
};

/// Something that happens every so many steps.
struct StepEffect
{
   std::string name;
   std::string label;
   int every;
   std::string damage;
   std::optional<std::string> script;
};

/// Something a creature can do in the field.
struct FieldAction
{
   std::string name;
   std::string label;
   std::optional<std::string> requires_text;  ///< The condition a creature has to meet.
   std::string target;
   std::optional<std::string> target_name;
   bool asks;
   std::optional<std::string> prompt;
   std::string script;
   int rule = 0;

   std::string question() const;
};

/// A flag or variable of the game that an expression reads.
struct GameReference
{
   std::string kind;
   std::string name;

   std::string word() const;
   Bounds range() const;
   bool operator==(const GameReference&) const = default;
};

struct FieldInfo
{
   int lead_rule = kNone16;
   int hook_lead_rule = kNone16;              ///< Whose passive and item run the encounter hooks.
   std::vector<FieldEffect> effects = {};
   std::vector<StepEffect> steps = {};
   std::vector<FieldAction> actions = {};
   std::vector<GameReference> references = {};

   int first_rule() const;
   Lines write() const;
   Lines write_ids() const;
};

namespace field_compiler
{

inline constexpr const char* kLead = "lead";
inline constexpr const char* kEffects = "field_effects";
inline constexpr const char* kSteps = "step_effects";
inline constexpr const char* kActions = "field_actions";
inline constexpr const char* kHookWhen = "hook_when";
inline constexpr const char* kPassive = "passive";
inline constexpr const char* kLeadTrigger = "script";
inline constexpr const char* kEffectVariable = "field_effect_"; ///< Before an effect's name: a variable of the game.
inline constexpr const char* kEndScript = "field_effect_end_";
inline constexpr const char* kStepVariable = "step_effect_";
inline constexpr const char* kStepMember = "step_effect_member";
inline constexpr const char* kStepOutcome = "step_effect_outcome";
inline constexpr const char* kMemberVariable = "field_action_member";
inline constexpr const char* kAskScript = "field_action_ask_";
inline constexpr int kMaxEffects = 32;
inline constexpr int kMaxSteps = 16;
inline constexpr int kMaxActions = 32;
inline constexpr int kMaxLabel = 16;
inline constexpr int kMaxExpiry = 200;
inline constexpr int kMaxPrompt = 120;

const std::vector<std::string>& units();
const std::vector<std::string>& stacks();
const std::vector<std::string>& targets();
const std::vector<std::string>& damage_rules();

/// @return when a step effect can say something
const std::vector<std::string>& step_moments();

/// @return the word of an expression for whether a creature knows a move
std::string move_word(const std::string& name);

/// @return the word of an expression for a passive's number
std::string passive_word(const std::string& name);

std::vector<FieldEffect> compile_effects(const json::Value& value, const std::string& where);

std::vector<StepEffect> compile_steps(const json::Value& value, const std::vector<std::string>& messages,
                                      const std::string& where);

/// @return the actions without the numbers of their rules
std::vector<FieldAction> read_actions(const json::Value& value, const std::string& where);

/// @return an entry's label, or its name
std::string label_of(const json::Object& entry, const std::string& name, const std::string& place);

/// Adds the rule of who leads.
/// @return its number, or kNone16
int compile_lead(const json::Value& value, GrowthInfo& growth, const std::string& where);
int compile_hook_lead(const json::Value& value, GrowthInfo& growth, const std::string& where);

/// @return the flags and variables that expressions read
std::vector<GameReference> references_of(const std::vector<std::string>& texts);

/// Compiles the actions with their rules.
/// @param texts  expressions of other parts, which read flags and variables too
std::pair<std::vector<FieldAction>, std::vector<GameReference>> compile_actions(
   const json::Value& value, GrowthInfo& growth, const BattleNames& names, const std::string& where,
   const std::vector<std::string>& texts);

/// Goes through a list of entries that each have a name of their own.
/// @param what  what they are called in the message of too many
/// @param each  gets an entry, its name and its place
void each_named(const json::Value& value, const std::string& key, int most, const Keys& keys, const std::string& what,
                const std::string& where,
                const std::function<void(const json::Object&, const std::string&, const std::string&)>& each);

} // namespace field_compiler

} // namespace jasper::battles
