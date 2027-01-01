/// @file
/// A battle's messages.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <vector>

#include "compilers/battles/battle_texts.h"
#include "json/value.h"

namespace jasper::battles
{

/// Further placeholders of some messages.
using MessageArguments = std::map<std::string, std::set<std::string>>;

namespace battle_messages
{

/// The name of a message the battle doesn't have, in a list of names by number.
inline constexpr const char* kAbsent = "";

/// Most messages, the battle's own included.
inline constexpr int kMaxMessages = 255;

/// A message key that is gone.
inline constexpr const char* kRetiredMessage = "no_pp";
inline constexpr const char* kRetiredMessageWhy =
   "the message no_pp is no_usable_move now (a move is usable when its cost can be paid; tools/battle_resources.py "
   "migrates a battle)";

/// The engine's messages, by number.
const std::vector<std::string>& messages();

/// Messages only given where the data or logic names them.
const std::vector<std::string>& optional_messages();

/// The messages every battle gives.
std::vector<std::string> required_messages();

/// The words of every concept, each for one and for many; throws ManifestError.
json::Object compile_terms(const json::Value& value, const std::string& where);

/// The messages a battle declares itself.
std::vector<std::string> game_messages(const json::Value& messages);

/// Every message by number; kAbsent for an optional one the battle doesn't give.
std::vector<std::string> declared_messages(const json::Value& messages);

/// The names of a list of messages that are there.
std::vector<std::string> present(const std::vector<std::string>& messages);

/// The codes of every message, by number; nothing for one the battle doesn't give. Throws ManifestError.
/// @param value  the battle's messages
/// @param where  the battle's file
std::vector<std::optional<Codes>> compile(const json::Value& value, const std::string& where, const BattleTexts& texts,
                                          const MessageArguments& more);

/// The placeholders a message may use.
std::vector<std::string> arguments(const std::string& message, const MessageArguments& more);

} // namespace battle_messages

} // namespace jasper::battles
