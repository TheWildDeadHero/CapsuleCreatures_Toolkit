/// @file
/// The states of a battle: statuses, volatiles, weathers, and the conditions of sides and of the field.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// How much of a limit of the engine is used.
struct ConditionBudget
{
   std::string label;
   int used;
   int most;
   std::string note = {};

   std::string text() const;
};

/// How long a state lasts: a word, or the ends of a range of turns.
struct ConditionDuration
{
   std::string word;
   int64_t low = 0;
   int64_t high = 0;
};

namespace conditions
{

inline constexpr const char* kTexts = "texts";
inline constexpr const char* kMessage = "message";
inline constexpr const char* kDuration = "duration";
inline constexpr const char* kCounts = "counts";
inline constexpr const char* kChain = "chain";
inline constexpr const char* kCounter = "counter";
inline constexpr const char* kWord = "word";
inline constexpr const char* kBound = "bound_to";
inline constexpr const char* kCap = "cap";
inline constexpr const char* kDen = "den";
inline constexpr const char* kKeptBy = "kept_by";
inline constexpr const char* kRangeDuration = "range";
inline constexpr int64_t kMinChainDen = 2;

/// Every list with the kind of state in it.
const std::vector<std::pair<std::string, std::string>>& lists();

/// @name Reading
/// @param kind  a name of condition_kinds.h
///@{
std::vector<std::string> names(const BattleProject& project, const std::string& kind);

/// Throws DocumentError for a name that isn't there.
const json::Object& record(const BattleProject& project, const std::string& kind, const std::string& name);
ConditionDuration duration_of(const json::Object& one);
bool has_counter(const json::Object& one);

/// What the record layout says about a status's number, and its bits; no bits when they don't fit.
std::pair<json::Value, std::optional<int>> status_bits(const BattleProject& project);
std::vector<ConditionBudget> budget(const BattleProject& project);
std::optional<std::string> text_problem(const BattleProject& project, const std::string& kind,
                                        const std::string& text);
std::optional<std::string> name_problem(const BattleProject& project, const std::string& kind,
                                        const std::string& name,
                                        const std::optional<std::string>& current = std::nullopt);
std::vector<std::string> users(const BattleProject& project, const std::string& kind, const std::string& name);

/// Its texts by place, with an empty value for the fixed places without one.
std::vector<std::pair<std::string, json::Value>> texts_of(const BattleProject& project, const std::string& kind,
                                                          const std::string& name);

/// The test battles that name it.
std::vector<std::string> bench_users(const BattleProject& project, const std::string& kind, const std::string& name);

/// A line that sums a state up.
std::string line_of(const std::string& kind, const json::Object& one);
///@}

/// @name Changes
/// They throw DocumentError for what can't be.
///@{
void add(const BattleProject& project, const std::string& kind, const std::string& name,
         const std::optional<std::string>& copy_of = std::nullopt, std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& kind, const std::string& name);

/// @return how many places say the new name
int rename(const BattleProject& project, const std::string& kind, const std::string& old, const std::string& name);
bool move(const BattleProject& project, const std::string& kind, const std::string& name, int by);
void set(const BattleProject& project, const std::string& kind, const std::string& name, const std::string& key,
         const json::Value& value);

/// @param text        the text, or the key of a message; nothing takes it away
/// @param is_message  whether it is a message's key
void set_text(const BattleProject& project, const std::string& kind, const std::string& name, const std::string& slot,
              const std::optional<std::string>& text, bool is_message = false);
///@}

} // namespace conditions
} // namespace jasper::battle_edits
