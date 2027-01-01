/// @file
/// The messages of a battle: the engine's, and a game's own.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

struct MessageRow
{
   std::string key;
   std::string kind;                      ///< kRequired, kOptional or kGame.
   std::optional<int> id;                 ///< Nothing for an optional message that isn't given.
   bool is_given;
   std::optional<std::string> text;
   std::vector<std::string> arguments;    ///< The placeholders it may use.
};

namespace messages
{

inline constexpr const char* kKey = "messages";
inline constexpr const char* kRequired = "required";
inline constexpr const char* kOptional = "optional";
inline constexpr const char* kGame = "game";

/// How many messages of its own a battle can have.
int most();

std::vector<std::string> given_keys(const BattleProject& project);
std::string kind_of(const std::string& key);
std::vector<std::string> arguments_of(const BattleProject& project, const std::string& key);
std::vector<MessageRow> rows(const BattleProject& project);

/// The optional messages that aren't given.
std::vector<std::string> absent(const BattleProject& project);
std::optional<std::string> text_problem(const BattleProject& project, const std::string& key,
                                        const std::string& text);
std::vector<std::string> users(const BattleProject& project, const std::string& key);

/// @name Changes
/// They throw DocumentError for what can't be.
///@{
void set_text(const BattleProject& project, const std::string& key, const std::string& text);

/// @return the key it got
std::string add(const BattleProject& project, const std::string& key,
                const std::optional<std::string>& text = std::nullopt);
void remove(const BattleProject& project, const std::string& key);

/// @return the places that say the new key
std::vector<std::string> rename(const BattleProject& project, const std::string& old, const std::string& name);
///@}

} // namespace messages
} // namespace jasper::battle_edits
