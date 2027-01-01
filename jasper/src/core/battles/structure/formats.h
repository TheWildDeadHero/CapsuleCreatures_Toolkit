/// @file
/// The formats of battles: their sides, where creatures stand and whom they reach.
#pragma once

#include <optional>
#include <string>
#include <utility>
#include <vector>

#include "battles/battle_project.h"

namespace jasper::battle_edits
{

/// A place on the screen.
using ScreenPlace = std::pair<int64_t, int64_t>;

struct FormatRow
{
   int index;
   std::string name;
   std::vector<std::vector<int64_t>> sides;    ///< The positions of each side.
   std::string range;
   std::vector<ScreenPlace> layout;            ///< Where each position is.
   std::vector<ScreenPlace> stands;            ///< Where each side's trainer stands.
   bool has_stands;
   std::optional<int64_t> party_max;
   std::string on_target_fainted;
   std::optional<std::string> problem;

   int positions() const;
};

namespace formats
{

inline constexpr const char* kKey = "formats";
inline constexpr const char* kLayout = "layout";
inline constexpr const char* kStands = "stands";
inline constexpr const char* kPartyMax = "party_max";
inline constexpr const char* kRange = "range";
inline constexpr const char* kFainted = "on_target_fainted";

std::vector<std::string> names(const BattleProject& project);
std::vector<FormatRow> rows(const BattleProject& project);

/// @name Changes
/// They throw DocumentError for what can't be.
///@{
/// @return the name it got
std::string add(const BattleProject& project, const std::string& name,
                const std::optional<std::string>& copy_of = std::nullopt, std::optional<int> at = std::nullopt);
void remove(const BattleProject& project, const std::string& name);

/// @param counts  the positions of each side
void set_sides(const BattleProject& project, const std::string& name, const std::vector<int>& counts);

/// @param what  kLayout or kStands
void set_place(const BattleProject& project, const std::string& name, const std::string& what, int index,
               const ScreenPlace& place);
void clear_stands(const BattleProject& project, const std::string& name);
void set(const BattleProject& project, const std::string& name, const std::string& key, const json::Value& value);
///@}

} // namespace formats
} // namespace jasper::battle_edits
