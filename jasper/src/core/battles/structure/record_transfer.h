/// @file
/// What a creature's record keeps when it goes to another game, and how large it is.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"
#include "battles/structure/record.h"

namespace jasper::battle_edits
{

/// What a stat gets when a creature comes from a game without it.
struct TransferDefaultRow
{
   std::string stat;
   std::vector<std::pair<std::string, int64_t>> values;   ///< By role that holds something for each stat.
   bool is_given;
   bool is_uniform;                                       ///< Whether one value is for all roles.
};

/// How a layout fits the platforms.
struct LayoutReport
{
   struct Budget
   {
      std::string platform;
      int used;
      int most;
   };

   std::optional<int> bytes = {};
   std::optional<int> bits = {};
   std::optional<uint32_t> hash = {};
   std::optional<std::string> problem = {};
   std::optional<uint32_t> saved_hash = {};   ///< The hash of the layout as the file has it.
   std::vector<Budget> budgets = {};
   std::vector<std::string> problems = {};

   /// Whether saved games made with the saved layout no longer fit.
   bool is_hash_changed() const;
};

namespace record_transfer
{

inline constexpr const char* kDefaults = "transfer_defaults";

/// How another game finds a role. @param has_values  whether the keys' numbers are shown
std::string text_of(const BattleProject& project, const RoleRow& row, bool has_values = true);
std::string hash_text(const std::optional<uint32_t>& value);
LayoutReport report(const BattleProject& project, const std::vector<std::string>& targets);

/// The roles with something for each stat.
std::vector<std::string> per_stat_roles(const BattleProject& project);
std::vector<TransferDefaultRow> defaults(const BattleProject& project);

/// Sets what a stat gets; throws DocumentError. @param value  null for nothing of its own
/// @param role  nothing for all
void set_default(const BattleProject& project, const std::string& stat, const json::Value& value,
                 const std::optional<std::string>& role = std::nullopt);

/// @name What follows a change of the stats and roles
///@{
void rename_stat(const BattleProject& project, const std::string& old, const std::string& name);
void drop_stat(const BattleProject& project, const std::string& name);
void drop_role(const BattleProject& project, const std::string& role);
///@}

} // namespace record_transfer
} // namespace jasper::battle_edits
