/// @file
/// Compiles how wild creatures are recruited.
#pragma once

#include <map>
#include <optional>
#include <set>
#include <string>
#include <utility>
#include <vector>

#include "compilers/battles/battle_messages.h"
#include "compilers/battles/content_info.h"
#include "compilers/battles/record_layout.h"
#include "compilers/battles/source_lines.h"
#include "compilers/rulesets/formula_node.h"
#include "json/value.h"

namespace jasper::battles
{

struct RecruitInfo
{
   int checks;                                ///< How many checks have to pass.
   int rate_field;                            ///< The species field with the rate, or kNone8.
   Bounds rate_range;
   std::vector<int> status_bonus;             ///< Of no status, then of each.
   int flags;
   int keep;                                  ///< What a recruited creature keeps, a bit each.
   int item_role;                             ///< The role that remembers the item, or kNone8.
   std::vector<int> messages;                 ///< The message of each moment, or kNone8.
   std::vector<int> break_free;               ///< The messages of a failure, by the checks passed.
   std::vector<std::string> message_names;

   Bounds bonus_range() const;
};

namespace recruit_compiler
{

inline constexpr const char* kKey = "recruit";
inline constexpr int kMaxChecks = 8;
inline constexpr const char* kPipeline = "recruit_odds";
inline constexpr const char* kNoStatus = "none";

const std::vector<std::string>& moments();

/// @return the moments that have one message each
std::vector<std::string> message_moments();
const std::vector<std::string>& keeps();
const std::vector<std::string>& owned();

/// @return why an attempt can be refused, with the flag's bit that says it still takes the item
const std::vector<std::pair<std::string, int>>& refusals();

/// @param item_count  the items with "no item"
std::optional<RecruitInfo> compile(const json::Value& value, const std::vector<std::string>& statuses,
                                   const std::vector<SpeciesField>& fields, const RecordLayout& layout,
                                   int item_count, const std::vector<std::string>& messages,
                                   const std::vector<std::string>& pipelines, const std::string& where);

/// @return what the messages of recruiting can name besides the usual
MessageArguments message_arguments(const std::optional<RecruitInfo>& recruit);

Lines write(const std::optional<RecruitInfo>& recruit);

/// @return the number of one of the battle's messages
int message_id(const json::Value& name, const std::vector<std::string>& messages, const std::string& where);

} // namespace recruit_compiler

} // namespace jasper::battles
