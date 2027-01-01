/// @file
/// Recruitment: the checks a creature makes before it joins, and what it then keeps.
#pragma once

#include <map>
#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/entry_tools.h"

namespace jasper::battle_edits
{

/// The settings as the compiler reads them, with what is left out filled in.
struct RecruitSection
{
   int64_t checks;
   std::optional<std::string> rate;                                            ///< The species field of the rate.
   std::vector<std::pair<std::string, json::Value>> status_bonus;              ///< Of no status, then of each.
   std::string owned;
   std::vector<std::string> keep;
   std::optional<std::string> item_role;
   std::vector<std::pair<std::string, std::optional<std::string>>> messages;   ///< By moment.
   std::vector<std::string> refusal_consumes;
   std::vector<std::string> break_free;
};

struct RecruitOdds
{
   bool is_sure;
   int64_t chance;
   int64_t out_of;
   int checks;

   /// Percentages.
   double per_check() const;
   double all_checks() const;
};

/// What an item's logic gives to the checks.
struct RecruitCall
{
   std::string bonus;
   std::optional<std::string> rate;
};

namespace recruit
{

inline constexpr const char* kRate = "rate";
inline constexpr const char* kOwned = "owned";
inline constexpr const char* kItemRole = "item_role";
inline constexpr const char* kKeep = "keep";
inline constexpr const char* kRefusals = "refusal_consumes";
inline constexpr const char* kUseHook = "use_battle";

/// The inputs of the pipeline the checks draw against.
const std::vector<std::string>& pipeline_inputs();

bool is_stated(const BattleProject& project);
std::vector<std::string> statuses(const BattleProject& project);
RecruitSection section(const BattleProject& project);
bool has_pipeline(const BattleProject& project);

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void enable(const BattleProject& project);
void disable(const BattleProject& project);

/// Adds a plain pipeline for the checks to the ruleset.
void add_pipeline(const BattleProject& project);
void set_checks(const BattleProject& project, int64_t checks);
void set_rate(const BattleProject& project, const std::optional<std::string>& field);
void set_item_role(const BattleProject& project, const std::optional<std::string>& role);
void set_owned(const BattleProject& project, const std::string& owned);
void set_status_bonus(const BattleProject& project, const std::string& status, std::optional<int64_t> value);
void set_keep(const BattleProject& project, const std::vector<std::string>& wanted);
void set_refusals(const BattleProject& project, const std::vector<std::string>& refused);
void set_message(const BattleProject& project, const std::string& moment, const std::optional<std::string>& key);
void set_break_free(const BattleProject& project, const std::vector<std::string>& keys);

/// Writes an item's recruit statement.
void set_call(BattleProject& project, const std::string& item, int64_t bonus,
              std::optional<int64_t> rate = std::nullopt, const std::string& label = "Recruit logic");
///@}

/// @name What follows a change of other data
///@{
std::vector<std::string> message_uses(const BattleProject& project, const std::string& key,
                                      const NewName& name = std::nullopt);
bool follow_status(const BattleProject& project, const std::string& old, const NewName& name);
bool follow_field(const BattleProject& project, const std::string& old, const NewName& name);
bool follow_role(const BattleProject& project, const std::string& old, const NewName& name);
///@}

/// The odds for some inputs; the others get usual values. Throws DocumentError.
RecruitOdds odds(const BattleProject& project, const std::map<std::string, int64_t>& inputs);

/// A creature's recruit rate; throws DocumentError.
int64_t species_rate(const BattleProject& project, const std::string& species);

/// What an item's logic gives, or nothing for an item that recruits nothing.
std::optional<RecruitCall> call_of(const BattleProject& project, const std::string& item);
std::vector<std::string> items(const BattleProject& project);

} // namespace recruit
} // namespace jasper::battle_edits
