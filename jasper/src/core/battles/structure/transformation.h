/// @file
/// How creatures transform and train: the structure's settings for both.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// A value the game answers when a rule asks for it.
struct ContextRow
{
   int index;
   std::string name;
   std::vector<std::string> values;      ///< The names of its values, from 0 on.
   int64_t low;
   int64_t high;
   int64_t usual;
   bool is_clock;
   std::vector<std::string> readers;     ///< The rules that ask for it.
};

namespace transformation
{

inline constexpr const char* kKey = "transformation";
inline constexpr const char* kTraining = "training";
inline constexpr const char* kCancel = "cancel";
inline constexpr const char* kBlocked = "blocked";
inline constexpr const char* kLearn = "learn";
inline constexpr const char* kFormRole = "form_role";
inline constexpr const char* kContexts = "context_values";
inline constexpr const char* kClock = "time_of_day";
inline constexpr const char* kGain = "gain";
inline constexpr const char* kStatCap = "stat_cap";
inline constexpr const char* kTotalCap = "total_cap";
inline constexpr const char* kPoint = "point";
inline constexpr const char* kValues = "values";
inline constexpr const char* kRange = "range";
inline constexpr const char* kDefault = "default";
inline constexpr const char* kYields = "yields";

/// The triggers a player can stop.
const std::vector<std::string>& cancellable();

const json::Object& section(const BattleProject& project);

/// Whether a creature learns moves as it transforms.
bool learns(const BattleProject& project);
std::vector<ContextRow> contexts(const BattleProject& project);
std::vector<std::string> form_role_choices(const BattleProject& project);

/// The training settings with the caps the compiler uses, or nothing without training.
std::optional<json::Object> training(const BattleProject& project);
int64_t stat_cap_max(const BattleProject& project);
std::vector<std::string> gain_formulas(const BattleProject& project);
std::vector<std::string> training_points(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the section then wouldn't compile.
///@{
void set_cancel(const BattleProject& project, const std::vector<std::string>& triggers);
void set_blocked(const BattleProject& project, const std::string& condition);

/// @param learn  nothing for the usual
void set_learn(const BattleProject& project, std::optional<bool> learn);
void set_form_role(const BattleProject& project, const std::optional<std::string>& role);

/// A context value to add.
struct NewContext
{
   std::string name;
   std::vector<std::string> values = {};
   std::optional<std::pair<int64_t, int64_t>> range = {};
   json::Value usual = {};
};

void add_context(const BattleProject& project, const NewContext& wanted);
void remove_context(const BattleProject& project, const std::string& name);

/// @param part  kValues or kRange, whose text lists what it holds, or kDefault
void set_context(const BattleProject& project, const std::string& name, const std::string& part, json::Value value);
void enable_training(const BattleProject& project, const std::string& gain);
void disable_training(const BattleProject& project);
void set_training(const BattleProject& project, const std::string& part, const json::Value& value);

/// The species field a stat's training comes from, or nothing.
void set_yield(const BattleProject& project, const std::string& stat, const std::optional<std::string>& field);
///@}

/// What other names of a context value change for the game, or nothing. @param values  the new names as text
std::optional<std::string> value_moves(const BattleProject& project, const std::string& name,
                                       const std::string& values);

/// @name What follows a change of the fields and roles
///@{
/// @return how many places name the field
int follow_field(const BattleProject& project, const std::string& old, const NewName& name);
bool follow_role(const BattleProject& project, const std::string& old, const NewName& name);
///@}

} // namespace transformation
} // namespace jasper::battle_edits
