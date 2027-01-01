/// @file
/// The effects of a battle's structure that run every few steps in the field.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/named_list.h"
#include "ordered_map.h"

namespace jasper::battle_edits
{

struct StepEffectRow
{
   std::string name;
   std::string label;
   int64_t every;                      ///< The steps between two runs.
   std::string damage;
   OrderedMap<std::string> messages;   ///< By moment.
   std::string script;
   std::string variable;               ///< The variable of the game that counts its steps.
   std::vector<std::string> users;
};

/// A handler that runs at a hook.
struct HandlerUse
{
   std::string kind;
   std::string name;
   std::string file;
   std::string hook;
};

namespace step_effects
{

inline constexpr const char* kEvery = "every";
inline constexpr const char* kDamage = "damage";
inline constexpr const char* kMessages = "messages";
inline constexpr int64_t kDefaultEvery = 4;

const NamedList& list();

std::vector<StepEffectRow> rows(const BattleProject& project);

/// The effect logic that names one.
std::vector<std::string> users(const BattleProject& project, const std::string& name);

/// The battle's messages.
std::vector<std::string> message_choices(const BattleProject& project);

/// The effects that show a message; they say a new name for one.
std::vector<std::string> message_uses(const BattleProject& project, const std::string& key,
                                      const NewName& name = std::nullopt);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name, int64_t every = kDefaultEvery,
         std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);

/// @return the places that now say the new name
std::vector<std::string> rename(BattleProject& project, const std::string& old, const std::string& name);
void set_every(const BattleProject& project, const std::string& name, int64_t every);
void set_damage(const BattleProject& project, const std::string& name, const std::string& damage);
void set_message(const BattleProject& project, const std::string& name, const std::string& moment,
                 const std::optional<std::string>& message);
void set_script(const BattleProject& project, const std::string& name, const std::optional<std::string>& script);

/// Changes a message of an entry of any list with messages by moment.
/// @param moments  the moments in their order
void set_message(const BattleProject& project, const NamedList& list, const std::string& name,
                 const std::string& moment, const std::optional<std::string>& message,
                 const std::vector<std::string>& moments);
///@}

/// The handlers that run with step effects, those of the field first.
std::vector<HandlerUse> handlers(const BattleProject& project);

/// The handlers of some hooks.
std::vector<HandlerUse> handlers_at(const BattleProject& project, const std::vector<std::string>& hooks);

} // namespace step_effects
} // namespace jasper::battle_edits
