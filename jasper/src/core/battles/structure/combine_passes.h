/// @file
/// What a combination passes on: moves, and lists of the creature record.
#pragma once

#include <optional>
#include <string>
#include <vector>

#include "battles/battle_project.h"
#include "ordered_map.h"

namespace jasper::battle_edits::combine_passes
{

inline constexpr const char* kLimit = "limit";
inline constexpr const char* kChooser = "chooser";
inline constexpr const char* kFill = "fill";
inline constexpr const char* kPush = "push";
inline constexpr const char* kKind = "kind";
inline constexpr const char* kOn = "on";
inline constexpr const char* kAll = "all";
inline constexpr const char* kFrom = "from";
inline constexpr const char* kEntries = "entries";
inline constexpr const char* kNames = "names";

/// The words for where a list's names come from.
std::vector<std::string> name_words();

/// The roles that are lists, each with how long it is.
OrderedMap<int> roles(const BattleProject& project);

/// The roles that can hold how much of each entry there is.
std::vector<std::string> amount_roles(const BattleProject& project, const std::string& role);

/// What to change of how moves are passed on; what is left out stays.
struct MovesChange
{
   std::optional<int64_t> limit = {};           ///< 0 for as many as fit.
   std::optional<std::string> chooser = {};
   std::optional<bool> fills = {};
   std::optional<bool> pushes = {};
};

struct MoveSource
{
   std::string kind;
   bool is_on = true;
   int64_t limit = 0;
   bool takes_all = false;
   std::optional<std::string> role = {};        ///< The one input it reads, or nothing for all.
};

/// @name Changes
/// They throw DocumentError and change nothing when the battle then wouldn't compile.
///@{
void set_moves(const BattleProject& project, const std::string& method, const MovesChange& change);

/// Adds or changes the source of a kind.
void set_source(const BattleProject& project, const std::string& method, const MoveSource& wanted);
void remove_source(const BattleProject& project, const std::string& method, const std::string& kind);
void add_list(const BattleProject& project, const std::string& method, const std::string& role,
              std::optional<int> at = std::nullopt);
void remove_list(const BattleProject& project, const std::string& method, const std::string& role);
void move_list(const BattleProject& project, const std::string& method, const std::string& role, int by);
void set_list(const BattleProject& project, const std::string& method, const std::string& role,
              const std::string& part, const json::Value& value);
///@}

/// @name A list's parts as text, and back
///@{
json::Value read_names(const std::string& text);
std::string names_text(const json::Value& given);
std::string describe(const json::Object& list);
///@}

} // namespace jasper::battle_edits::combine_passes
