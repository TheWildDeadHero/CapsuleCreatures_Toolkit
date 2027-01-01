/// @file
/// The AI profiles of a battle: how parties choose what to do.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/follower.h"
#include "compilers/battles/ai_profiles.h"

namespace jasper::battle_edits
{

struct AiRuleRow
{
   int index;
   std::string rule;
   std::vector<std::pair<std::string, std::optional<int64_t>>> numbers;   ///< With the usual ones filled in.
   std::vector<std::string> stated;                                       ///< The numbers the rule says itself.
   std::optional<std::string> item;
};

struct AiProfileRow
{
   std::string name;
   bool is_default;
   int rules;
   int switching;
   int items;
   std::vector<std::string> parties;
};

namespace ai_edits
{

inline constexpr const char* kKey = "ai_profiles";
inline constexpr const char* kParty = "ai";            ///< A party's key for its profile.
inline constexpr const char* kRules = "rules";
inline constexpr const char* kSwitching = "switching";
inline constexpr const char* kItems = "items";

/// The lists of rules of a profile.
const std::vector<std::string>& lists();
const battles::AiProfiles::Kinds& kinds_of(const std::string& list);

/// A list of rules in a word.
std::string word_of(const std::string& list);

/// @name Reading
///@{
/// Whether the battle has profiles of its own, not only the engine's one.
bool is_stated(const BattleProject& project);
std::vector<std::string> names(const BattleProject& project);
std::optional<std::string> default_name(const BattleProject& project);

/// The parties that still have flags instead of a profile.
std::vector<std::string> flag_parties(const BattleProject& project);
std::optional<std::string> of_party(const BattleProject& project, const std::string& party);
std::vector<std::string> users(const BattleProject& project, const std::string& name);
std::vector<AiProfileRow> rows(const BattleProject& project);
std::vector<AiRuleRow> rules(const BattleProject& project, const std::string& name, const std::string& list);

/// The items an item rule can name.
std::vector<std::string> item_choices(const BattleProject& project);
///@}

/// @name Changes
/// They throw DocumentError and change nothing when the profiles then wouldn't compile.
///@{
void add(const BattleProject& project, const std::string& name,
         const std::optional<std::string>& like = std::nullopt, std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);

/// @return the places in test battles that follow
std::vector<std::string> rename(const BattleProject& project, const std::string& old, const std::string& name);
void move(const BattleProject& project, const std::string& name, int by);
void set_default(const BattleProject& project, const std::string& name);
void set_of_party(const BattleProject& project, const std::string& party, const std::optional<std::string>& name);

/// A rule of a profile.
struct RulePlace
{
   std::string profile;
   std::string list;
   int index = 0;
};

void add_rule(const BattleProject& project, const std::string& name, const std::string& list,
              const std::string& rule, const std::optional<std::string>& item = std::nullopt,
              std::optional<int> at = std::nullopt);
void remove_rule(const BattleProject& project, const RulePlace& place);
void move_rule(const BattleProject& project, const RulePlace& place, int by);

/// @param value  nothing for the usual one
void set_number(const BattleProject& project, const RulePlace& place, const std::string& key,
                std::optional<int64_t> value);
void set_item(const BattleProject& project, const std::string& name, int index, const std::string& item);
///@}

/// Follows an item into the item rules.
void follow_item(const BattleProject& project, Follower& follower);

} // namespace ai_edits
} // namespace jasper::battle_edits
