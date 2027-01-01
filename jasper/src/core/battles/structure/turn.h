/// @file
/// The order of a battle's turn: who acts first, when effects run and what ends it.
#pragma once

#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// A phase of the end of a turn.
struct PhaseRow
{
   int index;
   std::optional<std::string> run;
   std::optional<std::vector<std::string>> sources;   ///< Those it names itself.
   std::vector<std::string> runs;                     ///< Those that run.
   std::optional<std::string> each;                   ///< For whom its residual runs, for a phase that says so.
   bool is_default;
};

namespace turn
{

inline constexpr const char* kKey = "turn";
inline constexpr const char* kBrackets = "brackets";
inline constexpr const char* kTie = "tie";
inline constexpr const char* kEnd = "end_of_turn";
inline constexpr const char* kOrder = "effect_order";
inline constexpr const char* kSwitching = "switching";
inline constexpr const char* kSendOut = "switching.send_out";
inline constexpr const char* kSwitchIn = "switching.switch_in";
inline constexpr const char* kBattlers = "battlers";
inline constexpr const char* kMoveBracket = "move";

/// The settings with words of their own, each with those.
const std::vector<std::pair<std::string, std::vector<std::string>>>& choices();
std::vector<std::string> bracket_names();

/// What a phase does, for people.
std::string note_of(const std::string& run);

/// The whole turn, and which of its parts are the usual ones.
struct Value
{
   json::Object value;
   std::set<std::string> usual;
};

Value value_of(const BattleProject& project);

/// Throws ManifestError when the turn doesn't compile.
void compile(const BattleProject& project);
std::optional<std::string> problem_of(const BattleProject& project);
std::vector<std::string> effect_order(const BattleProject& project);
std::vector<PhaseRow> phases(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the turn then wouldn't compile. Null or nothing is the usual value.
///@{
void set_bracket(const BattleProject& project, const std::string& name, const json::Value& value);
void set_choice(const BattleProject& project, const std::string& key, const std::optional<std::string>& value);
void set_effect_order(const BattleProject& project, const std::optional<std::vector<std::string>>& order);
void move_source(const BattleProject& project, const std::string& name, int by);
void add_phase(const BattleProject& project, const std::string& run, std::optional<int> at = std::nullopt);

/// Adds a phase when the turn doesn't have it.
void need_phase(const BattleProject& project, const std::string& run);
void remove_phase(const BattleProject& project, int index);
void move_phase_to(const BattleProject& project, int index, int to);
void set_phase_sources(const BattleProject& project, int index, const std::optional<std::vector<std::string>>& names);
void set_phase_each(const BattleProject& project, int index, const std::optional<std::string>& each);

/// Makes a part, or the whole turn (kKey), the usual one.
void reset(const BattleProject& project, const std::string& key);
///@}

} // namespace turn
} // namespace jasper::battle_edits
