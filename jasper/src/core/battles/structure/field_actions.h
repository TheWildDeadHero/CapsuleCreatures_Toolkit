/// @file
/// What party members can do in the field: the field actions of a battle's structure.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/named_list.h"

namespace jasper::battle_edits
{

struct FieldActionRow
{
   std::string name;
   std::string label;
   std::string requirement;   ///< The condition a creature has to meet.
   std::string target;        ///< What kind of thing it is used on.
   std::string target_name;
   bool asks;
   std::string prompt;
   std::string script;
   std::string ask_script;    ///< The script the compiler makes for the question, or nothing.
};

namespace field_actions
{

inline constexpr const char* kRequires = "requires";
inline constexpr const char* kTarget = "target";
inline constexpr const char* kAsk = "ask";
inline constexpr const char* kPrompt = "prompt";
inline constexpr const char* kScript = "script";
inline constexpr const char* kMenu = "none";   ///< The target of an action of the menu.

const NamedList& list();

/// What is asked when an action has no prompt of its own.
std::string default_prompt(const std::string& label);
std::vector<FieldActionRow> rows(const BattleProject& project);

/// The names a target of a kind can have: the world's, and those other actions use.
std::vector<std::string> target_choices(const BattleProject& project, const std::string& kind);

/// The game's own scripts.
std::vector<std::string> script_names(const BattleProject& project);

/// The words a requirement can use.
std::vector<std::string> requirement_words(const BattleProject& project);

/// What is wrong with a requirement, or nothing.
std::optional<std::string> problem_of(const BattleProject& project, const std::string& name, const std::string& text);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, const std::string& script,
         const std::string& target = kMenu, const std::optional<std::string>& target_name = std::nullopt,
         std::optional<int> at = std::nullopt);

/// @return the places of the scripts that now say the new name
std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name);
void set_requires(const BattleProject& project, const std::string& name, const std::string& text);
void set_target(const BattleProject& project, const std::string& name, const std::string& kind,
                const std::optional<std::string>& target);
void set_ask(const BattleProject& project, const std::string& name, bool asks);
void set_prompt(const BattleProject& project, const std::string& name, const std::string& prompt);
void set_script(const BattleProject& project, const std::string& name, const std::string& script);
///@}

/// A party's members as a requirement sees them: species, level and moves; throws DocumentError without the party.
std::vector<json::Object> party_records(const BattleProject& project, const std::string& party);

} // namespace field_actions
} // namespace jasper::battle_edits
